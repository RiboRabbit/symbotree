//! Incremental differential scanning (CACHE-202).
//!
//! Given a previously cached parse of a file and a fresh one, isolate the
//! subtrees where \(H_{current} \ne H_{cached}\) and nothing else: matching
//! subtrees are never descended into, so an edit inside one function reports
//! that function's statement and leaves every sibling subtree unreported (and
//! therefore not queued for re-analysis).
//!
//! The comparison runs over [`HashedNode`], a hash-only projection of a tree
//! that both a freshly parsed [`ParseResult`] and a tree rebuilt from the
//! SQLite cache can be converted into, so the same algorithm serves
//! "parse vs. cache" and "parse vs. parse" comparisons.

use serde::{Deserialize, Serialize};
use symbotree_core::{AstNode, NodeHash, ParseResult};

/// Which hash a comparison keys on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HashMode {
    /// Compare content hashes: the structural shape *plus* leaf token text.
    ///
    /// This is the default for invalidation because it is a strict superset
    /// of [`HashMode::Structural`] -- every shape change is also a content
    /// change -- and it additionally catches renames and literal edits,
    /// which a downstream analyzer must not silently skip.
    #[default]
    Content,
    /// Compare \(H_{node}\) only: answers "did the AST shape change",
    /// ignoring all token text.
    Structural,
}

/// How a subtree differs between the cached and current parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// Present in both parses at the same position, with a different hash.
    Modified,
    /// Present only in the current parse.
    Added,
    /// Present only in the cached parse.
    Removed,
}

/// A hash-only projection of an AST, used as the common input to
/// [`diff_trees`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HashedNode {
    pub node_id: u64,
    pub kind: String,
    pub start_byte: usize,
    pub end_byte: usize,
    /// Structural hash \(H_{node}\).
    pub hash: NodeHash,
    /// Structural hash refined with leaf token text.
    pub content_hash: NodeHash,
    pub children: Vec<HashedNode>,
}

impl HashedNode {
    pub fn from_ast(node: &AstNode) -> Self {
        Self {
            node_id: node.id,
            kind: node.kind.clone(),
            start_byte: node.start_byte,
            end_byte: node.end_byte,
            hash: node.hash.clone(),
            content_hash: node.content_hash.clone(),
            children: node.children.iter().map(Self::from_ast).collect(),
        }
    }

    /// The hash this node is compared on under `mode`.
    pub fn hash_for(&self, mode: HashMode) -> &NodeHash {
        match mode {
            HashMode::Content => &self.content_hash,
            HashMode::Structural => &self.hash,
        }
    }

    pub fn node_count(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(HashedNode::node_count)
            .sum::<usize>()
    }
}

/// One subtree that must be re-analyzed (or dropped from the cache).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedSubtree {
    pub change: ChangeKind,
    /// AST kind of the changed node (the cached kind for removals).
    pub kind: String,
    /// Node id in the current parse (`None` for removals).
    pub node_id: Option<u64>,
    /// Node id in the cached parse (`None` for additions).
    pub cached_node_id: Option<u64>,
    /// Current-parse id of the enclosing node whose children were aligned.
    pub parent_node_id: Option<u64>,
    /// Cached-parse id of that same enclosing node.
    pub cached_parent_node_id: Option<u64>,
    /// Byte span in the current parse (`None` for removals).
    pub start_byte: Option<usize>,
    pub end_byte: Option<usize>,
    /// The hashes that were compared, i.e. the ones selected by
    /// [`CacheDiff::mode`] -- for a modification they always differ.
    pub cached_hash: Option<NodeHash>,
    pub current_hash: Option<NodeHash>,
    /// Number of nodes in the changed subtree (current side, or cached side
    /// for removals) -- the size of the work this change implies.
    pub node_count: usize,
}

/// The result of an incremental differential scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheDiff {
    pub path: String,
    pub mode: HashMode,
    /// False when nothing was cached for `path`, in which case the whole
    /// file is reported as a single addition.
    pub was_cached: bool,
    /// File-level identity, always \(H_{node}\) regardless of `mode`, so it
    /// lines up with `files.root_hash`.
    pub cached_root_hash: Option<NodeHash>,
    pub current_root_hash: NodeHash,
    /// Minimal set of changed subtree roots: no entry is a descendant of
    /// another, and no unmodified subtree is ever listed.
    pub changes: Vec<ChangedSubtree>,
    /// Current-parse ids of the maximal subtrees whose hashes matched the
    /// cache; their cached analysis remains valid and can be reused.
    pub unchanged_subtree_roots: Vec<u64>,
    /// Cached-parse ids whose stored hash is stale and must be recomputed:
    /// every changed/removed subtree root plus its ancestor chain up to the
    /// file root (the Merkle path).
    pub invalidated_node_ids: Vec<u64>,
}

