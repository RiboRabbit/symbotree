//! CTXPACK-2603 freeze proof: L3d/L3e root-child after-state currency.
//!
//! Pins CTXPACK-2601 §3 freeze equality under shipped L3d/L3e (+ 2503 shapes).
//! No planner rewrite — evidence-only. R1/R2 surgical; R3 F2 refuse held;
//! L3a/L3b/L3c/nested Excise and Stage-4 Deny must not regress.

use std::path::PathBuf;
use symbotree_cache::{take_last_cache_write_churn, AstCache};
use symbotree_core::{AstNode, Language, SurgeryIntent, SurgeryOp};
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

fn find_first_kind<'a>(node: &'a AstNode, kind: &str) -> Option<&'a AstNode> {
    if node.kind == kind {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_first_kind(child, kind) {
            return Some(hit);
        }
    }
    None
}

/// L3a control: install=1 upsert=0 deleted=56 inserted=42 (2503 currency).
#[test]
fn ctxpack_2603_freeze_l3a_replace_control_hold() {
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
        rationale: "CTXPACK-2603 L3a freeze".into(),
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
    assert!(report.fidelity.outside_identical);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.install_subtree_count, 1);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 56);
    assert_eq!(churn.nodes_inserted, 42);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());
}

/// L3b control: install=2 upsert=0 deleted=85 inserted=64 (2503 currency).
#[test]
fn ctxpack_2603_freeze_l3b_nx_hold() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let a = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let b = find_named_subtree(&parsed.root, &source, "execute_sql").unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intents = vec![
        SurgeryIntent {
            target_hash: a.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "L3b freeze RawSQLExecution".into(),
        },
        SurgeryIntent {
            target_hash: b.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_node".into(),
            },
            rationale: "L3b freeze execute_sql".into(),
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
    assert!(report.replaced >= 2);
    assert!(report.fidelity.outside_identical);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.install_subtree_count, 2);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 85);
    assert_eq!(churn.nodes_inserted, 64);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());
}

/// Nested Excise / L3c: install≥1 upsert=0 (2503 currency).
#[test]
fn ctxpack_2603_freeze_nested_excise_and_l3c_hold() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let func = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let stmt = find_first_kind(func, "expression_statement")
        .expect("expression_statement under RawSQLExecution");
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: stmt.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "CTXPACK-2603 nested Excise freeze".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source: source.clone(),
        intents: vec![intent],
        require_smt_admission: false,
    };
    let report = decode_with_rollback(&mut cache, &request, None, None, false, true).unwrap();
    assert!(report.excised >= 1);
    assert!(report.fidelity.outside_identical);
    let churn = take_last_cache_write_churn();
    assert!(churn.install_subtree_count >= 1);
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.nodes_deleted < file_nodes_before);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    // L3c: Replace parent + nested Excise → one LCA install.
    let mut cache2 = AstCache::open_in_memory().unwrap();
    let parsed2 = parse_source(&path, &source, Language::Cpp).unwrap();
    cache2.upsert_parse(&parsed2).unwrap();
    let _ = take_last_cache_write_churn();
    let func2 = find_named_subtree(&parsed2.root, &source, "RawSQLExecution").unwrap();
    let stmt2 = find_first_kind(func2, "expression_statement").unwrap();
    let intents = vec![
        SurgeryIntent {
            target_hash: func2.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "L3c Replace parent freeze".into(),
        },
        SurgeryIntent {
            target_hash: stmt2.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "L3c nested Excise freeze".into(),
        },
    ];
    let request2 = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source,
        intents,
        require_smt_admission: false,
    };
    let report2 = decode_with_rollback(&mut cache2, &request2, None, None, false, true).unwrap();
    assert!(report2.replaced >= 1);
    let churn2 = take_last_cache_write_churn();
    assert_eq!(churn2.install_subtree_count, 1);
    assert_eq!(churn2.full_upsert_count, 0);
    assert_eq!(churn2.nodes_deleted, 56);
    assert_eq!(churn2.nodes_inserted, 42);

    let merkle2 = cache2.verify_merkle(&path).unwrap();
    assert!(merkle2.is_consistent());
}

/// R1: Root Excise `execute_sql` L3d detach — install=1 upsert=0 deleted=29 inserted=0.
#[test]
fn ctxpack_2603_freeze_r1_root_excise_l3d_hold() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "execute_sql").unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "CTXPACK-2603 R1 L3d freeze".into(),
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
    assert!(report.fidelity.outside_identical);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.install_subtree_count, 1);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 29);
    assert_eq!(churn.nodes_inserted, 0);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2603 freeze (R1 L3d root Excise):");
    eprintln!(
        "  install={} upsert={} deleted={} inserted={}",
        churn.install_subtree_count,
        churn.full_upsert_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// R2: Replace+Inject TU siblings L3e — install=2 upsert=0 deleted=56 inserted=76.
#[test]
fn ctxpack_2603_freeze_r2_replace_inject_l3e_hold() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let bound = find_named_subtree(&parsed.root, &source, "execute_sql_bound").unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intents = vec![
        SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "L3a/L3e Replace freeze".into(),
        },
        SurgeryIntent {
            target_hash: bound.hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: "L3d attach freeze (R2)".into(),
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
    assert!(report.fidelity.outside_identical);

    let churn = take_last_cache_write_churn();
    assert_eq!(churn.install_subtree_count, 2);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 56);
    assert_eq!(churn.nodes_inserted, 76);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2603 freeze (R2 Replace+Inject L3e):");
    eprintln!(
        "  install={} upsert={} deleted={} inserted={}",
        churn.install_subtree_count,
        churn.full_upsert_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// R3: Non-containment span overlap — F2 upsert refuse string held (no merge invent).
#[test]
fn ctxpack_2603_freeze_r3_overlap_refuse_hold() {
    let rollback_src = include_str!("../src/rollback.rs");
    assert!(
        rollback_src.contains("overlapping install roots without containment"),
        "R3 F2 overlap refuse must remain"
    );
    // Honesty: legal L3a still surgical; R3 stays upsert-or-documented-refuse.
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
        rationale: "R3 freeze control (legal L3a)".into(),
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
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.install_subtree_count, 1);
}

/// Stage-4 Deny: cache_untouched / ≤5ms (2503 + DECODER-504 currency).
#[test]
fn ctxpack_2603_freeze_stage4_deny_cache_untouched_hold() {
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
        rationale: "CTXPACK-2603 Stage-4 freeze".into(),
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

/// Architect reject: whole-file root install is not the DoD; refuse string held.
#[test]
fn ctxpack_2603_freeze_no_naive_root_install_dod() {
    let rollback_src = include_str!("../src/rollback.rs");
    assert!(
        rollback_src.contains("root-level install not ratified"),
        "naive whole-file root install must stay refused as DoD"
    );
    // CTXPACK-2103 prepare hoist comment must remain (no prepare-in-loop regression).
    let cache_src = include_str!("../../symbotree-cache/src/lib.rs");
    assert!(
        cache_src.contains("CTXPACK-2103")
            && cache_src.contains("prepare once outside the climb"),
        "CTXPACK-2103 prepare hoist must remain"
    );
}
