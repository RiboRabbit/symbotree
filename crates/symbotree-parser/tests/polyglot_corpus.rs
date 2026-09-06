//! PARSER-101 DoD: ≥10 open-source-style benchmark files per target language
//! parse through the unified API with byte-offset / line-column fidelity and
//! preserved comment context for later CACHE/DECODER consumers.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use symbotree_core::{AstNode, Language, ParseResult};
use symbotree_parser::parse_file;

const CORPUS_REL: &str = "samples/hello/corpus";
const FILES_PER_LANGUAGE: usize = 10;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn expected_root_kind(language: Language) -> &'static str {
    match language {
        Language::Python => "module",
        Language::Rust | Language::Go | Language::Kotlin => "source_file",
        // tree-sitter-typescript keeps the JavaScript root rule for both the
        // TypeScript and TSX grammars.
        Language::Javascript
        | Language::Typescript
        | Language::Tsx
        | Language::Java
        | Language::Sql
        | Language::Php => "program",
        Language::Cpp => "translation_unit",
        Language::Xml | Language::Html | Language::Json => "document",
        Language::Css => "stylesheet",
        Language::Yaml => "stream",
        Language::Ruby | Language::Bash | Language::Groovy => "program",
        Language::Csharp | Language::Scala => "compilation_unit",
        Language::Elixir => "source",
        Language::Lua => "chunk",
        Language::Toml | Language::Markdown | Language::Svelte | Language::Ini => "document",
        Language::Protobuf => "source_file",
        Language::Haskell => "haskell",
        Language::EmbeddedTemplate => "template",
        Language::Make => "makefile",
        Language::Properties => "file",
        Language::Unknown => "unknown",
    }
}

fn min_named_children(language: Language) -> usize {
    // Conservative floors: every corpus file is a non-trivial open-source-style
    // snippet with at least one structural declaration plus surrounding context.
    match language {
        Language::Xml => 1,
        Language::Sql => 1,
        _ => 1,
    }
}

fn is_comment_kind(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    // tree-sitter-sequel spells SQL block comments as `marginalia`.
    lower == "comment"
        || lower == "marginalia"
        || lower.ends_with("_comment")
        || lower.starts_with("comment_")
        || lower == "line_comment"
        || lower == "block_comment"
}

fn collect_kinds(node: &AstNode, out: &mut Vec<String>) {
    out.push(node.kind.clone());
    for child in &node.children {
        collect_kinds(child, out);
    }
}

fn assert_positions_consistent(node: &AstNode, source: &str) {
    assert!(
        node.start_byte <= node.end_byte,
        "invalid byte span for {}: {}..{}",
        node.kind,
        node.start_byte,
        node.end_byte
    );
    assert!(
        node.end_byte <= source.len(),
        "end_byte {} exceeds source length {} for {}",
        node.end_byte,
        source.len(),
        node.kind
    );
    assert!(
        node.start_row <= node.end_row
            || (node.start_row == node.end_row && node.start_column <= node.end_column),
        "invalid line/column span for {}",
        node.kind
    );
    for child in &node.children {
        assert!(
            child.start_byte >= node.start_byte && child.end_byte <= node.end_byte,
            "child {} escapes parent {} span",
            child.kind,
            node.kind
        );
        assert_positions_consistent(child, source);
    }
}

fn source_has_comment_marker(source: &str, language: Language) -> bool {
    // Avoid false positives from URLs (`https://...`) and C/C++ preprocessor
    // lines (`#include`) by requiring grammar-appropriate comment markers.
    if source.contains("<!--") || source.contains("/*") || source.contains("<%#") {
        return true;
    }
    source.lines().any(|line| {
        let trimmed = line.trim_start();
        match language {
            Language::Python
            | Language::Yaml
            | Language::Ruby
            | Language::Elixir
            | Language::Bash
            | Language::Toml
            | Language::Make
            | Language::Properties
            | Language::Ini => trimmed.starts_with('#'),
            Language::Sql | Language::Lua | Language::Haskell => trimmed.starts_with("--"),
            Language::EmbeddedTemplate => trimmed.starts_with("<%#"),
            Language::Xml | Language::Html | Language::Json | Language::Markdown => false,
            _ => trimmed.starts_with("//"),
        }
    })
}

fn assert_comment_context_retained(result: &ParseResult, source: &str) {
    if !source_has_comment_marker(source, result.language) {
        return;
    }
    let mut kinds = Vec::new();
    collect_kinds(&result.root, &mut kinds);
    assert!(
        kinds.iter().any(|kind| is_comment_kind(kind)),
        "expected comment nodes in AST for {} (CACHE/DECODER need comment context)",
        result.path
    );
}

fn assert_whitespace_recoverable(result: &ParseResult, source: &str) {
    // Surrounding whitespace is not always a CST node, but byte offsets into
    // the original buffer must recover the exact interstitial text that
    // CACHE/DECODER consumers rely on.
    let children = &result.root.children;
    if children.len() < 2 {
        return;
    }
    for window in children.windows(2) {
        let left = &window[0];
        let right = &window[1];
        if left.end_byte < right.start_byte {
            let gap = &source[left.end_byte..right.start_byte];
            assert!(
                gap.chars()
                    .any(|c| c.is_whitespace() || c == '/' || c == '#' || c == '-'),
                "expected recoverable whitespace/comment gap between {} and {} in {}",
                left.kind,
                right.kind,
                result.path
            );
        }
    }
}

