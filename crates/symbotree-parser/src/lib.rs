//! Multi-grammar Tree-sitter ingestion (PARSER-101 baseline).
//!
//! Retains byte offsets for deterministic AST surgery and hashing.
//! C/C++ sources use preprocessor extras handling (PARSER-102).
//!
//! # The local parser boundary (CACHE-203)
//!
//! This module *is* the boundary CACHE-203 talks about: [`parse_source`] and
//! [`parse_file`] mask credentials before handing a single byte to
//! Tree-sitter, so every artifact downstream of a parse -- node spans, both
//! CACHE-202 hashes, `source_hash`, the CLI's JSON, the SQLite cache -- is
//! derived from masked text. Masking cannot be skipped by accident: it is
//! the default policy, and opting out requires passing
//! [`symbotree_core::MaskPolicy::disabled`] explicitly.
//!
//! Byte offsets therefore address the **masked** buffer rather than the file
//! on disk. That is the point: the whole pipeline reasons over masked code,
//! and DECODER-500 restores native credentials from the local encrypted
//! vault ([`symbotree_core::vault`]) at the moment it writes code back out.

mod asg;
mod cpp_preprocessor;
mod worker_pool;

use anyhow::{anyhow, Context, Result};
use cpp_preprocessor::{
    inject_macro_nodes, sanitize_source, scan_preprocessor_directives,
    strip_preproc_and_error_nodes,
};
use std::time::Instant;
use symbotree_core::{
    content_hash_of, structural_hash_of, AstNode, Language, MaskPolicy, MaskedSource, NodeHash,
    ParseResult, Redaction,
};
use tracing::{debug, info_span};
use tree_sitter::{Node, Parser};

/// OBS-1301: RAII helper that stamps `elapsed_us` + `span_id` on span exit.
struct LifecycleTiming {
    started: Instant,
    span: tracing::Span,
}

impl LifecycleTiming {
    fn new(span: tracing::Span) -> Self {
        Self {
            started: Instant::now(),
            span,
        }
    }
}

impl Drop for LifecycleTiming {
    fn drop(&mut self) {
        if let Some(id) = self.span.id() {
            self.span
                .record("span_id", tracing::field::display(format_args!("{id:?}")));
        }
        self.span
            .record("elapsed_us", self.started.elapsed().as_micros() as u64);
    }
}

pub use asg::{map_cross_language_boundaries, AsgParseUnit};
pub use cpp_preprocessor::{
    collect_kinds, contains_error_or_missing, is_error_node_kind, MacroBound,
};
pub use worker_pool::{ParseJob, ParserWorkerPool, WorkerPoolConfig, THREADS_ENV_VAR};

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("unsupported language for path: {0}")]
    UnsupportedLanguage(String),
    #[error("tree-sitter failed to produce a tree")]
    EmptyTree,
}

fn language_grammar(language: Language) -> Result<tree_sitter::Language> {
    match language {
        Language::Python => Ok(tree_sitter_python::LANGUAGE.into()),
        Language::Rust => Ok(tree_sitter_rust::LANGUAGE.into()),
        Language::Javascript => Ok(tree_sitter_javascript::LANGUAGE.into()),
        Language::Typescript => Ok(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        Language::Tsx => Ok(tree_sitter_typescript::LANGUAGE_TSX.into()),
        Language::Cpp => Ok(tree_sitter_cpp::LANGUAGE.into()),
        Language::Go => Ok(tree_sitter_go::LANGUAGE.into()),
        Language::Java => Ok(tree_sitter_java::LANGUAGE.into()),
        Language::Kotlin => Ok(tree_sitter_kotlin_ng::LANGUAGE.into()),
        Language::Xml => Ok(tree_sitter_xml::LANGUAGE_XML.into()),
        Language::Sql => Ok(tree_sitter_sequel::LANGUAGE.into()),
        Language::Html => Ok(tree_sitter_html::LANGUAGE.into()),
        Language::Css => Ok(tree_sitter_css::LANGUAGE.into()),
        Language::Json => Ok(tree_sitter_json::LANGUAGE.into()),
        Language::Yaml => Ok(tree_sitter_yaml::LANGUAGE.into()),
        Language::Php => Ok(tree_sitter_php::LANGUAGE_PHP.into()),
        Language::Ruby => Ok(tree_sitter_ruby::LANGUAGE.into()),
        Language::Csharp => Ok(tree_sitter_c_sharp::LANGUAGE.into()),
        Language::Elixir => Ok(tree_sitter_elixir::LANGUAGE.into()),
        Language::Scala => Ok(tree_sitter_scala::LANGUAGE.into()),
        Language::Lua => Ok(tree_sitter_lua::LANGUAGE.into()),
        Language::Bash => Ok(tree_sitter_bash::LANGUAGE.into()),
        Language::Toml => Ok(tree_sitter_toml_ng::LANGUAGE.into()),
        Language::Markdown => Ok(tree_sitter_md::LANGUAGE.into()),
        Language::Protobuf => Ok(tree_sitter_proto::LANGUAGE.into()),
        Language::Svelte => Ok(tree_sitter_svelte_ng::LANGUAGE.into()),
        Language::EmbeddedTemplate => Ok(tree_sitter_embedded_template::LANGUAGE.into()),
        Language::Make => Ok(tree_sitter_make::LANGUAGE.into()),
        Language::Properties => Ok(tree_sitter_properties::LANGUAGE.into()),
        Language::Groovy => Ok(tree_sitter_groovy::LANGUAGE.into()),
        Language::Ini => Ok(tree_sitter_ini::LANGUAGE.into()),
        Language::Haskell => Ok(tree_sitter_haskell::LANGUAGE.into()),
        Language::Unknown => Err(anyhow!("cannot load grammar for unknown language")),
    }
}

/// Convert a Tree-sitter node into an [`AstNode`], computing its CACHE-202
/// hashes bottom-up.
///
/// Byte offsets and positions are retained on the node (decoder surgery
/// needs them) but deliberately kept *out* of both hashes, so reformatting a
/// file shifts offsets without busting the cache. Leaf tokens contribute
/// their verbatim text to the content hash only; see [`symbotree_core::hash`].
fn convert_node(node: Node<'_>, source: &str, next_id: &mut u64) -> AstNode {
    let id = *next_id;
    *next_id += 1;

    let mut children = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        children.push(convert_node(child, source, next_id));
    }

    let kind = node.kind();
    let token_text = if children.is_empty() {
        source.get(node.start_byte()..node.end_byte())
    } else {
        None
    };

    AstNode {
        id,
        kind: kind.to_string(),
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        start_row: node.start_position().row,
        start_column: node.start_position().column,
        end_row: node.end_position().row,
        end_column: node.end_position().column,
        named: node.is_named(),
        hash: structural_hash_of(kind, &children),
        content_hash: content_hash_of(kind, token_text, &children),
        children,
    }
}

