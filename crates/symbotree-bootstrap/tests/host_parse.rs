//! BOOTSTRAP-701 DoD: Stage 1 host parse ingests the Symbotree Rust/C++
//! codebase without ERROR nodes, persists a faithful SQLite AST graph, and
//! asserts raw↔AST line/function parity.

use std::path::PathBuf;

use symbotree_bootstrap::{assert_host_parity, host_parse, HostParseOptions};
use symbotree_cache::AstCache;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn host_parse_self_ingests_without_error_nodes() {
    let root = workspace_root();
    let mut cache = AstCache::open_in_memory().expect("open in-memory cache");
    let report = host_parse(
        &root,
        &mut cache,
        &HostParseOptions {
            threads: Some(4),
            ..HostParseOptions::default()
        },
    )
    .expect("host_parse");

    assert!(
        report.error_free,
        "ERROR/MISSING nodes must be zero: {}",
        report.detail
    );
    assert_eq!(report.error_nodes, 0);
    assert!(
        report.files_parsed > 50,
        "expected a substantial host ingest, got {}",
        report.files_parsed
    );
    assert!(report.total_ast_nodes > report.total_ast_functions);
    assert!(report.functions_mapped > 0);
    assert_eq!(report.functions_mapped, report.total_ast_functions);
    assert!(report.hashes_faithful);
    assert_host_parity(&report).expect("parity DoD");
    assert!(report.ok, "{}", report.detail);

    // Spot-check: every mapped function H_node resolves in SQLite.
    for entity in report
        .mapped
        .iter()
        .filter(|e| matches!(e.kind, symbotree_bootstrap::MappedEntityKind::Function))
        .take(64)
    {
        let row = cache
            .node_by_hash(&entity.path, &entity.node_hash)
            .expect("node_by_hash")
            .unwrap_or_else(|| panic!("missing H_node for {}", entity.name));
        assert!(
            row.kind == "function_item"
                || row.kind == "function_signature_item"
                || row.kind == "function_definition",
            "unexpected kind {} for {}",
            row.kind,
            entity.name
        );
    }
}

#[test]
fn host_parse_maps_memory_pointers_when_present() {
    let root = workspace_root();
    let mut cache = AstCache::open_in_memory().expect("open in-memory cache");
    let report = host_parse(
        &root,
        &mut cache,
        &HostParseOptions {
            // Focus on samples + crates that exercise alloc sites.
            roots: vec!["samples".into(), "crates/symbotree-instrument".into()],
            threads: Some(2),
            ..HostParseOptions::default()
        },
    )
    .expect("host_parse samples/instrument");

    assert!(report.error_free, "{}", report.detail);
    assert!(
        report.memory_pointers_mapped > 0,
        "expected memory-pointer / allocation sites to map to H_node: {}",
        report.detail
    );
    for entity in report
        .mapped
        .iter()
        .filter(|e| matches!(e.kind, symbotree_bootstrap::MappedEntityKind::MemoryPointer))
    {
        assert!(
            cache
                .node_by_hash(&entity.path, &entity.node_hash)
                .unwrap()
                .is_some(),
            "memory pointer {} missing from cache",
            entity.name
        );
    }
}
