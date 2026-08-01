//! Structural node hashing (CACHE-202).
//!
//! # Two hashes per node
//!
//! Every [`AstNode`] carries two SHA-256 digests, both computed bottom-up so
//! the tree behaves as a Merkle tree (a change to any node changes every
//! ancestor hash up to the file's root hash):
//!
//! - [`AstNode::hash`] -- \(H_{node}\), the **structural** hash. It is a
//!   function of the node kind and the ordered list of its children's
//!   structural hashes, and *nothing else*. Byte offsets, row/column
//!   positions and token text are deliberately excluded, so reformatting a
//!   file, adding comments, or renaming a variable cannot change it. This is
//!   the ticket's "hash based on structural attributes, ignoring superficial
//!   text".
//! - [`AstNode::content_hash`] -- the same recursion, plus the verbatim text
//!   of *leaf* tokens. It is a strict refinement of the structural hash: any
//!   input that changes \(H_{node}\) also changes the content hash, but the
//!   content hash additionally detects edits that keep the AST shape
//!   identical (`x = 1` -> `x = 2`, `total` -> `sum`).
//!
//! Both are needed. A purely shape-based key answers "did the tree shape
//! change", which is what CACHE-202 defines \(H_{node}\) to be -- but using
//! it alone as the *cache invalidation* key would silently treat every
//! rename and literal edit as a cache hit, and downstream consumers
//! (STREAM/ENGINE analysis, CI differential scans) would never re-examine
//! genuinely modified code. The content hash is therefore the safe default
//! for invalidation, while the structural hash answers shape questions and
//! is the value persisted as `nodes.hash` / `files.root_hash`.
//!
//! # Formatting-only nodes
//!
//! Children whose kind is comment-like (see [`is_formatting_only_kind`]) do
//! not contribute to either hash of their parent. Comments still exist in
//! the AST (byte offsets are preserved for DECODER-500 surgery fidelity) and
//! still get hashes of their own; they are simply invisible to the Merkle
//! roll-up, so adding or editing a comment leaves every enclosing hash --
//! including the file root hash -- untouched.
//!
//! # Encoding
//!
//! Digest inputs are length-prefixed and domain-separated so that no two
//! distinct (kind, text, children) tuples can produce the same preimage
//! (e.g. a node of kind `a:b` with no children cannot collide with a node of
//! kind `a` whose only child is `b`).

use crate::{AstNode, NodeHash};
use sha2::{Digest, Sha256};

/// Domain separator for structural (shape-only) digests.
const STRUCTURAL_DOMAIN: &[u8] = b"symbotree/h_node/structural/v1";
/// Domain separator for content (shape + leaf text) digests.
const CONTENT_DOMAIN: &[u8] = b"symbotree/h_node/content/v1";

/// Returns true for node kinds that carry no structural meaning and are
/// therefore excluded from their parent's Merkle roll-up.
///
/// Comment spellings differ per grammar (`comment`, `line_comment`,
/// `block_comment`, `multiline_comment`, XML's `Comment`), so the match is
/// case-insensitive and covers the common suffix/prefix forms.
pub fn is_formatting_only_kind(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    lower == "comment" || lower.ends_with("_comment") || lower.starts_with("comment_")
}

fn write_field(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn digest(
    domain: &[u8],
    kind: &str,
    token_text: Option<&str>,
    child_hashes: &[&NodeHash],
) -> NodeHash {
    let mut hasher = Sha256::new();
    write_field(&mut hasher, domain);
    write_field(&mut hasher, kind.as_bytes());
    match token_text {
        Some(text) => {
            hasher.update([1u8]);
            write_field(&mut hasher, text.as_bytes());
        }
        None => hasher.update([0u8]),
    }
    hasher.update((child_hashes.len() as u64).to_le_bytes());
    for child in child_hashes {
        write_field(&mut hasher, child.as_str().as_bytes());
    }
    NodeHash(hex::encode(hasher.finalize()))
}

/// Compute \(H_{node}\) from a node kind and its children's structural
/// hashes, in order.
pub fn structural_hash(kind: &str, child_hashes: &[&NodeHash]) -> NodeHash {
    digest(STRUCTURAL_DOMAIN, kind, None, child_hashes)
}

/// Compute the content hash from a node kind, the verbatim text of the node
/// when it is a leaf token (`None` for interior nodes), and its children's
/// content hashes, in order.
pub fn content_hash(kind: &str, token_text: Option<&str>, child_hashes: &[&NodeHash]) -> NodeHash {
    digest(CONTENT_DOMAIN, kind, token_text, child_hashes)
}

/// The children that participate in a parent's Merkle roll-up: everything
/// except formatting-only (comment) nodes.
pub fn hashed_children(children: &[AstNode]) -> impl Iterator<Item = &AstNode> {
    children
        .iter()
        .filter(|child| !is_formatting_only_kind(&child.kind))
}

/// Structural hash of a node with the given kind and children.
pub fn structural_hash_of(kind: &str, children: &[AstNode]) -> NodeHash {
    let child_hashes: Vec<&NodeHash> = hashed_children(children).map(|c| &c.hash).collect();
    structural_hash(kind, &child_hashes)
}

/// Content hash of a node with the given kind, leaf text and children.
pub fn content_hash_of(kind: &str, token_text: Option<&str>, children: &[AstNode]) -> NodeHash {
    let child_hashes: Vec<&NodeHash> = hashed_children(children).map(|c| &c.content_hash).collect();
    content_hash(kind, token_text, &child_hashes)
}

/// Recompute both hashes of `node` from its current children (and, for
/// leaves, `token_text`), leaving descendants untouched.
pub fn rehash_node(node: &mut AstNode, token_text: Option<&str>) {
    let token_text = if node.children.is_empty() {
        token_text
    } else {
        None
    };
    node.hash = structural_hash_of(&node.kind, &node.children);
    node.content_hash = content_hash_of(&node.kind, token_text, &node.children);
}

/// The verbatim source text of `node` when it is a leaf token, or `None`
/// for interior nodes (whose text is fully described by their descendants)
/// and for spans that do not fall on `source` character boundaries.
pub fn leaf_text<'a>(source: &'a str, node: &AstNode) -> Option<&'a str> {
    if !node.children.is_empty() {
        return None;
    }
    source.get(node.start_byte..node.end_byte)
}

