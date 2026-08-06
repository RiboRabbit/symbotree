//! CTXPACK-2502 after-state: L3a/L3b/L3c surgical installs when legal;
//! remaining F2 surfaces (root-parent Excise/Inject, mixed root LCA) still
//! upsert. Stage-4 Deny stays cache_untouched.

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

/// L3a control: single-target Replace still surgical (2402/2403 currency).
#[test]
fn ctxpack_2502_after_state_replace_control_still_surgical() {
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
        rationale: "CTXPACK-2502 Replace control".into(),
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

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());
}

/// L3b: N× disjoint Replace → N× install_subtree, no full upsert.
#[test]
fn ctxpack_2502_after_state_nx_disjoint_replace_uses_install_subtree() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let a = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let b = find_named_subtree(&parsed.root, &source, "execute_sql").unwrap();
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intents = vec![
        SurgeryIntent {
            target_hash: a.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "L3b Replace RawSQLExecution".into(),
        },
        SurgeryIntent {
            target_hash: b.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_node".into(),
            },
            rationale: "L3b Replace execute_sql".into(),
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
    assert!(
        churn.install_subtree_count >= 2,
        "L3b disjoint Replace must N× install (got {})",
        churn.install_subtree_count
    );
    assert_eq!(churn.full_upsert_count, 0);
    assert!(
        churn.nodes_deleted < file_nodes_before,
        "nodes_deleted {} must be ≪ whole-file {}",
        churn.nodes_deleted,
        file_nodes_before
    );

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2502 after-state (L3b N× disjoint Replace):");
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// Nested Excise (non-root parent): parent install_subtree, not whole-file upsert.
#[test]
fn ctxpack_2502_after_state_nested_excise_uses_parent_install() {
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
        rationale: "CTXPACK-2502 nested Excise".into(),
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
    assert!(
        churn.install_subtree_count >= 1,
        "nested Excise must parent-install (got {})",
        churn.install_subtree_count
    );
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.nodes_deleted < file_nodes_before);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());
}

/// L3c: Replace parent + nested Excise → one LCA install (ancestor overlap).
#[test]
fn ctxpack_2502_after_state_lca_cover_uses_one_install() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let func = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let stmt = find_first_kind(func, "expression_statement")
        .expect("expression_statement under RawSQLExecution");
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intents = vec![
        SurgeryIntent {
            target_hash: func.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "L3c Replace parent".into(),
        },
        SurgeryIntent {
            target_hash: stmt.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "L3c nested Excise (subsumed / LCA)".into(),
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
    assert!(report.fidelity.outside_identical);

    let churn = take_last_cache_write_churn();
    assert!(
        churn.install_subtree_count >= 1,
        "L3c LCA cover must install (got {})",
        churn.install_subtree_count
    );
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.nodes_deleted < file_nodes_before);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2502 after-state (L3c LCA cover):");
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// Illegal / root-parent batch (historical 2502 F2 remainder): Replace+Inject
/// at file scope. Closed by CTXPACK-2602 L3e/L3d — now surgical.
#[test]
fn ctxpack_2502_after_state_illegal_multi_intent_still_upsert() {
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
            rationale: "inject risk_guard (CTXPACK-2602 L3d attach)".into(),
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
    // Was F2 upsert under 2502; CTXPACK-2602 L3e makes this surgical.
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.install_subtree_count >= 2);
    assert!(churn.nodes_deleted < file_nodes_before);
}

/// Root-level Excise (historical 2502 F2/F3 remainder). Closed by CTXPACK-2602 L3d.
#[test]
fn ctxpack_2502_after_state_root_excise_still_upsert() {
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
        rationale: "root Excise via CTXPACK-2602 L3d detach".into(),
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
}

/// DECODER-504 Stage-4 Deny pin must hold under the new planner.
#[test]
fn ctxpack_2502_after_state_stage4_deny_still_cache_untouched() {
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
        rationale: "stage4 deny 2502 after-state".into(),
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