impl CacheDiff {
    /// True when the current parse is hash-identical to the cached one.
    pub fn is_unchanged(&self) -> bool {
        self.was_cached && self.changes.is_empty()
    }

    /// HEAL-sast-first-parse-delta: true only when a prior cache entry existed
    /// and the current parse differs. Cold-cache first touch (`!was_cached`)
    /// reports a full-tree [`ChangeKind::Added`] for work sizing, but that is
    /// **not** a content Δ vs a prior version — callers must not treat
    /// `!is_unchanged()` alone as content drift.
    ///
    /// \(T_{\mathrm{cold}}=O(N)\) first parse; \(T_{\Delta}=O(|\Delta|)\) when
    /// cached. Disambiguation is \(O(1)\): `was_cached ∧ ¬changes.is_empty()`.
    pub fn is_content_change(&self) -> bool {
        self.was_cached && !self.changes.is_empty()
    }

    /// HEAL-sast-first-parse-delta: first-touch / missing-cache baseline.
    pub fn is_cold_cache(&self) -> bool {
        !self.was_cached
    }

    /// Current-parse ids of every changed (modified or added) subtree root.
    pub fn changed_node_ids(&self) -> Vec<u64> {
        self.changes.iter().filter_map(|c| c.node_id).collect()
    }

    /// Total number of nodes inside the changed subtrees -- the amount of
    /// work an incremental consumer has to redo.
    pub fn changed_node_count(&self) -> usize {
        self.changes.iter().map(|c| c.node_count).sum()
    }
}

/// Diff two hash-projected trees.
///
/// `cached` is `None` for a file that has never been scanned, which is
/// reported as a single [`ChangeKind::Added`] covering the whole tree.
pub fn diff_trees(
    path: &str,
    cached: Option<&HashedNode>,
    current: &HashedNode,
    mode: HashMode,
) -> CacheDiff {
    let mut diff = CacheDiff {
        path: path.to_string(),
        mode,
        was_cached: cached.is_some(),
        cached_root_hash: cached.map(|c| c.hash.clone()),
        current_root_hash: current.hash.clone(),
        changes: Vec::new(),
        unchanged_subtree_roots: Vec::new(),
        invalidated_node_ids: Vec::new(),
    };

    let Some(cached_root) = cached else {
        diff.changes.push(added(current, None, None, mode));
        return diff;
    };

    let mut ancestors = Vec::new();
    walk(
        cached_root,
        current,
        mode,
        None,
        None,
        &mut ancestors,
        &mut diff,
    );
    diff.invalidated_node_ids.sort_unstable();
    diff.invalidated_node_ids.dedup();
    diff
}

/// Diff two parses of the same file without touching the cache.
pub fn diff_parse_results(
    previous: &ParseResult,
    current: &ParseResult,
    mode: HashMode,
) -> CacheDiff {
    diff_trees(
        &current.path,
        Some(&HashedNode::from_ast(&previous.root)),
        &HashedNode::from_ast(&current.root),
        mode,
    )
}

fn added(
    node: &HashedNode,
    parent: Option<u64>,
    cached_parent: Option<u64>,
    mode: HashMode,
) -> ChangedSubtree {
    ChangedSubtree {
        change: ChangeKind::Added,
        kind: node.kind.clone(),
        node_id: Some(node.node_id),
        cached_node_id: None,
        parent_node_id: parent,
        cached_parent_node_id: cached_parent,
        start_byte: Some(node.start_byte),
        end_byte: Some(node.end_byte),
        cached_hash: None,
        current_hash: Some(node.hash_for(mode).clone()),
        node_count: node.node_count(),
    }
}

fn removed(
    node: &HashedNode,
    parent: Option<u64>,
    cached_parent: Option<u64>,
    mode: HashMode,
) -> ChangedSubtree {
    ChangedSubtree {
        change: ChangeKind::Removed,
        kind: node.kind.clone(),
        node_id: None,
        cached_node_id: Some(node.node_id),
        parent_node_id: parent,
        cached_parent_node_id: cached_parent,
        start_byte: None,
        end_byte: None,
        cached_hash: Some(node.hash_for(mode).clone()),
        current_hash: None,
        node_count: node.node_count(),
    }
}

