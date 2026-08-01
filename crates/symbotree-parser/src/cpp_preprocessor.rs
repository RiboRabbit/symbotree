//! C/C++ preprocessor directive handling via an extras-style strategy (PARSER-102).
//!
//! Preprocessor text is blanked before Tree-sitter parsing (preserving byte offsets),
//! then re-inserted as isolated `#MACRO` structural bounds in the AST payload.

use symbotree_core::{AstNode, NodeHash};

/// Byte range of a preprocessor directive in the original source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroBound {
    pub start_byte: usize,
    pub end_byte: usize,
}

/// Scan `source` for preprocessor directives, including backslash continuations.
pub fn scan_preprocessor_directives(source: &str) -> Vec<MacroBound> {
    let mut bounds = Vec::new();
    let mut current_start: Option<usize> = None;
    let mut byte_offset = 0usize;

    for line in source.split_inclusive('\n') {
        let line_start = byte_offset;
        let trimmed = line.trim_start_matches([' ', '\t']);
        let is_directive = trimmed.starts_with('#');
        let body = line.trim_end_matches(['\n', '\r']);
        let continues = body.ends_with('\\');

        if is_directive || current_start.is_some() {
            if current_start.is_none() {
                current_start = Some(line_start);
            }
            if !continues {
                bounds.push(MacroBound {
                    start_byte: current_start.unwrap_or(line_start),
                    end_byte: byte_offset + line.len(),
                });
                current_start = None;
            }
        }

        byte_offset += line.len();
    }

    if let Some(start) = current_start {
        bounds.push(MacroBound {
            start_byte: start,
            end_byte: byte_offset,
        });
    }

    bounds
}

