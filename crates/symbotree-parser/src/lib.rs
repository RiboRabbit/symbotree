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
        other => Err(anyhow!(
            "grammar not bootstrapped yet for {}",
            other.as_str()
        )),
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
}