fn modified(
    cached: &HashedNode,
    current: &HashedNode,
    parent: Option<u64>,
    cached_parent: Option<u64>,
    mode: HashMode,
) -> ChangedSubtree {
    ChangedSubtree {
        change: ChangeKind::Modified,
        kind: current.kind.clone(),
        node_id: Some(current.node_id),
        cached_node_id: Some(cached.node_id),
        parent_node_id: parent,
        cached_parent_node_id: cached_parent,
        start_byte: Some(current.start_byte),
        end_byte: Some(current.end_byte),
        cached_hash: Some(cached.hash_for(mode).clone()),
        current_hash: Some(current.hash_for(mode).clone()),
        node_count: current.node_count(),
    }
}

/// Compare an aligned pair of nodes, descending only where hashes differ.
fn walk(
    cached: &HashedNode,
    current: &HashedNode,
    mode: HashMode,
    parent: Option<u64>,
    cached_parent: Option<u64>,
    cached_ancestors: &mut Vec<u64>,
    diff: &mut CacheDiff,
) {
    if cached.hash_for(mode) == current.hash_for(mode) {
        diff.unchanged_subtree_roots.push(current.node_id);
        return;
    }

    // The hashes differ, so this node and every cached ancestor of it needs
    // a fresh hash regardless of how the difference is attributed below.
    diff.invalidated_node_ids.extend(cached_ancestors.iter());
    diff.invalidated_node_ids.push(cached.node_id);

    let both_interior = !cached.children.is_empty() && !current.children.is_empty();
    if cached.kind != current.kind || !both_interior {
        diff.changes
            .push(modified(cached, current, parent, cached_parent, mode));
        return;
    }

    cached_ancestors.push(cached.node_id);
    for pairing in align(&cached.children, &current.children, mode) {
        match pairing {
            Pairing::Matched(c, n) => walk(
                &cached.children[c],
                &current.children[n],
                mode,
                Some(current.node_id),
                Some(cached.node_id),
                cached_ancestors,
                diff,
            ),
            Pairing::OnlyCached(c) => diff.changes.push(removed(
                &cached.children[c],
                Some(current.node_id),
                Some(cached.node_id),
                mode,
            )),
            Pairing::OnlyCurrent(n) => diff.changes.push(added(
                &current.children[n],
                Some(current.node_id),
                Some(cached.node_id),
                mode,
            )),
        }
    }
    cached_ancestors.pop();
}

enum Pairing {
    Matched(usize, usize),
    OnlyCached(usize),
    OnlyCurrent(usize),
}

/// Guard against a pathological longest-common-subsequence table on nodes
/// with very large child lists; beyond this product the alignment falls back
/// to positional pairing, which is still correct (it just attributes
/// insertions less precisely).
const MAX_LCS_CELLS: usize = 1 << 20;

