//! CTXPACK-2401 before-state: heal-loop commit still pays full-file CACHE-201
//! rewrite via `upsert_parse`, even for a local AST splice.
//!
//! Acceptance currency is allocation / SQL / call-count counters — not
//! wall-clock. This ticket does **not** rewrite the commit path (that is
//! CTXPACK-2402).

use std::path::PathBuf;
use symbotree_cache::{take_last_cache_write_churn, AstCache};
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    decode_with_rollback, excise_with_stage4_guard, find_named_subtree, DecodeRequest,
    Stage4GuardOptions, SurgeryWorkspace, TxnOutcome,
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

/// Representative single-target Replace: heal commit deletes **every** cached
/// node for the path, not just the surgically touched subtree.
#[test]
fn ctxpack_2401_before_state_heal_commit_full_upsert_on_raw_sql() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let surgical_candidate_nodes = count_nodes(target);
    let file_nodes_before = parsed.node_count;

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn(); // clear seed upsert

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "CTXPACK-2401 before-state Replace".into(),
    };
    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source: source.clone(),
        intents: vec![intent],
        require_smt_admission: false,
    };

    let report = decode_with_rollback(
        &mut cache, &request, None, /* durable */ None, false, /* commit_cache */ true,
    )
    .expect("approved heal commit");
    assert!(report.rollback.is_none());
    assert!(report.reparsed_ok);
    assert!(report.fidelity.outside_identical);
    assert!(report.replaced >= 1);

    let churn = take_last_cache_write_churn();
    // Defect under measurement: commit still routes through full upsert_parse.
    assert_eq!(
        churn.full_upsert_count, 1,
        "heal commit must still upsert_parse in 2401"
    );
    assert_eq!(
        churn.install_subtree_count, 0,
        "no surgical install until 2402"
    );
    assert_eq!(
        churn.nodes_deleted, file_nodes_before,
        "full upsert deletes every cached node for the path"
    );
    assert_eq!(
        churn.nodes_inserted, report.node_count_after,
        "full upsert reinserts the entire post-surgery tree"
    );
    assert!(
        surgical_candidate_nodes < file_nodes_before,
        "fixture must be a local splice (subtree {surgical_candidate_nodes} < file {file_nodes_before})"
    );
    assert!(
        churn.nodes_deleted > surgical_candidate_nodes,
        "before-state waste: deleted {} nodes but surgical candidate was {}",
        churn.nodes_deleted,
        surgical_candidate_nodes
    );

    eprintln!("CTXPACK-2401 before-state (raw_sql Replace → heal commit):");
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
    eprintln!(
        "  waste_ratio_deleted_over_candidate={:.2}",
        churn.nodes_deleted as f64 / surgical_candidate_nodes as f64
    );
}

/// Multi-intent (Replace + Inject) still lands as **one** full-file upsert today.
#[test]
fn ctxpack_2401_before_state_multi_intent_still_one_full_upsert() {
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
    assert_eq!(churn.full_upsert_count, 1);
    assert_eq!(churn.install_subtree_count, 0);
    assert_eq!(churn.nodes_deleted, file_nodes_before);
    assert_eq!(churn.nodes_inserted, report.node_count_after);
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

    // begin() may have re-seeded the baseline; heal *commit* must not have
    // rewritten CACHE-201 (cache_untouched + root identity).
    assert_eq!(
        cache.root_hash(&path).unwrap().as_ref(),
        Some(&baseline_root)
    );
}

/// `install_subtree` already exists (CACHE-204 / MVCC) and is the cheaper
/// counterfactual for a single-target Replace — recorded here as the 2402 target.
#[test]
fn ctxpack_2401_before_state_install_subtree_counterfactual_on_raw_sql() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let surgical_nodes = count_nodes(target);

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let _ = take_last_cache_write_churn();

    // Counterfactual: reinstall the same subtree (identity swap) via the
    // surgical primitive MVCC already uses. Measures delete/insert scope only.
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

    // Contrast: full upsert on the same seeded cache would wipe the whole file.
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

/// Commit still reparses once for cache write; fidelity reparse in
/// `apply_surgery` is separate and load-bearing (DoD) — do not remove in 2402.
#[test]
fn ctxpack_2401_before_state_commit_reparses_for_upsert() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "reparse count".into(),
    };
    // begin() itself upserts the baseline (one parse inside begin).
    let mut ws = SurgeryWorkspace::begin(
        &mut cache,
        &path,
        &source,
        Language::Cpp,
        std::slice::from_ref(&intent.target_hash),
    )
    .unwrap();
    let _ = take_last_cache_write_churn();

    ws.speculate_surgery(std::slice::from_ref(&intent)).unwrap();
    // speculate → apply_surgery reparses for fidelity (not a cache write).
    let surgery = ws.commit(Some(&mut cache), false).unwrap();
    assert!(surgery.reparsed_ok);
    let churn = take_last_cache_write_churn();
    assert_eq!(churn.full_upsert_count, 1);
    // Commit path: parse_source(modified) + upsert_parse. That second parse is
    // what surgical install can avoid paying as a *cache rebuild*; fidelity
    // reparse during speculate remains required.
}

fn count_nodes(node: &symbotree_core::AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}