fn corpus_language_dirs(root: &Path) -> HashMap<&'static str, (Language, Vec<PathBuf>)> {
    let corpus = root.join(CORPUS_REL);
    let mut by_lang: HashMap<&'static str, (Language, Vec<PathBuf>)> = HashMap::new();
    for entry in fs::read_dir(&corpus).expect("corpus directory") {
        let entry = entry.expect("corpus entry");
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let mut files: Vec<PathBuf> = fs::read_dir(&path)
            .expect("language dir")
            .filter_map(|item| item.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        if files.is_empty() {
            continue;
        }
        let language = Language::from_path(files[0].to_str().unwrap());
        assert!(
            !matches!(language, Language::Unknown),
            "could not infer language for {}",
            files[0].display()
        );
        by_lang.insert(language.as_str(), (language, files));
    }
    by_lang
}

#[test]
fn polyglot_corpus_has_ten_files_per_target_language() {
    let root = workspace_root();
    let by_lang = corpus_language_dirs(&root);

    let required = [
        Language::Python,
        Language::Cpp,
        Language::Go,
        Language::Kotlin,
        Language::Java,
        Language::Rust,
        Language::Xml,
        Language::Sql,
        Language::Javascript,
        Language::Typescript,
        Language::Tsx,
        Language::Html,
        Language::Css,
        Language::Json,
        Language::Yaml,
        Language::Php,
        Language::Ruby,
        Language::Csharp,
        Language::Elixir,
        Language::Scala,
        Language::Lua,
        Language::Bash,
        Language::Toml,
        Language::Markdown,
        Language::Protobuf,
        Language::Svelte,
        Language::EmbeddedTemplate,
        Language::Make,
        Language::Properties,
        Language::Groovy,
        Language::Ini,
        Language::Haskell,
    ];
    for language in required {
        let (_, files) = by_lang
            .get(language.as_str())
            .unwrap_or_else(|| panic!("missing corpus directory for {}", language.as_str()));
        assert_eq!(
            files.len(),
            FILES_PER_LANGUAGE,
            "expected {FILES_PER_LANGUAGE} fixtures for {}",
            language.as_str()
        );
    }
}

#[test]
fn polyglot_corpus_parses_with_positions_and_graph_sizes() {
    let root = workspace_root();
    let by_lang = corpus_language_dirs(&root);

    for (language, files) in by_lang.into_values() {
        let expected_root = expected_root_kind(language);
        let min_children = min_named_children(language);

        for path in files {
            let path_str = path.to_str().expect("utf-8 path");
            let source = fs::read_to_string(&path).expect("read corpus file");
            let result = parse_file(path_str).unwrap_or_else(|e| {
                panic!("failed to parse corpus fixture {path_str}: {e:#}");
            });

            assert_eq!(
                result.language, language,
                "language mismatch for {path_str}"
            );
            assert_eq!(
                result.root.kind, expected_root,
                "unexpected root kind for {path_str}"
            );
            assert!(
                result.node_count > 1,
                "expected multi-node graph for {path_str}, got {}",
                result.node_count
            );
            assert!(
                result.root.children.len() >= min_children,
                "expected ≥{min_children} root children for {path_str}, got {}",
                result.root.children.len()
            );
            assert_eq!(result.root.start_byte, 0);
            assert_eq!(
                result.root.end_byte,
                source.len(),
                "root span does not cover source for {path_str}"
            );
            assert_eq!(result.root.start_row, 0);
            assert_eq!(result.root.start_column, 0);

            assert_positions_consistent(&result.root, &source);
            assert_comment_context_retained(&result, &source);
            assert_whitespace_recoverable(&result, &source);
        }
    }
}

#[test]
fn unified_api_accepts_source_plus_language_id() {
    // Mirrors the PARSER-101 unified wrapper contract: raw text + language id
    // → standardized JSON-shaped ParseResult with offsets.
    let src = "def add(a, b):\n    # note\n    return a + b\n";
    let result = symbotree_parser::parse_source("add.py", src, Language::Python).unwrap();
    let json = serde_json::to_value(&result).expect("serialize ParseResult");

    assert_eq!(json["language"], "python");
    assert_eq!(json["root"]["kind"], "module");
    assert!(json["root"]["start_byte"].as_u64().is_some());
    assert!(json["root"]["end_byte"].as_u64().is_some());
    assert!(json["root"]["start_row"].as_u64().is_some());
    assert!(json["root"]["start_column"].as_u64().is_some());
    assert!(!json["root"]["children"].as_array().unwrap().is_empty());

    let kinds = {
        let mut out = Vec::new();
        collect_kinds(&result.root, &mut out);
        out
    };
    assert!(kinds.iter().any(|k| is_comment_kind(k)));
}