/// Align two child lists so that identical subtrees pair up even when
/// children were inserted or deleted around them.
fn align(cached: &[HashedNode], current: &[HashedNode], mode: HashMode) -> Vec<Pairing> {
    if cached.len().saturating_mul(current.len()) > MAX_LCS_CELLS {
        return positional(cached.len(), current.len());
    }

    let (rows, cols) = (cached.len() + 1, current.len() + 1);
    let mut table = vec![0usize; rows * cols];
    for i in (0..cached.len()).rev() {
        for j in (0..current.len()).rev() {
            table[i * cols + j] = if cached[i].hash_for(mode) == current[j].hash_for(mode) {
                table[(i + 1) * cols + j + 1] + 1
            } else {
                table[(i + 1) * cols + j].max(table[i * cols + j + 1])
            };
        }
    }

    // Anchors: the longest run of children whose hashes match outright.
    // Anchoring on them first is what keeps untouched siblings out of the
    // report when a child is inserted or deleted next to them.
    let mut anchors = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < cached.len() && j < current.len() {
        if cached[i].hash_for(mode) == current[j].hash_for(mode) {
            anchors.push((i, j));
            i += 1;
            j += 1;
        } else if table[(i + 1) * cols + j] >= table[i * cols + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }

    let mut out = Vec::with_capacity(cached.len().max(current.len()));
    let (mut i, mut j) = (0usize, 0usize);
    for (anchor_i, anchor_j) in anchors
        .iter()
        .copied()
        .chain(std::iter::once((cached.len(), current.len())))
    {
        emit_gap(&mut out, cached, current, i..anchor_i, j..anchor_j);
        if anchor_i < cached.len() {
            out.push(Pairing::Matched(anchor_i, anchor_j));
        }
        i = anchor_i + 1;
        j = anchor_j + 1;
    }
    out
}

/// Align the children between two anchors. Nothing in this range hashes
/// equal to its counterpart, so same-kind children are paired up to let the
/// walk attribute the change to the deepest node that actually differs,
/// and the remainder is reported as inserted/deleted.
fn emit_gap(
    out: &mut Vec<Pairing>,
    cached: &[HashedNode],
    current: &[HashedNode],
    cached_range: std::ops::Range<usize>,
    current_range: std::ops::Range<usize>,
) {
    let (cached_start, current_start) = (cached_range.start, current_range.start);
    let paired = cached_range.len().min(current_range.len());
    for offset in 0..paired {
        let (c, n) = (cached_start + offset, current_start + offset);
        if cached[c].kind == current[n].kind {
            out.push(Pairing::Matched(c, n));
        } else {
            out.push(Pairing::OnlyCached(c));
            out.push(Pairing::OnlyCurrent(n));
        }
    }
    out.extend((cached_start + paired..cached_range.end).map(Pairing::OnlyCached));
    out.extend((current_start + paired..current_range.end).map(Pairing::OnlyCurrent));
}

fn positional(cached_len: usize, current_len: usize) -> Vec<Pairing> {
    let common = cached_len.min(current_len);
    let mut out: Vec<Pairing> = (0..common).map(|i| Pairing::Matched(i, i)).collect();
    out.extend((common..cached_len).map(Pairing::OnlyCached));
    out.extend((common..current_len).map(Pairing::OnlyCurrent));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a node whose hashes are derived from `tag`, so tests can state
    /// "these two nodes are the same subtree" simply by reusing a tag.
    fn leaf(node_id: u64, kind: &str, tag: &str) -> HashedNode {
        HashedNode {
            node_id,
            kind: kind.to_string(),
            start_byte: node_id as usize,
            end_byte: node_id as usize + 1,
            hash: NodeHash::from_bytes(format!("s:{kind}:{tag}").as_bytes()),
            content_hash: NodeHash::from_bytes(format!("c:{kind}:{tag}").as_bytes()),
            children: Vec::new(),
        }
    }

    fn branch(node_id: u64, kind: &str, children: Vec<HashedNode>) -> HashedNode {
        let structural: Vec<&NodeHash> = children.iter().map(|c| &c.hash).collect();
        let hash = symbotree_core::structural_hash(kind, &structural);
        let content: Vec<&NodeHash> = children.iter().map(|c| &c.content_hash).collect();
        let content_hash = symbotree_core::content_hash(kind, None, &content);
        HashedNode {
            node_id,
            kind: kind.to_string(),
            start_byte: 0,
            end_byte: 0,
            hash,
            content_hash,
            children,
        }
    }

    #[test]
    fn identical_trees_report_no_changes() {
        let tree = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a"), leaf(2, "stmt", "b")],
        );
        let diff = diff_trees("m.py", Some(&tree), &tree, HashMode::Content);
        assert!(diff.is_unchanged());
        assert!(!diff.is_content_change());
        assert!(!diff.is_cold_cache());
        assert_eq!(diff.unchanged_subtree_roots, vec![0]);
        assert!(diff.invalidated_node_ids.is_empty());
    }

    /// HEAL-sast-first-parse-delta: cold full-tree Added is work sizing, not
    /// content Δ vs a prior version.
    #[test]
    fn cold_cache_is_not_content_change() {
        let tree = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a"), leaf(2, "stmt", "b")],
        );
        let diff = diff_trees("m.py", None, &tree, HashMode::Content);
        assert!(!diff.was_cached);
        assert!(diff.is_cold_cache());
        assert!(!diff.is_unchanged());
        assert!(!diff.is_content_change());
        assert_eq!(diff.changes.len(), 1);
        assert_eq!(diff.changes[0].change, ChangeKind::Added);
    }

    #[test]
    fn warm_modified_leaf_is_content_change() {
        let cached = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a"), leaf(2, "stmt", "b")],
        );
        let current = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a-prime"), leaf(2, "stmt", "b")],
        );
        let diff = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert!(diff.was_cached);
        assert!(!diff.is_cold_cache());
        assert!(!diff.is_unchanged());
        assert!(diff.is_content_change());
    }

    #[test]
    fn a_modified_leaf_does_not_drag_in_its_siblings() {
        let cached = branch(
            0,
            "module",
            vec![
                leaf(1, "stmt", "a"),
                branch(2, "block", vec![leaf(3, "stmt", "b"), leaf(4, "stmt", "c")]),
            ],
        );
        let current = branch(
            0,
            "module",
            vec![
                leaf(1, "stmt", "a"),
                branch(
                    2,
                    "block",
                    vec![leaf(3, "stmt", "b"), leaf(4, "stmt", "EDITED")],
                ),
            ],
        );

        let diff = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert_eq!(diff.changes.len(), 1);
        assert_eq!(diff.changes[0].change, ChangeKind::Modified);
        assert_eq!(diff.changes[0].node_id, Some(4));
        assert_eq!(diff.changes[0].parent_node_id, Some(2));
        assert_eq!(diff.changed_node_count(), 1);
        // Untouched siblings stay reusable at both levels of the tree.
        assert!(diff.unchanged_subtree_roots.contains(&1));
        assert!(diff.unchanged_subtree_roots.contains(&3));
        // The Merkle path (leaf -> block -> module) is what needs rehashing.
        assert_eq!(diff.invalidated_node_ids, vec![0, 2, 4]);
    }

    #[test]
    fn an_inserted_child_is_the_only_reported_change() {
        let cached = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a"), leaf(2, "stmt", "b")],
        );
        let current = branch(
            0,
            "module",
            vec![
                leaf(1, "stmt", "a"),
                leaf(2, "stmt", "inserted"),
                leaf(3, "stmt", "b"),
            ],
        );

        let diff = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert_eq!(diff.changes.len(), 1);
        assert_eq!(diff.changes[0].change, ChangeKind::Added);
        assert_eq!(diff.changes[0].node_id, Some(2));
        assert_eq!(diff.unchanged_subtree_roots, vec![1, 3]);
    }

    #[test]
    fn a_deleted_child_is_the_only_reported_change() {
        let cached = branch(
            0,
            "module",
            vec![
                leaf(1, "stmt", "a"),
                leaf(2, "stmt", "doomed"),
                leaf(3, "stmt", "b"),
            ],
        );
        let current = branch(
            0,
            "module",
            vec![leaf(1, "stmt", "a"), leaf(2, "stmt", "b")],
        );

        let diff = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert_eq!(diff.changes.len(), 1);
        assert_eq!(diff.changes[0].change, ChangeKind::Removed);
        assert_eq!(diff.changes[0].cached_node_id, Some(2));
        assert_eq!(diff.changes[0].node_id, None);
        assert_eq!(diff.unchanged_subtree_roots, vec![1, 2]);
    }

    #[test]
    fn structural_mode_ignores_content_only_edits() {
        // Same shape, different leaf text: the content hashes differ while
        // the structural hashes do not.
        let mut cached = branch(0, "module", vec![leaf(1, "identifier", "total")]);
        let current = branch(0, "module", vec![leaf(1, "identifier", "sum")]);
        cached.children[0].hash = current.children[0].hash.clone();
        cached.hash = current.hash.clone();

        assert!(diff_trees("m.py", Some(&cached), &current, HashMode::Structural).is_unchanged());
        let content = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert_eq!(content.changes.len(), 1);
        assert_eq!(content.changes[0].node_id, Some(1));
    }

    #[test]
    fn a_replaced_subtree_is_reported_once_not_per_descendant() {
        let cached = branch(
            0,
            "module",
            vec![branch(
                1,
                "block",
                vec![leaf(2, "stmt", "a"), leaf(3, "stmt", "b")],
            )],
        );
        let current = branch(
            0,
            "module",
            vec![branch(
                1,
                "block",
                vec![leaf(2, "stmt", "x"), leaf(3, "stmt", "y")],
            )],
        );

        let diff = diff_trees("m.py", Some(&cached), &current, HashMode::Content);
        assert_eq!(diff.changes.len(), 2, "{:?}", diff.changes);
        assert!(diff
            .changes
            .iter()
            .all(|c| c.change == ChangeKind::Modified));
        assert_eq!(diff.changed_node_ids(), vec![2, 3]);
    }
}
