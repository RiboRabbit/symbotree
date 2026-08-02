//! C/C++ preprocessor directive handling via an extras-style strategy (PARSER-102).
//!
//! Preprocessor text is blanked before Tree-sitter parsing (preserving byte offsets),
//! then re-inserted as isolated `#MACRO` structural bounds in the AST payload.

use symbotree_core::{leaf_text, rehash_node, AstNode, NodeHash};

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

/// The directive text a `#MACRO` node contributes to its content hash.
///
/// A macro bound spans whole source lines (indentation and the trailing
/// newline included), so the slice is trimmed: re-indenting a directive is a
/// formatting change and must not alter the node's hash.
fn macro_token_text(bound: MacroBound, source: &str) -> &str {
    source
        .get(bound.start_byte..bound.end_byte)
        .unwrap_or_default()
        .trim()
}

/// Build an isolated `#MACRO` node for a preprocessor span.
///
/// Ids are assigned by the caller's preorder renumbering pass once the tree
/// is fully assembled, so a placeholder id is used here.
pub fn macro_ast_node(bound: MacroBound, source: &str) -> AstNode {
    let (start_row, start_column) = byte_to_point(source, bound.start_byte);
    let (end_row, end_column) = byte_to_point(source, bound.end_byte);
    let mut node = AstNode {
        id: 0,
        kind: "#MACRO".to_string(),
        start_byte: bound.start_byte,
        end_byte: bound.end_byte,
        start_row,
        start_column,
        end_row,
        end_column,
        named: true,
        hash: NodeHash::default(),
        content_hash: NodeHash::default(),
        children: Vec::new(),
    };
    rehash_node(&mut node, Some(macro_token_text(bound, source)));
    node
}

/// Returns true when `node` is a Tree-sitter preprocessor artifact.
pub fn is_preproc_node_kind(kind: &str) -> bool {
    kind.starts_with("preproc_") || kind.starts_with('#')
}

/// Returns true when `node` is a structural error artifact.
pub fn is_error_node_kind(kind: &str) -> bool {
    kind == "ERROR" || kind == "MISSING"
}

/// Drop Tree-sitter preprocessor and error nodes from an AST subtree,
/// rehashing every surviving ancestor against `source`.
pub fn strip_preproc_and_error_nodes(mut node: AstNode, source: &str) -> Option<AstNode> {
    if is_preproc_node_kind(&node.kind) || is_error_node_kind(&node.kind) {
        return None;
    }

    node.children = node
        .children
        .into_iter()
        .filter_map(|child| strip_preproc_and_error_nodes(child, source))
        .collect();

    let text = leaf_text(source, &node);
    rehash_node(&mut node, text);

    Some(node)
}

/// Insert `#MACRO` nodes into the translation unit in source order.
pub fn inject_macro_nodes(mut root: AstNode, bounds: &[MacroBound], source: &str) -> AstNode {
    if root.kind == "translation_unit" {
        // PARSER-101: keep the root span aligned with the full source buffer
        // (byte offsets *and* line/column) after preprocessor extras rewrite
        // the child list. Leading #include lines are re-inserted as #MACRO
        // children, so the root must again cover [0, source.len()).
        root.start_byte = 0;
        root.end_byte = source.len();
        root.start_row = 0;
        root.start_column = 0;
        let (end_row, end_column) = byte_to_point(source, source.len());
        root.end_row = end_row;
        root.end_column = end_column;
    }

    if !bounds.is_empty() {
        let mut macro_nodes: Vec<AstNode> = bounds
            .iter()
            .map(|bound| macro_ast_node(*bound, source))
            .collect();

        root.children.append(&mut macro_nodes);
        root.children
            .sort_by_key(|child| (child.start_byte, child.end_byte));
    }

    let text = leaf_text(source, &root);
    rehash_node(&mut root, text);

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
