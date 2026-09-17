//! PARSER-104: cross-language ASG edges live in the directed `edges` table
//! with non-`ast_child` edge types, stay consistent with the CACHE-201 schema,
//! and do not disturb tree / Merkle / differential-scan invariants.

use std::path::PathBuf;
use symbotree_cache::AstCache;
use symbotree_core::{AsgEdgeType, Language, MaskPolicy};
use symbotree_parser::{map_cross_language_boundaries, parse_source_with, AsgParseUnit};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn unit(relative: &str) -> AsgParseUnit {
    let path = workspace_root().join(relative);
    let source = std::fs::read_to_string(&path).unwrap();
    let display = relative.to_string();
    let language = Language::from_path(&display);
    let parsed = parse_source_with(&display, &source, language, MaskPolicy::disabled()).unwrap();
    AsgParseUnit { parsed, source }
}

#[test]
fn go_cpp_asg_edges_persist_in_cache_schema() {
    let units = [
        unit("samples/asg/handler.go"),
        unit("samples/asg/memory.cpp"),
        unit("samples/asg/memory.h"),
    ];
    let mapping = map_cross_language_boundaries(&units);
    assert!(
        mapping
            .connection_labels()
            .iter()
            .any(|l| l == "Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)"),
        "labels={:?}",
        mapping.connection_labels()
    );

    let mut cache = AstCache::open_in_memory().unwrap();
    for unit in &units {
        cache.upsert_parse(&unit.parsed).unwrap();
    }
    let paths: Vec<String> = units.iter().map(|u| u.parsed.path.clone()).collect();
    cache.replace_asg_edges(&paths, &mapping.edges).unwrap();
    cache.validate_schema().unwrap();

    let asg = cache.asg_edges().unwrap();
    assert!(
        asg.iter().any(|e| {
            e.from_language == Language::Go
                && e.to_language == Language::Cpp
                && e.from_path.contains("handler.go")
                && e.to_path.contains("memory.cpp")
                && (e.edge_type == AsgEdgeType::SharedMemory.as_str()
                    || e.edge_type == AsgEdgeType::FfiCall.as_str())
        }),
        "ASG edges missing Handler->MemoryPointer link: {asg:?}"
    );

    // Tree edges remain ast_child-only and still mirror parent_node_id.
    let tree_edges = cache.edges("samples/asg/handler.go").unwrap();
    assert!(!tree_edges.is_empty());
    assert!(
        asg.iter().all(|e| e.edge_type != AsgEdgeType::AST_CHILD),
        "asg_edges leaked ast_child rows"
    );

    // Re-parse leaves Merkle verification green and a zero-diff scan.
    for unit in &units {
        let report = cache.verify_merkle(&unit.parsed.path).unwrap();
        assert!(
            report.is_consistent(),
            "merkle broken for {}",
            unit.parsed.path
        );
        let diff = cache.diff_parse(&unit.parsed).unwrap();
        assert!(
            diff.is_unchanged(),
            "ASG mapping must not invalidate unchanged trees ({})",
            unit.parsed.path
        );
    }
}

#[test]
fn asg_edges_cleared_on_replace_and_survive_unrelated_ast_child_queries() {
    let units = [
        unit("samples/asg/handler.go"),
        unit("samples/asg/memory.cpp"),
    ];
    let mapping = map_cross_language_boundaries(&units);
    let mut cache = AstCache::open_in_memory().unwrap();
    for unit in &units {
        cache.upsert_parse(&unit.parsed).unwrap();
    }
    let paths: Vec<String> = units.iter().map(|u| u.parsed.path.clone()).collect();
    cache.replace_asg_edges(&paths, &mapping.edges).unwrap();
    assert!(!cache.asg_edges().unwrap().is_empty());

    cache.replace_asg_edges(&paths, &[]).unwrap();
    assert!(cache.asg_edges().unwrap().is_empty());
    // Tree edges untouched.
    assert!(!cache.edges("samples/asg/handler.go").unwrap().is_empty());
}

#[test]
fn world_4011_cross_file_extracted_inferred_ambiguous() {
    let a_src = include_str!("../../../samples/world-4011/a.rs");
    let b_src = include_str!("../../../samples/world-4011/b.rs");
    let c_src = include_str!("../../../samples/world-4011/c.rs");
    let files = [
        ("samples/world-4011/a.rs", a_src),
        ("samples/world-4011/b.rs", b_src),
        ("samples/world-4011/c.rs", c_src),
    ];
    let mut cache = AstCache::open_in_memory().unwrap();
    for (path, src) in files {
        let parsed = parse_source_with(path, src, Language::Rust, MaskPolicy::disabled()).unwrap();
        cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
    }
    let honesty = cache.resolve_cross_file_edges().unwrap();
    assert!(
        honesty.extracted_n >= 1,
        "explicit use crate::b::foo must EXTRACT: {honesty:?}"
    );
    assert!(
        honesty.inferred_n >= 1,
        "unique_n name-only hit must INFER: {honesty:?}"
    );
    assert!(
        honesty.ambiguous_n >= 1,
        "collision() with two decls must be AMBIGUOUS: {honesty:?}"
    );

    let asg = cache.asg_edges().unwrap();
    let extracted: Vec<_> = asg
        .iter()
        .filter(|e| e.confidence == "EXTRACTED" && e.from_path.contains("a.rs"))
        .collect();
    assert!(
        extracted
            .iter()
            .any(|e| { e.edge_type == AsgEdgeType::Calls.as_str() && e.to_path.contains("b.rs") }),
        "EXTRACTED calls a→b missing: {asg:?}"
    );
    assert!(
        extracted.iter().any(|e| e.allows_surgery_bind()),
        "EXTRACTED must allow surgery bind"
    );

    let inferred: Vec<_> = asg.iter().filter(|e| e.confidence == "INFERRED").collect();
    assert!(
        inferred.iter().any(|e| e.to_path.contains("b.rs")),
        "INFERRED unique_n → b.rs missing: {asg:?}"
    );
    assert!(
        inferred.iter().all(|e| !e.allows_surgery_bind()),
        "INFERRED must never be a surgery address: {inferred:?}"
    );

    let ambiguous: Vec<_> = asg.iter().filter(|e| e.confidence == "AMBIGUOUS").collect();
    assert!(!ambiguous.is_empty(), "AMBIGUOUS stub missing: {asg:?}");
    assert!(
        ambiguous.iter().all(|e| !e.allows_surgery_bind()),
        "AMBIGUOUS must never be a surgery address"
    );
    assert!(
        ambiguous.iter().all(|e| !e.is_traversable(true)),
        "AMBIGUOUS must never be a traversable hop"
    );

    cache.validate_schema().unwrap();
}
