//! CACHE-202 acceptance tests: structural hashing and granular cache
//! invalidation against real Tree-sitter parses.

use std::path::PathBuf;
use symbotree_cache::{AstCache, ChangeKind, HashMode};
use symbotree_core::{Language, NodeHash, ParseResult};
use symbotree_parser::parse_source;

const PATH: &str = "samples/diff/file_A.cpp";

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn fixture(name: &str) -> String {
    let path = workspace_root().join("samples/diff").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
}

/// Parse `source` as if it were the contents of `samples/diff/file_A.cpp`,
/// so successive parses share one cache key -- i.e. two parses of "the same
/// file".
fn parse_as_file_a(source: &str) -> ParseResult {
    parse_source(PATH, source, Language::Cpp).expect("fixture parses")
}

/// Every node's `(kind, structural hash, content hash)` in preorder --
/// deliberately excluding byte offsets, which formatting legitimately moves.
fn hash_profile(parsed: &ParseResult) -> Vec<(String, NodeHash, NodeHash)> {
    fn walk(node: &symbotree_core::AstNode, out: &mut Vec<(String, NodeHash, NodeHash)>) {
        out.push((
            node.kind.clone(),
            node.hash.clone(),
            node.content_hash.clone(),
        ));
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    walk(&parsed.root, &mut out);
    out
}

// --- DoD: differential test on a formatting-only edit ----------------------

#[test]
fn whitespace_only_variant_keeps_the_root_hash_strictly_identical() {
    let original = parse_as_file_a(&fixture("file_A.cpp"));
    let reformatted = parse_as_file_a(&fixture("file_A_modified.cpp"));

    assert_ne!(
        original.source_hash, reformatted.source_hash,
        "fixtures must differ byte-wise, otherwise this proves nothing"
    );
    assert_eq!(
        original.root.hash, reformatted.root.hash,
        "the root H_node must be strictly identical across a formatting-only edit"
    );
    assert_eq!(original.root.content_hash, reformatted.root.content_hash);
    assert_eq!(original.node_count, reformatted.node_count);

    // Every individual node hash survives too, not just the root.
    assert_eq!(hash_profile(&original), hash_profile(&reformatted));
}

#[test]
fn reparsing_a_reformatted_file_reports_zero_changed_subtrees() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let original = parse_as_file_a(&fixture("file_A.cpp"));
    cache.upsert_parse(&original).unwrap();
    let cached_root = cache.root_hash(PATH).unwrap().unwrap();

    let reformatted = parse_as_file_a(&fixture("file_A_modified.cpp"));
    let report = cache.refresh_parse(&reformatted).unwrap();

    assert!(
        report.diff.is_unchanged(),
        "formatting-only edit reported changes: {:?}",
        report.diff.changes
    );
    assert_eq!(report.diff.invalidated_node_ids, Vec::<u64>::new());
    assert!(
        report.rewrote_rows,
        "byte offsets shifted, so the rows are refreshed even though no subtree changed"
    );
    assert_eq!(cache.root_hash(PATH).unwrap().unwrap(), cached_root);
    assert_eq!(
        cache.source_hash(PATH).unwrap().unwrap(),
        reformatted.source_hash
    );
}

#[test]
fn reparsing_byte_identical_source_writes_nothing() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let parsed = parse_as_file_a(&fixture("file_A.cpp"));
    cache.upsert_parse(&parsed).unwrap();

    let report = cache.refresh_parse(&parsed).unwrap();
    assert!(report.diff.is_unchanged());
    assert!(!report.rewrote_rows);
}

// --- DoD: comments and renames leave sibling subtrees cached ---------------

#[test]
fn added_comments_do_not_invalidate_anything() {
    let source = fixture("file_A.cpp");
    let commented = source.replace(
        "int total = a + b;",
        "// running total\n    int total = a + b; /* trailing */",
    );
    assert_ne!(source, commented);

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parse_as_file_a(&source)).unwrap();

    let with_comments = parse_as_file_a(&commented);
    assert!(with_comments.node_count > parse_as_file_a(&source).node_count);

    let diff = cache.diff_parse(&with_comments).unwrap();
    assert!(
        diff.is_unchanged(),
        "comment-only edit invalidated {:?}",
        diff.changes
    );
    assert_eq!(diff.cached_root_hash.unwrap(), with_comments.root.hash);
}

#[test]
fn a_rename_invalidates_only_the_enclosing_function() {
    let source = fixture("file_A.cpp");
    let renamed = source
        .replace("int total = a + b;", "int sum = a + b;")
        .replace("return total * SCALE;", "return sum * SCALE;");
    assert_ne!(source, renamed);

    let mut cache = AstCache::open_in_memory().unwrap();
    let original = parse_as_file_a(&source);
    cache.upsert_parse(&original).unwrap();

    let renamed = parse_as_file_a(&renamed);

    // Structurally the file is untouched: H_node is rename-invariant.
    let structural = cache
        .diff_parse_with(&renamed, HashMode::Structural)
        .unwrap();
    assert!(structural.is_unchanged(), "{:?}", structural.changes);
    assert_eq!(original.root.hash, renamed.root.hash);

    // By content, only the two renamed identifiers change; `describe` and
    // `main` keep their cached hashes.
    let diff = cache.diff_parse(&renamed).unwrap();
    assert!(!diff.changes.is_empty());
    assert!(
        diff.changes
            .iter()
            .all(|c| c.change == ChangeKind::Modified && c.kind == "identifier"),
        "expected only identifier modifications, got {:?}",
        diff.changes
    );

    let before = top_level_functions(&original);
    let after = top_level_functions(&renamed);
    assert_eq!(before.len(), 3);
    assert_eq!(before[1].content_hash, after[1].content_hash, "`describe`");
    assert_eq!(before[2].content_hash, after[2].content_hash, "`main`");
    assert_ne!(
        before[0].content_hash, after[0].content_hash,
        "`accumulate`"
    );

    // The unmodified siblings are explicitly reported as reusable, and are
    // absent from the invalidation set.
    let changed_spans: Vec<(usize, usize)> = diff
        .changes
        .iter()
        .map(|c| (c.start_byte.unwrap(), c.end_byte.unwrap()))
        .collect();
    for sibling in [&after[1], &after[2]] {
        assert!(
            !changed_spans
                .iter()
                .any(|(start, end)| *start >= sibling.start_byte && *end <= sibling.end_byte),
            "a change was attributed inside an untouched sibling function"
        );
        assert!(diff.unchanged_subtree_roots.contains(&sibling.id));
    }
}

