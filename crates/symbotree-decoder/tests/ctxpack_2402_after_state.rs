//! CTXPACK-2402 after-state: legal single-target Replace heal commits prefer
//! `install_subtree` over full-file `upsert_parse`. Multi-intent / Stage-4 Deny
//! keep the 2401 honesty pins (upsert fallback / cache_untouched).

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

fn count_nodes(node: &symbotree_core::AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

/// Legal single-target Replace: surgical install, not whole-file upsert.
#[test]
fn ctxpack_2402_after_state_raw_sql_replace_uses_install_subtree() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let surgical_candidate_nodes = count_nodes(target);
    let file_nodes_before = parsed.node_count;
    let baseline_source_hash = parsed.source_hash.clone();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "CTXPACK-2402 after-state Replace".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source: source.clone(),
        intents: vec![intent],
        require_smt_admission: false,
    };

    let report = decode_with_rollback(&mut cache, &request, None, None, false, true)
        .expect("approved heal commit");
    assert!(report.rollback.is_none());
    assert!(report.reparsed_ok);
    assert!(report.fidelity.outside_identical);
    assert!(report.replaced >= 1);

    let churn = take_last_cache_write_churn();
    assert!(
        churn.install_subtree_count >= 1,
        "legal Replace must install_subtree (got {})",
        churn.install_subtree_count
    );
    assert_eq!(
        churn.full_upsert_count, 0,
        "legal Replace must not full-upsert on commit"
    );
    assert!(
        churn.nodes_deleted < file_nodes_before,
        "nodes_deleted {} must be ≪ whole-file {}",
        churn.nodes_deleted,
        file_nodes_before
    );
    // Expect deletes ≈ surgical candidate / new subtree size, not 197.
    assert!(
        churn.nodes_deleted <= surgical_candidate_nodes + 8,
        "nodes_deleted {} should track subtree (~{}), not whole file",
        churn.nodes_deleted,
        surgical_candidate_nodes
    );
    assert!(
        churn.nodes_inserted < file_nodes_before,
        "nodes_inserted {} should be subtree-sized, not full file {}",
        churn.nodes_inserted,
        file_nodes_before
    );

    // L6: files.source_hash refreshed after surgical install.
    let after_hash = cache.source_hash(&path).unwrap().expect("source_hash");
    assert_ne!(
        after_hash, baseline_source_hash,
        "source_hash must change after heal commit"
    );
    let merkle = cache.verify_merkle(&path).unwrap();
    assert!(
        merkle.is_consistent(),
        "merkle must stay consistent after surgical commit"
    );

    eprintln!("CTXPACK-2402 after-state (raw_sql Replace → heal commit):");
    eprintln!(
        "  file_nodes_before={file_nodes_before} surgical_candidate_nodes={surgical_candidate_nodes}"
    );
    eprintln!(
        "  full_upsert={} install_subtree={} deleted={} inserted={}",
        churn.full_upsert_count,
        churn.install_subtree_count,
        churn.nodes_deleted,
        churn.nodes_inserted
    );
}

/// Multi-intent (Replace + Inject): 2402 documents upsert fallback (F2) —
/// not N× install — until a disjoint-legal install planner lands.
#[test]
fn ctxpack_2402_after_state_multi_intent_falls_back_to_upsert() {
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
    // Documented policy: multi-intent → one upsert fallback (not N× install).
    assert_eq!(churn.full_upsert_count, 1);
    assert_eq!(churn.install_subtree_count, 0);
    assert_eq!(churn.nodes_deleted, file_nodes_before);
    assert_eq!(churn.nodes_inserted, report.node_count_after);
}

/// DECODER-504 Stage-4 Deny still leaves cache untouched (no heal-commit write).
#[test]
fn ctxpack_2402_after_state_stage4_deny_still_cache_untouched() {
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
        rationale: "stage4 deny after-state".into(),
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
