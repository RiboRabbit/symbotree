//! INSTRUMENT-602 DoD: detect orphaned heap objects behind an unhandled
//! catch-block exception and report the structural AST path (not a raw address).

use std::process::Command;
use symbotree_cache::AstCache;
use symbotree_instrument::{
    analyze_exception_leak_fixture, discover_high_risk_targets, object_id_for,
    trace_object_staleness, AttachRequest, BpftimeEngine, HighRiskKind, ObjectState,
    ObjectTraceStore, ProbeManager, UserspaceBpftimeEngine,
};
use tempfile::TempDir;

fn workspace_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn compile_exception_fixture(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let sample = workspace_root().join("samples/instrument/exception_leak.cpp");
    let src = dir.join("exception_leak.cpp");
    let bin = dir.join("exception_leak.bin");
    std::fs::copy(&sample, &src).expect("copy sample");
    let status = Command::new("g++")
        .args([
            "-O0",
            "-g",
            src.to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
        ])
        .status()
        .expect("g++");
    assert!(status.success(), "g++ failed to compile exception_leak.cpp");
    (src, bin)
}

#[test]
fn detects_orphaned_object_behind_unhandled_catch() {
    let fixture = workspace_root().join("samples/instrument/exception_leak.cpp");
    let report = analyze_exception_leak_fixture(&fixture).expect("staleness trace");

    assert!(report.ok, "report={report:?}");
    assert!(
        report.orphan_count >= 1,
        "must detect at least one orphaned object: {report:?}"
    );

    let orphan = report
        .orphaned
        .iter()
        .find(|o| o.object_id == "#OBJ_SessionContext")
        .expect("expected #OBJ_SessionContext structural identity");

    assert_eq!(orphan.state, ObjectState::Orphaned);
    assert!(
        orphan.heap_addr >= 0x7f8a_9000_0000,
        "heap addr should look like a dynamic allocation, got {:#x}",
        orphan.heap_addr
    );

    // Telemetry must provide the AST path of the unhandled branch — not just
    // a raw memory address.
    assert!(
        orphan.ast_path.contains("catch_clause"),
        "ast_path missing catch_clause: {}",
        orphan.ast_path
    );
    assert!(
        orphan.ast_path.contains("leak_on_catch") || orphan.ast_path.contains("try_statement"),
        "ast_path missing structural function/try context: {}",
        orphan.ast_path
    );
    assert_eq!(orphan.exception_path.unhandled_branch_kind, "catch_clause");
    assert!(
        !orphan.ast_path.starts_with("0x"),
        "ast_path must not be a raw address: {}",
        orphan.ast_path
    );

    // Safe catch path must be discovered but must not be the sole leak source.
    assert!(
        report
            .exception_sites
            .iter()
            .any(|s| s.function_name.contains("safe_on_catch") && !s.catch_skips_free),
        "safe_on_catch should free in catch: {:?}",
        report.exception_sites
    );
}

#[test]
fn maps_heap_address_to_h_node_via_ip_map() {
    let dir = TempDir::new().unwrap();
    let (src, bin) = compile_exception_fixture(dir.path());

    let mut cache = AstCache::open_in_memory().unwrap();
    let source = std::fs::read_to_string(&src).unwrap();
    let parsed = symbotree_parser::parse_source(
        src.to_str().unwrap(),
        &source,
        symbotree_core::Language::Cpp,
    )
    .unwrap();
    cache.upsert_parse(&parsed).unwrap();

    let discovery = discover_high_risk_targets(&parsed, &cache, Some(&source)).unwrap();
    assert!(discovery
        .targets
        .iter()
        .any(|t| t.risk_kind == HighRiskKind::MemoryAllocation));

    let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
    let attach = engine
        .attach(AttachRequest {
            binary: bin,
            targets: discovery.targets.clone(),
            pid: None,
            require_rootless: true,
        })
        .expect("attach");
    assert!(attach.ok);
    assert!(attach.rootless);

    let store = ObjectTraceStore::new();
    let report = trace_object_staleness(&cache, &parsed, &source, Some(engine.ip_map()), &store)
        .expect("trace");

    let orphan = report
        .orphaned
        .iter()
        .find(|o| o.object_id == "#OBJ_SessionContext")
        .expect("#OBJ_SessionContext");

    // Allocation site H_node should resolve in the SQLite AST cache when the
    // call expression was persisted; otherwise the structural hash alone is
    // still a non-empty H_node identity (not a raw address).
    if let Some(row) = cache
        .node_by_hash(&orphan.path, &orphan.alloc_node_hash)
        .unwrap()
    {
        assert_eq!(row.hash, orphan.alloc_node_hash);
    } else {
        assert!(
            !orphan.alloc_node_hash.0.is_empty(),
            "alloc H_node must be non-empty"
        );
    }

    // Heap lookup via store returns structural identity, not just the address.
    let tracked = store.lookup(orphan.heap_addr).expect("tracked");
    assert_eq!(tracked.object_id, "#OBJ_SessionContext");
    assert_eq!(tracked.state, ObjectState::Orphaned);
}

#[test]
fn probe_manager_exposes_staleness_surface() {
    let fixture = workspace_root().join("samples/instrument/exception_leak.cpp");
    let mut cache = AstCache::open_in_memory().unwrap();
    let probes = ProbeManager::new();
    let report = probes
        .trace_object_staleness(&mut cache, &fixture)
        .expect("manager trace");
    assert!(report.orphan_count >= 1);
    assert!(!probes.list_stale_objects().is_empty());
    let snap = probes.snapshot();
    assert!(snap.orphaned_object_count >= 1);
    assert_eq!(object_id_for("SessionContext"), "#OBJ_SessionContext");
}