/// Replace preprocessor spans with spaces while preserving newlines and byte length.
pub fn sanitize_source(source: &str, bounds: &[MacroBound]) -> String {
    let mut sanitized = source.as_bytes().to_vec();
    for bound in bounds {
        for byte in sanitized
            .iter_mut()
            .take(bound.end_byte)
            .skip(bound.start_byte)
        {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    // Original source is valid UTF-8; blanking preserves UTF-8 validity.
    String::from_utf8(sanitized).expect("sanitized source must remain valid UTF-8")
}

fn byte_to_point(source: &str, byte: usize) -> (usize, usize) {
    let mut row = 0usize;
    let mut col = 0usize;
    for (idx, ch) in source.char_indices() {
        if idx >= byte {
            break;
        }
        if ch == '\n' {
            row += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (row, col)
}

fn structural_hash(kind: &str, start: usize, end: usize, child_hashes: &[&str]) -> NodeHash {
    let structural = format!("{kind}:{start}:{end}:{}", child_hashes.join(","));
    NodeHash::from_bytes(structural.as_bytes())
}

/// Build an isolated `#MACRO` node for a preprocessor span.
pub fn macro_ast_node(bound: MacroBound, source: &str, id: u64) -> AstNode {
    let (start_row, start_column) = byte_to_point(source, bound.start_byte);
    let (end_row, end_column) = byte_to_point(source, bound.end_byte);
    let hash = structural_hash("#MACRO", bound.start_byte, bound.end_byte, &[]);
    AstNode {
        id,
        kind: "#MACRO".to_string(),
        start_byte: bound.start_byte,
        end_byte: bound.end_byte,
        start_row,
        start_column,
        end_row,
        end_column,
        named: true,
        hash,
        children: Vec::new(),
    }
}

/// Returns true when `node` is a Tree-sitter preprocessor artifact.
pub fn is_preproc_node_kind(kind: &str) -> bool {
    kind.starts_with("preproc_") || kind.starts_with('#')
}

/// Returns true when `node` is a structural error artifact.
pub fn is_error_node_kind(kind: &str) -> bool {
    kind == "ERROR" || kind == "MISSING"
}

/// Drop Tree-sitter preprocessor and error nodes from an AST subtree.
pub fn strip_preproc_and_error_nodes(mut node: AstNode) -> Option<AstNode> {
    if is_preproc_node_kind(&node.kind) || is_error_node_kind(&node.kind) {
        return None;
    }

    node.children = node
        .children
        .into_iter()
        .filter_map(strip_preproc_and_error_nodes)
        .collect();

    let child_hashes: Vec<String> = node.children.iter().map(|c| c.hash.0.clone()).collect();
    let child_refs: Vec<&str> = child_hashes.iter().map(String::as_str).collect();
    node.hash = structural_hash(&node.kind, node.start_byte, node.end_byte, &child_refs);

    Some(node)
}

/// Insert `#MACRO` nodes into the translation unit in source order.
pub fn inject_macro_nodes(
    mut root: AstNode,
    bounds: &[MacroBound],
    source: &str,
    next_id: &mut u64,
) -> AstNode {
    if root.kind == "translation_unit" {
        root.start_byte = 0;
        root.end_byte = source.len();
    }

    if bounds.is_empty() {
        let child_hashes: Vec<String> = root.children.iter().map(|c| c.hash.0.clone()).collect();
        let child_refs: Vec<&str> = child_hashes.iter().map(String::as_str).collect();
        root.hash = structural_hash(&root.kind, root.start_byte, root.end_byte, &child_refs);
        return root;
    }

    let mut macro_nodes: Vec<AstNode> = bounds
        .iter()
        .map(|bound| {
            let node = macro_ast_node(*bound, source, *next_id);
            *next_id += 1;
            node
        })
        .collect();

    root.children.append(&mut macro_nodes);
    root.children
        .sort_by_key(|child| (child.start_byte, child.end_byte));

    let child_hashes: Vec<String> = root.children.iter().map(|c| c.hash.0.clone()).collect();
    let child_refs: Vec<&str> = child_hashes.iter().map(String::as_str).collect();
    root.hash = structural_hash(&root.kind, root.start_byte, root.end_byte, &child_refs);

    root
}

/// Returns true if any descendant carries ERROR or MISSING kinds.
pub fn contains_error_or_missing(node: &AstNode) -> bool {
    is_error_node_kind(&node.kind) || node.children.iter().any(contains_error_or_missing)
}

/// Collect all node kinds in preorder.
pub fn collect_kinds(node: &AstNode) -> Vec<&str> {
    let mut kinds = vec![node.kind.as_str()];
    for child in &node.children {
        kinds.extend(collect_kinds(child));
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_nested_ifdef_block() {
        let src = "#ifndef FOO_H\n#define FOO_H\n#ifdef DEBUG\nint x = 1;\n#else\nint x = 2;\n#endif\n#endif\n";
        let bounds = scan_preprocessor_directives(src);
        assert_eq!(bounds.len(), 6);
        assert!(src[bounds[0].start_byte..bounds[0].end_byte].starts_with("#ifndef"));
        assert!(
            src[bounds.last().unwrap().start_byte..bounds.last().unwrap().end_byte]
                .starts_with("#endif")
        );
    }

    #[test]
    fn scans_multiline_define_with_continuation() {
        let src = "#define MULTI \\\n    line1 \\\n    line2\nint main() {}\n";
        let bounds = scan_preprocessor_directives(src);
        assert_eq!(bounds.len(), 1);
        let span = &src[bounds[0].start_byte..bounds[0].end_byte];
        assert!(span.contains("\\"));
        assert!(span.contains("line2"));
    }

    #[test]
    fn sanitize_preserves_length_and_newlines() {
        let src = "#define X 1\nint y;\n";
        let bounds = scan_preprocessor_directives(src);
        let sanitized = sanitize_source(src, &bounds);
        assert_eq!(sanitized.len(), src.len());
        assert!(!sanitized.starts_with('#'));
        assert!(sanitized.ends_with("int y;\n"));
    }
}
