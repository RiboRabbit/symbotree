//! CTXPACK-2401 before-state (historical): measured that heal-loop commit
//! paid full-file CACHE-201 rewrite via `upsert_parse` before CTXPACK-2402.
//!
//! After-state counters live in `ctxpack_2402_after_state.rs`. This file keeps
//! the Stage-4 Deny pin and the `install_subtree` counterfactual that 2401
//! recorded as acceptance currency. Commit-path defect assertions were retired
//! when 2402 rewrote `SurgeryWorkspace::commit`.

use std::path::PathBuf;
use symbotree_cache::{take_last_cache_write_churn, AstCache};
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    excise_with_stage4_guard, find_named_subtree, Stage4GuardOptions, TxnOutcome,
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

/// DECODER-504 Stage-4 Deny: O(1) rollback must leave cache_untouched (no
/// heal-commit upsert). `begin()` may seed the baseline; commit must not run.
#[test]
fn ctxpack_2401_before_state_stage4_deny_leaves_cache_untouched() {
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
        rationale: "stage4 deny before-state".into(),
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

/// `install_subtree` already exists (CACHE-204 / MVCC) and was the cheaper
/// counterfactual recorded in CTXPACK-2401 (acceptance currency for 2402).
#[test]
fn ctxpack_2401_before_state_install_subtree_counterfactual_on_raw_sql() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let surgical_nodes = count_nodes(target);

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    cache
        .install_subtree(&path, target.id, target, &[])
        .expect("install_subtree identity");
    let surgical = take_last_cache_write_churn();
    assert_eq!(surgical.install_subtree_count, 1);
    assert_eq!(surgical.full_upsert_count, 0);
    assert_eq!(surgical.nodes_deleted, surgical_nodes);
    assert_eq!(surgical.nodes_inserted, surgical_nodes);
    assert!(surgical.ancestor_recompute_calls <= 1);
    assert_eq!(surgical.count_star_calls, 1);
    assert_eq!(surgical.string_built_in_deletes, 3);

    cache.upsert_parse(&parsed).unwrap();
    let full = take_last_cache_write_churn();
    assert_eq!(full.full_upsert_count, 1);
    assert_eq!(full.nodes_deleted, parsed.node_count);
    assert!(full.nodes_deleted > surgical.nodes_deleted);

    eprintln!("CTXPACK-2401 counterfactual (raw_sql RawSQLExecution):");
    eprintln!(
        "  install_subtree deleted={} inserted={} in_deletes={} count_star={} ancestors={}",
        surgical.nodes_deleted,
        surgical.nodes_inserted,
        surgical.string_built_in_deletes,
        surgical.count_star_calls,
        surgical.ancestor_recompute_calls
    );
    eprintln!(
        "  upsert_parse deleted={} inserted={} (file)",
        full.nodes_deleted, full.nodes_inserted
    );
}

fn count_nodes(node: &symbotree_core::AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}