/// Renumber a tree's node ids in preorder starting at 0.
///
/// Every consumer (notably the SQLite cache's `UNIQUE(path, node_id)`
/// index and its recursive CTEs) assumes ids are unique per file and
/// ascending in source order. Trees assembled from more than one pass -- the
/// C/C++ preprocessor path splices `#MACRO` nodes into a tree Tree-sitter
/// already numbered -- must be renumbered before they are published.
fn assign_preorder_ids(node: &mut AstNode, next_id: &mut u64) {
    node.id = *next_id;
    *next_id += 1;
    for child in &mut node.children {
        assign_preorder_ids(child, next_id);
    }
}

fn count_nodes(node: &AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

fn parse_tree_sitter_root(source: &str, language: Language) -> Result<AstNode> {
    let grammar = language_grammar(language)
        .with_context(|| format!("loading grammar for {}", language.as_str()))?;

    let mut parser = Parser::new();
    parser
        .set_language(&grammar)
        .context("failed to set tree-sitter language")?;

    let tree = parser.parse(source, None).ok_or(ParseError::EmptyTree)?;

    let mut next_id = 0u64;
    Ok(convert_node(tree.root_node(), source, &mut next_id))
}

/// Parse C/C++ with preprocessor directives treated as extras (`#MACRO` bounds).
///
/// `source` is already masked; see [`parse_source`].
fn parse_cpp_with_extras(path: &str, source: &str) -> Result<ParseResult> {
    let macro_bounds = scan_preprocessor_directives(source);
    let sanitized = sanitize_source(source, &macro_bounds);

    let raw_root = parse_tree_sitter_root(&sanitized, Language::Cpp)?;
    let mut root = strip_preproc_and_error_nodes(raw_root, source)
        .ok_or_else(|| anyhow!("C/C++ parse produced only preprocessor/error nodes"))?;
    root = inject_macro_nodes(root, &macro_bounds, source);
    assign_preorder_ids(&mut root, &mut 0);

    if contains_error_or_missing(&root) {
        tracing::warn!(
            path,
            "C/C++ AST still contains ERROR/MISSING nodes after preprocessor extras"
        );
    }

    let node_count = count_nodes(&root);

    debug!(
        path,
        language = "cpp",
        node_count,
        macro_count = macro_bounds.len(),
        "parsed C/C++ source with preprocessor extras"
    );

    Ok(ParseResult {
        path: path.to_string(),
        language: Language::Cpp,
        node_count,
        source_hash: NodeHash::from_bytes(source.as_bytes()),
        root,
        redactions: Vec::new(),
    })
}

/// Parse C/C++ without preprocessor extras (baseline for differential tests).
#[cfg(test)]
pub(crate) fn parse_cpp_without_extras(path: &str, source: &str) -> Result<ParseResult> {
    let root = parse_tree_sitter_root(source, Language::Cpp)?;
    let node_count = count_nodes(&root);
    Ok(ParseResult {
        path: path.to_string(),
        language: Language::Cpp,
        node_count,
        source_hash: NodeHash::from_bytes(source.as_bytes()),
        root,
        redactions: Vec::new(),
    })
}

/// Parse source text for an explicitly selected language, masking
/// credentials first (CACHE-203).
pub fn parse_source(path: &str, source: &str, language: Language) -> Result<ParseResult> {
    parse_source_with(path, source, language, MaskPolicy::default())
}

/// [`parse_source`] with an explicit masking policy.
pub fn parse_source_with(
    path: &str,
    source: &str,
    language: Language,
    policy: MaskPolicy,
) -> Result<ParseResult> {
    parse_masked_source(path, policy.apply(source), language)
}

/// Parse a buffer that has *already* been masked.
///
/// Callers that own a vault ([`symbotree_core::SecretVault::mask_and_record`])
/// mask once, persist the plaintexts, and hand the result here, so the
/// vault's token assignment -- which can widen a mask to break a digest
/// collision -- is the one that ends up in the AST.
///
/// OBS-1301: emits the `ast_parse_time` lifecycle span (µs precision).
pub fn parse_masked_source(
    path: &str,
    masked: MaskedSource,
    language: Language,
) -> Result<ParseResult> {
    let span = info_span!(
        "ast_parse_time",
        path = %path,
        language = language.as_str(),
        elapsed_us = tracing::field::Empty,
        span_id = tracing::field::Empty,
    );
    let _guard = span.enter();
    let _timing = LifecycleTiming::new(span.clone());

    let mut parsed = if matches!(language, Language::Cpp) {
        parse_cpp_with_extras(path, &masked.text)?
    } else {
        let root = parse_tree_sitter_root(&masked.text, language)?;
        let node_count = count_nodes(&root);
        debug!(
            path,
            language = language.as_str(),
            node_count,
            "parsed source"
        );
        ParseResult {
            path: path.to_string(),
            language,
            node_count,
            source_hash: NodeHash::from_bytes(masked.text.as_bytes()),
            root,
            redactions: Vec::new(),
        }
    };

    let mut redactions = masked.redactions;
    attach_node_ids(&parsed.root, &mut redactions);
    if !redactions.is_empty() {
        debug!(path, redactions = redactions.len(), "masked credentials");
    }
    parsed.redactions = redactions;
    Ok(parsed)
}

/// Resolve each mask to the innermost AST node that contains it, so the
/// cache (and later DECODER-500) can address a redaction by node instead of
/// by byte range.
fn attach_node_ids(root: &AstNode, redactions: &mut [Redaction]) {
    for redaction in redactions {
        redaction.node_id = innermost_node_id(root, redaction.start_byte, redaction.end_byte);
    }
}

fn innermost_node_id(node: &AstNode, start_byte: usize, end_byte: usize) -> Option<u64> {
    if node.start_byte > start_byte || node.end_byte < end_byte {
        return None;
    }
    node.children
        .iter()
        .find_map(|child| innermost_node_id(child, start_byte, end_byte))
        .or(Some(node.id))
}

/// Parse a file from disk, inferring language from extension.
pub fn parse_file(path: &str) -> Result<ParseResult> {
    parse_file_with(path, MaskPolicy::default())
}

/// [`parse_file`] with an explicit masking policy.
pub fn parse_file_with(path: &str, policy: MaskPolicy) -> Result<ParseResult> {
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(ParseError::UnsupportedLanguage(path.to_string()).into());
    }
    let source =
        std::fs::read_to_string(path).with_context(|| format!("reading source file {path}"))?;
    parse_source_with(path, &source, language, policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpp_preprocessor::collect_kinds;
    use std::path::PathBuf;

    fn nodes_after_byte(root: &AstNode, byte: usize) -> Vec<String> {
        let mut kinds = Vec::new();
        collect_nodes_after_byte(root, byte, &mut kinds);
        kinds
    }

    fn collect_nodes_after_byte(node: &AstNode, byte: usize, kinds: &mut Vec<String>) {
        if node.start_byte >= byte && node.named && node.kind != "#MACRO" {
            kinds.push(node.kind.clone());
        }
        for child in &node.children {
            collect_nodes_after_byte(child, byte, kinds);
        }
    }

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn assert_parse_fixture(relative: &str, expected_root: &str) {
        let path = workspace_root().join(relative);
        let path_str = path.to_str().expect("utf-8 path");
        let result = parse_file(path_str).unwrap_or_else(|e| {
            panic!("failed to parse fixture {path_str}: {e:#}");
        });
        assert!(
            result.node_count > 1,
            "expected multiple nodes for {path_str}, got {}",
            result.node_count
        );
        assert_eq!(
            result.root.kind, expected_root,
            "unexpected root kind for {path_str}"
        );
        assert_eq!(result.root.start_byte, 0);
        assert!(result.root.end_byte > 0);
        assert_eq!(result.path, path_str);
    }

    fn assert_no_error_or_missing(result: &ParseResult) {
        assert!(
            !cpp_preprocessor::contains_error_or_missing(&result.root),
            "unexpected ERROR/MISSING nodes in {}",
            result.path
        );
    }

    fn macro_node_count(result: &ParseResult) -> usize {
        collect_kinds(&result.root)
            .into_iter()
            .filter(|kind| *kind == "#MACRO")
            .count()
    }

    #[test]
    fn parses_python_function() {
        let src = "def add(a, b):\n    return a + b\n";
        let result = parse_source("add.py", src, Language::Python).unwrap();
        assert_eq!(result.language, Language::Python);
        assert!(result.node_count > 1);
        assert_eq!(result.root.kind, "module");
    }

    #[test]
    fn parses_rust_function() {
        let src = "fn main() { println!(\"hi\"); }\n";
        let result = parse_source("main.rs", src, Language::Rust).unwrap();
        assert_eq!(result.root.kind, "source_file");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_javascript_function() {
        let src = "function add(a, b) { return a + b; }\n";
        let result = parse_source("add.js", src, Language::Javascript).unwrap();
        assert_eq!(result.root.kind, "program");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_cpp_main() {
        let src = "#include <iostream>\nint main() { return 0; }\n";
        let result = parse_source("main.cpp", src, Language::Cpp).unwrap();
        assert_eq!(result.root.kind, "translation_unit");
        assert!(result.node_count > 1);
        assert!(macro_node_count(&result) >= 1);
        assert_no_error_or_missing(&result);
    }

    #[test]
    fn parses_go_package() {
        let src = "package main\n\nfunc main() {}\n";
        let result = parse_source("main.go", src, Language::Go).unwrap();
        assert_eq!(result.root.kind, "source_file");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_java_class() {
        let src = "public class Hello { public static void main(String[] args) {} }\n";
        let result = parse_source("Hello.java", src, Language::Java).unwrap();
        assert_eq!(result.root.kind, "program");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_kotlin_main() {
        let src = "fun main() { println(\"hi\") }\n";
        let result = parse_source("main.kt", src, Language::Kotlin).unwrap();
        assert_eq!(result.root.kind, "source_file");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_xml_document() {
        let src = r#"<?xml version="1.0"?><root><item/></root>"#;
        let result = parse_source("doc.xml", src, Language::Xml).unwrap();
        assert_eq!(result.root.kind, "document");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_sql_select() {
        let src = "SELECT id FROM users WHERE active = true;\n";
        let result = parse_source("query.sql", src, Language::Sql).unwrap();
        assert_eq!(result.root.kind, "program");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_html_document() {
        let src = "<!DOCTYPE html><html><body><h1>hello</h1></body></html>\n";
        let result = parse_source("index.html", src, Language::Html).unwrap();
        assert_eq!(result.root.kind, "document");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_css_stylesheet() {
        let src = "body { color: #222; }\n";
        let result = parse_source("app.css", src, Language::Css).unwrap();
        assert_eq!(result.root.kind, "stylesheet");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_json_object() {
        let src = r#"{"ok": true, "count": 2}"#;
        let result = parse_source("payload.json", src, Language::Json).unwrap();
        assert_eq!(result.root.kind, "document");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_yaml_mapping() {
        let src = "service: api\nreplicas: 2\n";
        let result = parse_source("compose.yaml", src, Language::Yaml).unwrap();
        assert_eq!(result.root.kind, "stream");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_php_function() {
        let src = "<?php function greet($name) { return $name; }\n";
        let result = parse_source("index.php", src, Language::Php).unwrap();
        assert_eq!(result.root.kind, "program");
        assert!(result.node_count > 1);
    }

    #[test]
    fn parses_fullstack_web_snippets() {
        let cases = [
            (
                Language::Ruby,
                "app.rb",
                "def greet(name)\n  \"hello, #{name}\"\nend\n",
            ),
            (
                Language::Csharp,
                "Home.cs",
                "public class Home { public string Greet() { return \"hello\"; } }\n",
            ),
            (
                Language::Elixir,
                "router.ex",
                "defmodule Hello do\n  def greet, do: \"hello\"\nend\n",
            ),
            (
                Language::Scala,
                "Api.scala",
                "object Api { def greet: String = \"hello\" }\n",
            ),
            (
                Language::Lua,
                "access.lua",
                "local function greet(name)\n  return name\nend\n",
            ),
            (Language::Bash, "deploy.sh", "greet() {\n  echo hello\n}\n"),
            (
                Language::Toml,
                "app.toml",
                "[package]\nname = \"hello\"\nversion = \"0.1.0\"\n",
            ),
            (
                Language::Markdown,
                "README.md",
                "# Hello\n\n<!-- note -->\n\nhello, symbotree\n",
            ),
            (
                Language::Protobuf,
                "api.proto",
                "syntax = \"proto3\";\nmessage Hello { string name = 1; }\n",
            ),
            (
                Language::Svelte,
                "Widget.svelte",
                "<script>let name = \"symbotree\";</script>\n<h1>hello, {name}</h1>\n",
            ),
            (
                Language::EmbeddedTemplate,
                "show.erb",
                "<h1><%= greet %></h1>\n",
            ),
            (Language::Make, "hello.mk", "all:\n\t@echo hello\n"),
            (
                Language::Properties,
                "app.properties",
                "app.name=hello\napp.port=8080\n",
            ),
            (
                Language::Groovy,
                "build.gradle",
                "task greet { doLast { println 'hello' } }\n",
            ),
            (Language::Ini, "php.ini", "[php]\nmemory_limit = 128M\n"),
            (
                Language::Haskell,
                "Main.hs",
                "greet :: String -> String\ngreet name = name\n",
            ),
        ];
        let mut failures = Vec::new();
        for (language, path, src) in cases {
            match parse_source(path, src, language) {
                Ok(result) if result.node_count > 1 => {
                    eprintln!(
                        "OK {} root={} nodes={}",
                        language.as_str(),
                        result.root.kind,
                        result.node_count
                    );
                }
                Ok(result) => failures.push(format!(
                    "{} root={} nodes={}",
                    language.as_str(),
                    result.root.kind,
                    result.node_count
                )),
                Err(err) => failures.push(format!("{}: {err:#}", language.as_str())),
            }
        }
        assert!(
            failures.is_empty(),
            "fullstack grammar failures:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn cpp_macros_parse_without_error_nodes() {
        let src = "#ifndef FOO_H\n#define FOO_H\n#ifdef DEBUG\nint x = 1;\n#else\nint x = 2;\n#endif\n#endif\n";
        let result = parse_source("nested.hpp", src, Language::Cpp).unwrap();
        assert_no_error_or_missing(&result);
        assert!(macro_node_count(&result) >= 5);
    }

    #[test]
    fn cpp_extras_preserves_macro_bounds_in_payload() {
        let src = "#define ANSWER 42\nint value = ANSWER;\n";
        let result = parse_source("define.cpp", src, Language::Cpp).unwrap();
        let macros: Vec<_> = result
            .root
            .children
            .iter()
            .filter(|node| node.kind == "#MACRO")
            .collect();
        assert_eq!(macros.len(), 1);
        assert_eq!(macros[0].start_byte, 0);
        assert!(src[macros[0].start_byte..macros[0].end_byte].starts_with("#define"));
    }

    fn count_matching_kinds(result: &ParseResult, predicate: impl Fn(&str) -> bool) -> usize {
        collect_kinds(&result.root)
            .into_iter()
            .filter(|kind| predicate(kind))
            .count()
    }

    #[test]
    fn cpp_differential_nodes_after_macro_remain_structurally_sound() {
        let src = "#define BROKEN\nnot a valid declaration;\nint main() { return 0; }\n";
        let without = parse_cpp_without_extras("macro.cpp", src).unwrap();
        let with = parse_source("macro.cpp", src, Language::Cpp).unwrap();

        let without_errors =
            count_matching_kinds(&without, |kind| kind == "ERROR" || kind == "MISSING");
        let with_errors = count_matching_kinds(&with, |kind| kind == "ERROR" || kind == "MISSING");
        let without_preproc = count_matching_kinds(&without, |kind| {
            kind.starts_with("preproc_") || kind.starts_with('#')
        });

        assert!(
            without_errors > with_errors || without_preproc > 0,
            "baseline parse should retain preprocessor artifacts or structural errors"
        );
        assert_eq!(with_errors, 0);

        let last_macro_end = scan_preprocessor_directives(src)
            .last()
            .map(|bound| bound.end_byte)
            .unwrap_or(0);
        let after = nodes_after_byte(&with.root, last_macro_end);
        assert!(after.iter().any(|kind| kind == "function_definition"));
        assert!(macro_node_count(&with) >= 1);
    }

    // --- CACHE-202: structural hashing invariants -------------------------

    /// A C++ translation unit and a reformatted variant of it: only
    /// whitespace, indentation and line breaks differ.
    const CPP_ORIGINAL: &str = "#include <cstdio>\n\
int add(int a, int b) {\n    return a + b;\n}\n\
int main() {\n    return add(1, 2);\n}\n";
    const CPP_REFORMATTED: &str = "#include <cstdio>\n\n\n\
int   add(int a,\n        int b)\n{\n\n        return a   +   b;\n\n}\n\n\
int main()\n{\n\treturn add(1,\t2);\n}\n";

    fn collect_hashes(node: &AstNode, out: &mut Vec<(String, NodeHash)>) {
        out.push((node.kind.clone(), node.hash.clone()));
        for child in &node.children {
            collect_hashes(child, out);
        }
    }

    fn node_ids(node: &AstNode, out: &mut Vec<u64>) {
        out.push(node.id);
        for child in &node.children {
            node_ids(child, out);
        }
    }

    #[test]
    fn whitespace_only_changes_preserve_every_hash() {
        let original = parse_source("file_a.cpp", CPP_ORIGINAL, Language::Cpp).unwrap();
        let reformatted = parse_source("file_a.cpp", CPP_REFORMATTED, Language::Cpp).unwrap();

        assert_ne!(
            original.source_hash, reformatted.source_hash,
            "the two sources must genuinely differ byte-wise"
        );
        assert_eq!(original.root.hash, reformatted.root.hash);
        assert_eq!(original.root.content_hash, reformatted.root.content_hash);
        assert_eq!(original.node_count, reformatted.node_count);

        let (mut before, mut after) = (Vec::new(), Vec::new());
        collect_hashes(&original.root, &mut before);
        collect_hashes(&reformatted.root, &mut after);
        assert_eq!(before, after);
    }

    #[test]
    fn comment_only_changes_preserve_enclosing_hashes() {
        let with_comments = "#include <cstdio>\n\
// a leading explanation\n\
int add(int a, int b) {\n    /* inline note */\n    return a + b;\n}\n\
int main() {\n    return add(1, 2);\n}\n";
        let original = parse_source("file_a.cpp", CPP_ORIGINAL, Language::Cpp).unwrap();
        let commented = parse_source("file_a.cpp", with_comments, Language::Cpp).unwrap();

        assert!(commented.node_count > original.node_count);
        assert_eq!(original.root.hash, commented.root.hash);
        assert_eq!(original.root.content_hash, commented.root.content_hash);
    }

    #[test]
    fn variable_rename_preserves_structural_hash_but_not_content_hash() {
        let renamed = CPP_ORIGINAL
            .replace("int b", "int renamed")
            .replace("return a + b;", "return a + renamed;");
        let original = parse_source("file_a.cpp", CPP_ORIGINAL, Language::Cpp).unwrap();
        let renamed = parse_source("file_a.cpp", &renamed, Language::Cpp).unwrap();

        assert_eq!(
            original.root.hash, renamed.root.hash,
            "a rename does not change the AST shape"
        );
        assert_ne!(
            original.root.content_hash, renamed.root.content_hash,
            "a rename must still be detectable for invalidation purposes"
        );
    }

    #[test]
    fn structural_leaf_change_propagates_to_the_root_only_through_its_ancestors() {
        // `return a + b;` -> `return a + b * 2;`: a strictly local change
        // inside `add`, leaving `main` untouched.
        let modified = CPP_ORIGINAL.replace("return a + b;", "return a + b * 2;");
        let original = parse_source("file_a.cpp", CPP_ORIGINAL, Language::Cpp).unwrap();
        let modified = parse_source("file_a.cpp", &modified, Language::Cpp).unwrap();

        assert_ne!(original.root.hash, modified.root.hash);

        let functions = |result: &ParseResult| -> Vec<AstNode> {
            result
                .root
                .children
                .iter()
                .filter(|c| c.kind == "function_definition")
                .cloned()
                .collect()
        };
        let before = functions(&original);
        let after = functions(&modified);
        assert_eq!(before.len(), 2, "expected `add` and `main`");
        assert_ne!(before[0].hash, after[0].hash, "`add` changed shape");
        assert_eq!(
            before[1].hash, after[1].hash,
            "the sibling `main` subtree must keep its hash"
        );
        assert_eq!(before[1].content_hash, after[1].content_hash);
    }

    #[test]
    fn hashes_exclude_byte_offsets_across_identical_subtrees() {
        // Two identical statements at different offsets must hash the same:
        // proof that positions are not part of H_node.
        let src = "int main() { int x = 1; int x2 = 1; }\n";
        let result = parse_source("dup.cpp", src, Language::Cpp).unwrap();
        let numbers: Vec<&AstNode> = descendants(&result.root)
            .into_iter()
            .filter(|n| n.kind == "number_literal")
            .collect();
        assert_eq!(numbers.len(), 2);
        assert_ne!(numbers[0].start_byte, numbers[1].start_byte);
        assert_eq!(numbers[0].hash, numbers[1].hash);
        assert_eq!(numbers[0].content_hash, numbers[1].content_hash);
    }

    fn descendants(node: &AstNode) -> Vec<&AstNode> {
        let mut out = vec![node];
        for child in &node.children {
            out.extend(descendants(child));
        }
        out
    }

    #[test]
    fn cpp_macro_injection_yields_unique_preorder_ids() {
        let result = parse_source(
            "nested.hpp",
            "#ifndef FOO_H\n#define FOO_H\nint x = 1;\n#endif\n",
            Language::Cpp,
        )
        .unwrap();

        let mut ids = Vec::new();
        node_ids(&result.root, &mut ids);
        assert_eq!(ids.len(), result.node_count);
        let unique: std::collections::HashSet<u64> = ids.iter().copied().collect();
        assert_eq!(
            unique.len(),
            ids.len(),
            "injected #MACRO nodes must not reuse Tree-sitter node ids"
        );
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..ids.len() as u64).collect::<Vec<_>>());
        assert_eq!(ids, sorted, "ids must ascend in preorder/source order");
    }

    // --- CACHE-203: masking at the parser boundary ------------------------

    /// AWS's documented example access key id, plus a connection string
    /// pointing at an obviously fictional host.
    const AWS_KEY: &str = "AKIAIOSFODNN7EXAMPLE";
    const DB_URI: &str = "postgresql://ledger_svc:hunter2@db.internal:5432/payments";

    fn leaky_python() -> String {
        format!(
            "AWS_ACCESS_KEY_ID = \"{AWS_KEY}\"\n\
             DATABASE_URL = \"{DB_URI}\"\n\
             def connect():\n    return DATABASE_URL\n"
        )
    }

    #[test]
    fn secrets_never_reach_the_ast_payload() {
        let source = leaky_python();
        let parsed = parse_source("service.py", &source, Language::Python).unwrap();

        let payload = serde_json::to_string(&parsed).unwrap();
        for plaintext in [AWS_KEY, DB_URI, "hunter2", "db.internal"] {
            assert!(
                !payload.contains(plaintext),
                "outbound AST payload leaked {plaintext}"
            );
        }
        assert_eq!(parsed.redactions.len(), 2);
        assert!(parsed
            .redactions
            .iter()
            .all(|r| r.mask.starts_with(symbotree_core::MASK_PREFIX)));
        assert!(payload.contains(symbotree_core::MASK_PREFIX));
    }

    #[test]
    fn masking_happens_before_hashing() {
        // Parsing the raw file and parsing a pre-masked copy of it must
        // agree bit for bit -- which is only possible if the hash preimage
        // was the masked text.
        let source = leaky_python();
        let pre_masked = symbotree_core::mask_source(&source).text;

        let from_raw = parse_source("service.py", &source, Language::Python).unwrap();
        let from_masked = parse_source("service.py", &pre_masked, Language::Python).unwrap();

        assert_eq!(from_raw.root.hash, from_masked.root.hash);
        assert_eq!(from_raw.root.content_hash, from_masked.root.content_hash);
        assert_eq!(from_raw.source_hash, from_masked.source_hash);
        assert_eq!(from_raw.node_count, from_masked.node_count);

        // The unmasked text hashes differently, so the equality above is not
        // vacuous.
        let unmasked = parse_source_with(
            "service.py",
            &source,
            Language::Python,
            MaskPolicy::disabled(),
        )
        .unwrap();
        assert_ne!(from_raw.root.content_hash, unmasked.root.content_hash);
        assert!(serde_json::to_string(&unmasked)
            .unwrap()
            .contains(symbotree_core::MASK_PREFIX)
            .eq(&false));
    }

    #[test]
    fn the_same_secret_masks_identically_across_files() {
        let first =
            parse_source("a.py", &format!("KEY = \"{AWS_KEY}\"\n"), Language::Python).unwrap();
        let second = parse_source(
            "b.js",
            &format!("const awsKey = \"{AWS_KEY}\";\n"),
            Language::Javascript,
        )
        .unwrap();

        assert_eq!(first.redactions[0].mask, second.redactions[0].mask);
    }

    #[test]
    fn masking_keeps_syntax_intact_and_is_reparse_stable() {
        let source = leaky_python();
        let first = parse_source("service.py", &source, Language::Python).unwrap();
        let second = parse_source("service.py", &source, Language::Python).unwrap();

        // CACHE-202 invariant: an unchanged file re-parses to the same tree.
        assert_eq!(first.root.hash, second.root.hash);
        assert_eq!(first.root.content_hash, second.root.content_hash);
        // Masking replaces the literal, not the statement, so the module
        // still parses as assignments rather than as comments or errors.
        assert!(!collect_kinds(&first.root).contains(&"ERROR"));
        assert!(collect_kinds(&first.root).contains(&"assignment"));
        assert!(collect_kinds(&first.root).contains(&"string"));
    }

    #[test]
    fn redactions_are_anchored_to_the_nodes_that_contain_them() {
        let parsed = parse_source("service.py", &leaky_python(), Language::Python).unwrap();
        for redaction in &parsed.redactions {
            let node_id = redaction.node_id.expect("redaction anchored to a node");
            let node = descendants(&parsed.root)
                .into_iter()
                .find(|n| n.id == node_id)
                .expect("anchor node exists");
            assert!(node.start_byte <= redaction.start_byte);
            assert!(node.end_byte >= redaction.end_byte);
            assert!(
                node.children.is_empty(),
                "expected the innermost node, got {} with {} children",
                node.kind,
                node.children.len()
            );
        }
    }

    #[test]
    fn cpp_sources_are_masked_through_the_preprocessor_path() {
        let source = format!(
            "#define DB_TIMEOUT 30\n\
             const char* kDsn = \"{DB_URI}\";\n\
             int main() {{ return 0; }}\n"
        );
        let parsed = parse_source("service.cpp", &source, Language::Cpp).unwrap();
        let payload = serde_json::to_string(&parsed).unwrap();
        assert!(!payload.contains("hunter2"));
        assert_eq!(parsed.redactions.len(), 1);
        assert!(macro_node_count(&parsed) >= 1);
        assert_no_error_or_missing(&parsed);
    }

    #[test]
    fn clean_sources_are_untouched_by_masking() {
        let source = "def add(a, b):\n    return a + b\n";
        let masked = parse_source("add.py", source, Language::Python).unwrap();
        let raw =
            parse_source_with("add.py", source, Language::Python, MaskPolicy::disabled()).unwrap();
        assert!(masked.redactions.is_empty());
        assert_eq!(masked.root.content_hash, raw.root.content_hash);
        assert_eq!(masked.source_hash, raw.source_hash);
    }

    #[test]
    fn fixture_python() {
        assert_parse_fixture("samples/hello/hello.py", "module");
    }

    #[test]
    fn fixture_rust() {
        assert_parse_fixture("samples/hello/hello.rs", "source_file");
    }

    #[test]
    fn fixture_javascript() {
        assert_parse_fixture("samples/hello/hello.js", "program");
    }

    #[test]
    fn fixture_cpp() {
        assert_parse_fixture("samples/hello/hello.cpp", "translation_unit");
    }

    #[test]
    fn fixture_go() {
        assert_parse_fixture("samples/hello/hello.go", "source_file");
    }

    #[test]
    fn fixture_java() {
        assert_parse_fixture("samples/hello/Hello.java", "program");
    }

    #[test]
    fn fixture_kotlin() {
        assert_parse_fixture("samples/hello/hello.kt", "source_file");
    }

    #[test]
    fn fixture_xml() {
        assert_parse_fixture("samples/hello/hello.xml", "document");
    }

    #[test]
    fn fixture_sql() {
        assert_parse_fixture("samples/hello/query.sql", "program");
    }

    #[test]
    fn fixture_html() {
        assert_parse_fixture("samples/hello/hello.html", "document");
    }

    #[test]
    fn fixture_css() {
        assert_parse_fixture("samples/hello/hello.css", "stylesheet");
    }

    #[test]
    fn fixture_json() {
        assert_parse_fixture("samples/hello/hello.json", "document");
    }

    #[test]
    fn fixture_yaml() {
        assert_parse_fixture("samples/hello/hello.yaml", "stream");
    }

    #[test]
    fn fixture_php() {
        assert_parse_fixture("samples/hello/hello.php", "program");
    }

    #[test]
    fn fixture_cpp_nested_ifdef() {
        let path = workspace_root().join("samples/cpp-macros/nested_ifdef.hpp");
        let result = parse_file(path.to_str().unwrap()).unwrap();
        assert_no_error_or_missing(&result);
        assert!(macro_node_count(&result) >= 4);
    }

    #[test]
    fn fixture_cpp_header_guard() {
        let path = workspace_root().join("samples/cpp-macros/header_guard.h");
        let result = parse_file(path.to_str().unwrap()).unwrap();
        assert_no_error_or_missing(&result);
        assert!(macro_node_count(&result) >= 2);
    }

    #[test]
    fn fixture_cpp_defines_and_if() {
        let path = workspace_root().join("samples/cpp-macros/defines_and_if.cpp");
        let result = parse_file(path.to_str().unwrap()).unwrap();
        assert_no_error_or_missing(&result);
        assert!(macro_node_count(&result) >= 3);
        assert!(collect_kinds(&result.root).contains(&"function_definition"));
    }

    #[test]
    fn language_from_path_matches_fixture_extensions() {
        let root = workspace_root();
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.py").to_str().unwrap()),
            Language::Python
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.go").to_str().unwrap()),
            Language::Go
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/query.sql").to_str().unwrap()),
            Language::Sql
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.html").to_str().unwrap()),
            Language::Html
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.css").to_str().unwrap()),
            Language::Css
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.json").to_str().unwrap()),
            Language::Json
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.yaml").to_str().unwrap()),
            Language::Yaml
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.php").to_str().unwrap()),
            Language::Php
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.rb").to_str().unwrap()),
            Language::Ruby
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.cs").to_str().unwrap()),
            Language::Csharp
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.ex").to_str().unwrap()),
            Language::Elixir
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.scala").to_str().unwrap()),
            Language::Scala
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.lua").to_str().unwrap()),
            Language::Lua
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.sh").to_str().unwrap()),
            Language::Bash
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.toml").to_str().unwrap()),
            Language::Toml
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.md").to_str().unwrap()),
            Language::Markdown
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.proto").to_str().unwrap()),
            Language::Protobuf
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.svelte").to_str().unwrap()),
            Language::Svelte
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.erb").to_str().unwrap()),
            Language::EmbeddedTemplate
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.mk").to_str().unwrap()),
            Language::Make
        );
        assert_eq!(
            Language::from_path(
                root.join("samples/hello/hello.properties")
                    .to_str()
                    .unwrap()
            ),
            Language::Properties
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.groovy").to_str().unwrap()),
            Language::Groovy
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.ini").to_str().unwrap()),
            Language::Ini
        );
        assert_eq!(
            Language::from_path(root.join("samples/hello/hello.hs").to_str().unwrap()),
            Language::Haskell
        );
        assert_eq!(
            Language::from_path(
                root.join("samples/cpp-macros/header_guard.h")
                    .to_str()
                    .unwrap()
            ),
            Language::Cpp
        );
    }
}