// --- DoD: Merkle roll-up from a leaf change --------------------------------

#[test]
fn structural_leaf_change_propagates_to_the_root_hash() {
    let source = fixture("file_A.cpp");
    // `a + b` -> `a + b * 2`: one extra leaf deep inside `accumulate`.
    let edited = source.replace("int total = a + b;", "int total = a + b * 2;");

    let mut cache = AstCache::open_in_memory().unwrap();
    let original = parse_as_file_a(&source);
    cache.upsert_parse(&original).unwrap();
    let cached_root = cache.root_hash(PATH).unwrap().unwrap();

    let edited = parse_as_file_a(&edited);
    let diff = cache
        .diff_parse_with(&edited, HashMode::Structural)
        .unwrap();

    // The root hash moved: the leaf change rolled all the way up.
    assert_ne!(cached_root, edited.root.hash);

    // ...but only through the ancestors of the edit.
    let before = top_level_functions(&original);
    let after = top_level_functions(&edited);
    assert_ne!(before[0].hash, after[0].hash, "`accumulate` must change");
    assert_eq!(before[1].hash, after[1].hash, "`describe` must not change");
    assert_eq!(before[2].hash, after[2].hash, "`main` must not change");

    // Every reported change is inside `accumulate`. Node ids are assigned in
    // preorder, so a subtree owns a contiguous id range; a removal has no
    // current-side node of its own and is located by its parent instead.
    let edited_function = subtree_id_range(&after[0]);
    assert!(!diff.changes.is_empty());
    for change in &diff.changes {
        let anchor = change
            .node_id
            .or(change.parent_node_id)
            .expect("every change is anchored in the current parse");
        assert!(
            edited_function.contains(&anchor),
            "change {change:?} falls outside the edited function {edited_function:?}"
        );
    }

    // The Merkle path from the edit up to the file root is what needs
    // rehashing, and it is a small fraction of the tree.
    assert!(!diff.invalidated_node_ids.is_empty());
    assert!(
        diff.invalidated_node_ids.contains(&0),
        "root is invalidated"
    );
    assert!(diff.invalidated_node_ids.len() < original.node_count / 2);

    // The persisted Merkle tree matches after the refresh.
    let report = cache.refresh_parse(&edited).unwrap();
    assert!(report.rewrote_rows);
    assert_eq!(cache.root_hash(PATH).unwrap().unwrap(), edited.root.hash);
    assert!(cache.verify_merkle(PATH).unwrap().is_consistent());
}

/// The contiguous preorder id range owned by a subtree.
fn subtree_id_range(node: &symbotree_core::AstNode) -> std::ops::Range<u64> {
    fn count(node: &symbotree_core::AstNode) -> u64 {
        1 + node.children.iter().map(count).sum::<u64>()
    }
    node.id..node.id + count(node)
}

/// `function_definition` children of the translation unit, in source order:
/// `accumulate`, `describe`, `main`.
fn top_level_functions(parsed: &ParseResult) -> Vec<symbotree_core::AstNode> {
    parsed
        .root
        .children
        .iter()
        .filter(|c| c.kind == "function_definition")
        .cloned()
        .collect()
}

// --- Persistence of both hashes --------------------------------------------

#[test]
fn both_hashes_are_persisted_for_every_node() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let parsed = parse_as_file_a(&fixture("file_A.cpp"));
    cache.upsert_parse(&parsed).unwrap();

    assert_eq!(cache.root_hash(PATH).unwrap().unwrap(), parsed.root.hash);
    assert_eq!(
        cache.content_root_hash(PATH).unwrap().unwrap(),
        parsed.root.content_hash
    );

    let stored = cache.node_hashes(PATH).unwrap();
    assert_eq!(stored.len(), parsed.node_count);
    assert!(stored.iter().all(|(_, _, hash)| hash.as_str().len() == 64));

    let tree = cache.cached_tree(PATH).unwrap().unwrap();
    assert_eq!(tree.node_count(), parsed.node_count);
    assert_eq!(tree.hash, parsed.root.hash);
    assert_eq!(tree.content_hash, parsed.root.content_hash);

    // The structural Merkle tree is fully recomputable from the rows alone.
    let report = cache.verify_merkle(PATH).unwrap();
    assert!(report.is_consistent(), "{report:?}");
    assert_eq!(report.node_count, parsed.node_count);
}

#[test]
fn cold_cache_reports_the_whole_file_as_one_addition() {
    let cache = AstCache::open_in_memory().unwrap();
    let parsed = parse_as_file_a(&fixture("file_A.cpp"));

    let diff = cache.diff_parse(&parsed).unwrap();
    assert!(!diff.was_cached);
    assert!(diff.is_cold_cache());
    assert!(!diff.is_content_change());
    assert!(!diff.is_unchanged());
    assert_eq!(diff.changes.len(), 1);
    assert_eq!(diff.changes[0].change, ChangeKind::Added);
    assert_eq!(diff.changes[0].node_count, parsed.node_count);
}
