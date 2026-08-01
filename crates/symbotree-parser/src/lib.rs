//! Multi-grammar Tree-sitter ingestion (PARSER-101 baseline).
//!
//! Retains byte offsets for deterministic AST surgery and hashing.

use anyhow::{anyhow, Context, Result};
use symbotree_core::{AstNode, Language, NodeHash, ParseResult};
use tracing::debug;
use tree_sitter::{Node, Parser};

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
        Language::Cpp => Ok(tree_sitter_cpp::LANGUAGE.into()),
        Language::Go => Ok(tree_sitter_go::LANGUAGE.into()),
        Language::Java => Ok(tree_sitter_java::LANGUAGE.into()),
        Language::Kotlin => Ok(tree_sitter_kotlin_ng::LANGUAGE.into()),
        Language::Xml => Ok(tree_sitter_xml::LANGUAGE_XML.into()),
        Language::Sql => Ok(tree_sitter_sequel::LANGUAGE.into()),
        Language::Unknown => Err(anyhow!("cannot load grammar for unknown language")),
    }
}

fn convert_node(node: Node<'_>, next_id: &mut u64) -> AstNode {
    let id = *next_id;
    *next_id += 1;

    let mut children = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        children.push(convert_node(child, next_id));
    }

    let structural = format!(
        "{}:{}:{}:{}",
        node.kind(),
        node.start_byte(),
        node.end_byte(),
        children
            .iter()
            .map(|c| c.hash.as_str())
            .collect::<Vec<_>>()
            .join(",")
    );

    AstNode {
        id,
        kind: node.kind().to_string(),
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        start_row: node.start_position().row,
        start_column: node.start_position().column,
        end_row: node.end_position().row,
        end_column: node.end_position().column,
        named: node.is_named(),
        hash: NodeHash::from_bytes(structural.as_bytes()),
        children,
    }
}

fn count_nodes(node: &AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

/// Parse source text for an explicitly selected language.
pub fn parse_source(path: &str, source: &str, language: Language) -> Result<ParseResult> {
    let grammar = language_grammar(language)
        .with_context(|| format!("loading grammar for {}", language.as_str()))?;

    let mut parser = Parser::new();
    parser
        .set_language(&grammar)
        .context("failed to set tree-sitter language")?;

    let tree = parser.parse(source, None).ok_or(ParseError::EmptyTree)?;

    let mut next_id = 0u64;
    let root = convert_node(tree.root_node(), &mut next_id);
    let node_count = count_nodes(&root);

    debug!(
        path,
        language = language.as_str(),
        node_count,
        "parsed source"
    );

    Ok(ParseResult {
        path: path.to_string(),
        language,
        node_count,
        source_hash: NodeHash::from_bytes(source.as_bytes()),
        root,
    })
}

/// Parse a file from disk, inferring language from extension.
pub fn parse_file(path: &str) -> Result<ParseResult> {
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(ParseError::UnsupportedLanguage(path.to_string()).into());
    }
    let source =
        std::fs::read_to_string(path).with_context(|| format!("reading source file {path}"))?;
    parse_source(path, &source, language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
    }
}