/// Recompute every hash in the subtree bottom-up against `source`.
///
/// Used after a subtree is structurally rewritten (e.g. the C/C++
/// preprocessor pass in `symbotree-parser`, which strips and injects nodes
/// after the initial Tree-sitter conversion).
pub fn rehash_subtree(node: &mut AstNode, source: &str) {
    for child in &mut node.children {
        rehash_subtree(child, source);
    }
    let text = leaf_text(source, node);
    rehash_node(node, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(kind: &str, text: &str) -> AstNode {
        let mut node = AstNode {
            id: 0,
            kind: kind.to_string(),
            start_byte: 0,
            end_byte: text.len(),
            start_row: 0,
            start_column: 0,
            end_row: 0,
            end_column: text.len(),
            named: true,
            children: Vec::new(),
            hash: NodeHash::default(),
            content_hash: NodeHash::default(),
        };
        rehash_node(&mut node, Some(text));
        node
    }

    fn parent(kind: &str, children: Vec<AstNode>) -> AstNode {
        let mut node = AstNode {
            id: 0,
            kind: kind.to_string(),
            start_byte: 0,
            end_byte: 0,
            start_row: 0,
            start_column: 0,
            end_row: 0,
            end_column: 0,
            named: true,
            children,
            hash: NodeHash::default(),
            content_hash: NodeHash::default(),
        };
        rehash_node(&mut node, None);
        node
    }

    #[test]
    fn structural_hash_ignores_leaf_text() {
        let a = leaf("identifier", "total");
        let b = leaf("identifier", "sum");
        assert_eq!(a.hash, b.hash);
        assert_ne!(a.content_hash, b.content_hash);
    }

    #[test]
    fn structural_hash_depends_on_child_order() {
        let ab = parent("expr", vec![leaf("identifier", "a"), leaf("integer", "1")]);
        let ba = parent("expr", vec![leaf("integer", "1"), leaf("identifier", "a")]);
        assert_ne!(ab.hash, ba.hash);
    }

    #[test]
    fn encoding_is_unambiguous_across_field_boundaries() {
        // "a:b" as a kind must not collide with kind "a" + a child "b",
        // which a naive `format!("{kind}:{children}")` encoding would allow.
        let joined = structural_hash("a:b", &[]);
        let split = structural_hash("a", &[&structural_hash("b", &[])]);
        assert_ne!(joined, split);
    }

    #[test]
    fn comment_children_do_not_contribute_to_parent_hashes() {
        let without = parent("block", vec![leaf("identifier", "x")]);
        let with = parent(
            "block",
            vec![
                leaf("comment", "// explain"),
                leaf("identifier", "x"),
                leaf("line_comment", "// trailing"),
            ],
        );
        assert_eq!(without.hash, with.hash);
        assert_eq!(without.content_hash, with.content_hash);
    }

    #[test]
    fn leaf_structural_change_propagates_to_ancestors() {
        let before = parent(
            "module",
            vec![parent("block", vec![leaf("identifier", "x")])],
        );
        let after = parent(
            "module",
            vec![parent(
                "block",
                vec![leaf("identifier", "x"), leaf("integer", "1")],
            )],
        );
        assert_ne!(before.hash, after.hash);
        assert_ne!(before.children[0].hash, after.children[0].hash);
    }

    #[test]
    fn formatting_only_kinds_cover_common_grammar_spellings() {
        for kind in [
            "comment",
            "Comment",
            "line_comment",
            "block_comment",
            "multiline_comment",
            "comment_directive",
        ] {
            assert!(is_formatting_only_kind(kind), "{kind} should be ignorable");
        }
        for kind in ["identifier", "commented_out_call", "block"] {
            assert!(
                !is_formatting_only_kind(kind),
                "{kind} must stay structural"
            );
        }
    }

    #[test]
    fn rehash_subtree_matches_incremental_hashing() {
        let source = "xy";
        let mut tree = parent(
            "root",
            vec![leaf("identifier", "x"), leaf("identifier", "y")],
        );
        tree.children[0].start_byte = 0;
        tree.children[0].end_byte = 1;
        tree.children[1].start_byte = 1;
        tree.children[1].end_byte = 2;
        let expected_structural = tree.hash.clone();
        rehash_subtree(&mut tree, source);
        assert_eq!(tree.hash, expected_structural);
    }
}
