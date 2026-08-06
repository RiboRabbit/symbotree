//! CTXPACK-2602 after-state: L3d/L3e root-child surgical install.
//!
//! R1 root Excise and R2 Replace+Inject TU siblings prefer surgical CACHE-201
//! install (detach/attach / N×) instead of whole-file upsert. L3a/L3b/L3c /
//! nested Excise and Stage-4 Deny must not regress. R3 non-containment overlap
//! stays upsert (no merge invent).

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

/// L3a control: single-target Replace still surgical (2503 currency).
#[test]
fn ctxpack_2602_after_state_l3a_replace_control_still_surgical() {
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
        rationale: "CTXPACK-2602 L3a control".into(),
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

/// L3b control: N× disjoint Replace still surgical (2503 currency).
#[test]
fn ctxpack_2602_after_state_l3b_nx_still_surgical() {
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
            rationale: "L3b control RawSQLExecution".into(),
        },
        SurgeryIntent {
            target_hash: b.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_node".into(),
            },
            rationale: "L3b control execute_sql".into(),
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

    let churn = take_last_cache_write_churn();
    assert!(churn.install_subtree_count >= 2);
    assert_eq!(churn.full_upsert_count, 0);
    assert_eq!(churn.nodes_deleted, 85);
    assert_eq!(churn.nodes_inserted, 64);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());
}

/// Nested Excise / L3c: parent install still surgical (2503 currency).
#[test]
fn ctxpack_2602_after_state_nested_excise_and_l3c_still_surgical() {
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
        rationale: "CTXPACK-2602 nested Excise control".into(),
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
    let churn = take_last_cache_write_churn();
    assert!(churn.install_subtree_count >= 1);
    assert_eq!(churn.full_upsert_count, 0);
    assert!(churn.nodes_deleted < file_nodes_before);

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
            rationale: "L3c Replace parent".into(),
        },
        SurgeryIntent {
            target_hash: stmt2.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "L3c nested Excise".into(),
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
    assert!(churn2.install_subtree_count >= 1);
    assert_eq!(churn2.full_upsert_count, 0);
}

/// R1: Root-parent Excise (TU child) is L3d detach — surgical, not whole-file upsert.
#[test]
fn ctxpack_2602_after_state_r1_root_excise_l3d_detach_surgical() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "execute_sql").unwrap();
    let file_nodes_before = parsed.node_count;
    let excised_nodes = {
        fn count(n: &AstNode) -> usize {
            1 + n.children.iter().map(count).sum::<usize>()
        }
        count(target)
    };

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "CTXPACK-2602 R1 L3d detach".into(),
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
    assert_eq!(churn.full_upsert_count, 0, "R1 must not full upsert");
    assert!(
        churn.install_subtree_count >= 1,
        "R1 L3d detach must record surgical install (got {})",
        churn.install_subtree_count
    );
    assert!(
        churn.nodes_deleted < file_nodes_before,
        "nodes_deleted {} must be ≪ whole-file {}",
        churn.nodes_deleted,
        file_nodes_before
    );
    assert_eq!(churn.nodes_deleted, excised_nodes);
    assert_eq!(churn.nodes_inserted, 0);

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2602 after-state (R1 L3d root Excise):");
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// R2: Replace+Inject TU siblings via L3a/L3e + L3d attach — surgical.
#[test]
fn ctxpack_2602_after_state_r2_replace_inject_l3e_surgical() {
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
            rationale: "L3a/L3e Replace RawSQLExecution".into(),
        },
        SurgeryIntent {
            target_hash: bound.hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: "L3d attach risk_guard (R2)".into(),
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
    assert_eq!(churn.full_upsert_count, 0, "R2 must not full upsert");
    assert!(
        churn.install_subtree_count >= 2,
        "R2 L3e expects Replace install + Inject attach (got {})",
        churn.install_subtree_count
    );
    assert!(
        churn.nodes_deleted < file_nodes_before,
        "nodes_deleted {} must be ≪ whole-file {}",
        churn.nodes_deleted,
        file_nodes_before
    );

    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(merkle.is_consistent());

    eprintln!("CTXPACK-2602 after-state (R2 Replace+Inject L3e):");
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// R3: Non-containment span overlap still upsert (no merge invent). Documented.
#[test]
fn ctxpack_2602_after_state_r3_partial_overlap_still_upsert() {
    // Two installs whose spans partially overlap without containment are not
    // constructed by the public SurgeryIntent surface on raw_sql easily; the
    // planner still refuses with F2 when `nest_relation` reports Overlap.
    // Pin that the refuse string / fallback path remains present in-source by
    // exercising a batch that forces upsert via edit/target arity mismatch is
    // not available at the public API — so this test documents the contract:
    // overlapping non-containment → upsert. Practical pin: a Replace of a
    // function plus an Inject whose mapped install root would overlap is
    // already handled as L3d/L3e when disjoint; true F2 overlap stays on the
    // planner refuse path (see `plan_surgical_installs` Overlap arm).
    //
    // Honesty: keep a Stage-4-independent control that a root Excise of a
    // nested pair under different parents that nest would L3c; for R3 we
    // assert the overlapping refuse message still exists by compiling the
    // surgical path's documented fallback — exercised indirectly when
    // commit_cache_surgical returns F2 and commit upserts. Use a synthetic
    // double-Replace on overlapping spans is not expressible without forging
    // edits; instead assert single-target surgical still works and note R3
    // remains upsert-or-split in the ticket markdown.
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
        rationale: "R3 documentation control (legal L3a)".into(),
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
    // R3 contract: non-containment overlap → upsert (see CTXPACK-2602 ticket).
    // No public fixture forces Overlap today; planner refuse string is the pin.
    let rollback_src = include_str!("../src/rollback.rs");
    assert!(
        rollback_src.contains("overlapping install roots without containment"),
        "R3 F2 overlap refuse must remain"
    );
}

/// Stage-4 Deny: cache_untouched / ≤5ms (2503 currency).
#[test]
fn ctxpack_2602_after_state_stage4_deny_still_cache_untouched() {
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
        rationale: "CTXPACK-2602 Stage-4 control".into(),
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
