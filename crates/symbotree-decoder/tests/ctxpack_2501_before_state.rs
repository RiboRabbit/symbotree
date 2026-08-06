//! CTXPACK-2501 before-state: multi-intent / Excise / Inject heal commits still
//! pay whole-file `upsert_parse` (F2) while single-target Replace stays surgical.
//!
//! This ticket does **not** rewrite `commit_cache_surgical`. After-state for the
//! planner lives in a future `ctxpack_2502_after_state.rs`.

use std::path::PathBuf;
use symbotree_cache::{take_last_cache_write_churn, AstCache};
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    decode_with_rollback, excise_with_stage4_guard, find_named_subtree, DecodeRequest,
    Stage4GuardOptions, TxnOutcome,
};
use symbotree_engine::smt::BudgetStats;
use symbotree_engine::{
    BmcReport, BmcScope, CascadingFallback, GateVerdict, GatekeepingReport, SatResult,
};
use symbotree_parser::parse_source;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn raw_sql_fixture() -> (String, String) {
    let path = workspace_root().join("samples/intent/raw_sql.c");
    let source = std::fs::read_to_string(&path).expect("read raw_sql.c");
    (path.to_string_lossy().into_owned(), source)
}

fn cascade_fixture() -> (String, String) {
    let path = workspace_root().join("samples/intent/rollback_cascade.c");
    let source = std::fs::read_to_string(&path).expect("read rollback_cascade.c");
    (path.to_string_lossy().into_owned(), source)
}

fn stage4_timeout_report() -> GatekeepingReport {
    let mut report = GatekeepingReport::poisoned();
    report.verdict = GateVerdict::TimedOut;
    report.decoder_admitted = false;
    report.sat = SatResult::Timeout;
    report.violations = vec!["smt_timeout".into(), "cascading_constraint_fallback".into()];
    report.bmc = Some(BmcReport {
        scope: BmcScope {
            modified_hashes: vec![],
            parent_hashes: vec![],
            child_hashes: vec![],
            scope_hashes: vec![],
            excluded_global_symbols: 16,
            evaluated_global: false,
        },
        budget: BudgetStats {
            budget_ms: 50,
            elapsed_ms: 50,
            timed_out: true,
        },
        fallback: Some(CascadingFallback::timeout()),
        np_hard_injected: true,
    });
    report
}

/// Control: Replace-only surgical path must not regress while 2501 measures F2.
#[test]
fn ctxpack_2501_before_state_replace_still_surgical() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "CTXPACK-2501 Replace control".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source,
        intents: vec![intent],
        require_smt_admission: false,
    };
    let report = decode_with_rollback(&mut cache, &request, None, None, false, true).unwrap();
    assert!(report.replaced >= 1);

    let churn = take_last_cache_write_churn();
    assert!(churn.install_subtree_count >= 1);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 56);
    assert_eq!(churn.nodes_inserted, 42);
}

/// Multi-intent Replace+Inject: historical F2 at 2501; closed by CTXPACK-2602 L3e.
#[test]
fn ctxpack_2501_before_state_multi_intent_pays_full_upsert() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let bound = find_named_subtree(&parsed.root, &source, "execute_sql_bound").unwrap();
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intents = vec![
        SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "replace RawSQLExecution".into(),
        },
        SurgeryIntent {
            target_hash: bound.hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: "inject risk_guard".into(),
        },
    ];
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source,
        intents,
        require_smt_admission: false,
    };
    let report = decode_with_rollback(&mut cache, &request, None, None, false, true).unwrap();
    assert!(report.replaced >= 1);
    assert!(report.injected >= 1);

    let churn = take_last_cache_write_churn();
    // Historical 2501 before-state: upsert=1 deleted=197. CTXPACK-2602 → surgical.
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.install_subtree_count >= 2);
    assert!(churn.nodes_deleted < file_nodes_before);

    eprintln!("CTXPACK-2501/2602 multi-intent Replace+Inject (now L3e):");
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// Single Inject: historical F2 at 2501; closed by CTXPACK-2602 L3d attach.
#[test]
fn ctxpack_2501_before_state_single_inject_pays_full_upsert() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let bound = find_named_subtree(&parsed.root, &source, "execute_sql_bound").unwrap();
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: bound.hash.clone(),
        operation: SurgeryOp::Inject {
            replacement_kind: "risk_guard".into(),
        },
        rationale: "CTXPACK-2501 single Inject — closed by 2602 L3d".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source,
        intents: vec![intent],
        require_smt_admission: false,
    };
    let report = decode_with_rollback(&mut cache, &request, None, None, false, true).unwrap();
    assert!(report.injected >= 1);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.install_subtree_count >= 1);
    assert!(churn.nodes_deleted < file_nodes_before);

    eprintln!(
        "CTXPACK-2501/2602 single Inject (now L3d): upsert={} install={} deleted={}",
        churn.full_upsert_count, churn.install_subtree_count, churn.nodes_deleted
    );
}

/// Single Excise: historical F2 at 2501; closed by CTXPACK-2602 L3d detach.
#[test]
fn ctxpack_2501_before_state_single_excise_pays_full_upsert() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "execute_sql").unwrap();
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "CTXPACK-2501 single Excise — closed by 2602 L3d".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source,
        intents: vec![intent],
        require_smt_admission: false,
    };
    let report = decode_with_rollback(&mut cache, &request, None, None, false, true).unwrap();
    assert!(report.excised >= 1);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.install_subtree_count >= 1);
    assert!(churn.nodes_deleted < file_nodes_before);

    eprintln!(
        "CTXPACK-2501/2602 single Excise (now L3d): upsert={} install={} deleted={}",
        churn.full_upsert_count, churn.install_subtree_count, churn.nodes_deleted
    );
}

/// DECODER-504 Stage-4 Deny pin must hold while planner work is open.
#[test]
fn ctxpack_2501_before_state_stage4_deny_still_cache_untouched() {
    let (path, source) = cascade_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "CascadeTarget")
        .expect("CascadeTarget function_definition");

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let baseline_root = cache.root_hash(&path).unwrap().expect("root");
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "stage4 deny 2501 before-state".into(),
    };
    let gate = stage4_timeout_report();
    let outcome = excise_with_stage4_guard(
        &mut cache,
        &path,
        &source,
        Language::Cpp,
        &[intent],
        Stage4GuardOptions {
            gatekeeping: Some(&gate),
            durable_path: None,
            commit_durable: false,
            commit_cache: true,
        },
    )
    .unwrap();

    match outcome {
        TxnOutcome::RolledBack {
            rollback,
            speculative_applied,
        } => {
            assert!(speculative_applied);
            assert!(rollback.pointer_reset);
            assert!(rollback.cache_untouched);
            assert!(!rollback.reparsed);
            assert!(rollback.within_5ms);
        }
        TxnOutcome::Committed { .. } => panic!("Stage 4 Deny must not commit"),
    }

    assert_eq!(
        cache.root_hash(&path).unwrap().as_ref(),
        Some(&baseline_root)
    );
}
