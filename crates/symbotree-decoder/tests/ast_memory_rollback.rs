//! DECODER-504 DoD: O(1) AST Memory Rollback Protocol.
//!
//! Intentionally trigger a Z3 / OfflineSmt timeout (Stage 4 Deny / Cascading
//! Constraint Fallback) during a complex subtree excision. Assert that the
//! durable file bytes and local SQLite \(H_{cached}\) exactly match the
//! pre-surgery baseline, and that the pointer reset completes in under 5 ms
//! without a full-file re-parse.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    decode_with_rollback, excise_with_stage4_guard, find_named_subtree, is_stage4_deny,
    stage4_deny_reason, DecodeRequest, Stage4DenyReason, Stage4GuardOptions, SurgeryWorkspace,
    TxnOutcome, TxnState,
};
use symbotree_engine::smt::BudgetStats;
use symbotree_engine::{
    gatekeep_offline_with, BmcReport, BmcScope, CascadingFallback, GateVerdict, GatekeepOptions,
    GatekeepingReport, SatResult, SMT_TIME_BUDGET,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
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

fn cascade_excise_intent(path: &str, source: &str) -> SurgeryIntent {
    let parsed = parse_source(path, source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, source, "CascadeTarget")
        .expect("CascadeTarget function_definition");
    assert_eq!(target.kind, "function_definition");
    SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Excise,
        rationale: "complex subtree excision interrupted by Stage 4 Deny".into(),
    }
}

#[test]
fn z3_timeout_during_complex_excision_rolls_back_under_5ms() {
    let (_fixture_path, source) = cascade_fixture();
    let dir = tempdir().unwrap();
    let durable = dir.path().join("rollback_cascade.c");
    let cache_path = dir.path().join("cache.db");
    std::fs::write(&durable, &source).unwrap();
    let baseline_bytes = std::fs::read(&durable).unwrap();

    let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
    let logical_path = durable.to_string_lossy().into_owned();
    let intent = cascade_excise_intent(&logical_path, &source);
    let gate = stage4_timeout_report();
    assert!(is_stage4_deny(&gate));
    assert_eq!(
        stage4_deny_reason(&gate),
        Some(Stage4DenyReason::CascadingFallback)
    );

    // Begin transaction: pin H_cached baseline into SQLite + Arc pointers.
    let mut workspace = SurgeryWorkspace::begin(
        &mut cache,
        &logical_path,
        &source,
        Language::Cpp,
        std::slice::from_ref(&intent.target_hash),
    )
    .unwrap();
    workspace.bind_durable_path(&durable).unwrap();

    let baseline_root = workspace.baseline().root_hash.clone();
    let baseline_content = workspace.baseline().content_root_hash.clone();
    assert!(workspace.live_root_is_baseline_ptr());
    assert!(workspace.live_source_is_baseline_ptr());
    assert!(workspace.live_target(&intent.target_hash).is_some());

    // Mid-surgery: speculative complex excision dirties the working buffer.
    let excised = workspace
        .speculate_surgery(std::slice::from_ref(&intent))
        .unwrap()
        .excised;
    assert_eq!(workspace.state(), TxnState::Speculative);
    assert!(excised >= 1);
    assert_ne!(workspace.live_source(), source.as_str());
    // Definition body is gone; the call site in main may still name CascadeTarget.
    assert!(
        !workspace
            .live_source()
            .contains("SELECT * FROM cascade WHERE id="),
        "excised CascadeTarget body must leave the working buffer"
    );
    // Durable + SQLite must still be untouched while speculative.
    assert_eq!(std::fs::read(&durable).unwrap(), baseline_bytes);
    assert_eq!(
        cache.root_hash(&logical_path).unwrap().as_ref(),
        Some(&baseline_root)
    );

    // Stage 4 Deny arrives (Z3 timeout cascade) → O(1) pointer reset.
    let started = Instant::now();
    let rollback = workspace.abort_on_stage4_deny(&gate).unwrap();
    let wall = started.elapsed();

    assert!(
        rollback.pointer_reset && !rollback.reparsed,
        "rollback must be an O(1) pointer reset without re-parse"
    );
    assert!(
        rollback.within_5ms,
        "rollback elapsed {} ms exceeds 5 ms budget",
        rollback.elapsed_ms
    );
    assert!(
        wall < Duration::from_millis(5),
        "wall-clock rollback {} ms exceeds 5 ms",
        wall.as_secs_f64() * 1000.0
    );
    assert_eq!(rollback.restored_root_hash, baseline_root);
    assert_eq!(rollback.restored_content_root_hash, baseline_content);
    assert!(rollback.durable_untouched);
    assert!(rollback.cache_untouched);
    assert!(rollback.targets_restored >= 1);

    // Live pointers restored to baseline Arcs.
    assert!(workspace.live_source_is_baseline_ptr());
    assert!(workspace.live_root_is_baseline_ptr());
    assert_eq!(workspace.live_source(), source.as_str());
    assert!(workspace.live_source().contains("CascadeTarget"));
    assert!(workspace.live_source().contains("sibling_keep"));

    // File state + SQLite hash exactly match pre-surgery baseline.
    assert_eq!(
        std::fs::read(&durable).unwrap(),
        baseline_bytes,
        "durable file must match pre-surgery baseline after Stage 4 Deny"
    );
    assert!(workspace.cache_matches_baseline(&cache).unwrap());
    assert_eq!(
        cache.root_hash(&logical_path).unwrap().as_ref(),
        Some(&baseline_root)
    );
    assert_eq!(
        cache.content_root_hash(&logical_path).unwrap().as_ref(),
        Some(&baseline_content)
    );
}

#[test]
fn stage4_guard_never_writes_disk_or_sqlite_on_timeout() {
    let (_fixture_path, source) = cascade_fixture();
    let dir = tempdir().unwrap();
    let durable = dir.path().join("rollback_cascade.c");
    let cache_path = dir.path().join("cache.db");
    std::fs::write(&durable, &source).unwrap();
    let baseline_bytes = std::fs::read(&durable).unwrap();

    let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
    let logical_path = durable.to_string_lossy().into_owned();
    let intent = cascade_excise_intent(&logical_path, &source);

    // Capture baseline hashes via a throwaway begin.
    let baseline_root = {
        let ws = SurgeryWorkspace::begin(
            &mut cache,
            &logical_path,
            &source,
            Language::Cpp,
            std::slice::from_ref(&intent.target_hash),
        )
        .unwrap();
        ws.baseline().root_hash.clone()
    };

    let gate = stage4_timeout_report();
    let outcome = excise_with_stage4_guard(
        &mut cache,
        &logical_path,
        &source,
        Language::Cpp,
        &[intent],
        Stage4GuardOptions {
            gatekeeping: Some(&gate),
            durable_path: Some(durable.as_path()),
            // Would persist on commit — Stage 4 Deny must NOT commit.
            commit_durable: true,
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
            assert!(rollback.within_5ms);
            assert!(rollback.pointer_reset);
            assert!(!rollback.reparsed);
            assert!(rollback.durable_untouched);
            assert!(rollback.cache_untouched);
        }
        TxnOutcome::Committed { .. } => panic!("Stage 4 Deny must not commit"),
    }

    assert_eq!(std::fs::read(&durable).unwrap(), baseline_bytes);
    assert_eq!(
        cache.root_hash(&logical_path).unwrap().as_ref(),
        Some(&baseline_root)
    );
    // No .decoded sibling / partial write artifacts.
    assert!(
        !dir.path().join("rollback_cascade.decoded.c").exists(),
        "terminal failure must never emit decoded output"
    );
}

#[test]
fn decode_with_rollback_returns_baseline_source_on_stage4_deny() {
    let (_fixture_path, source) = cascade_fixture();
    let dir = tempdir().unwrap();
    let durable = dir.path().join("rollback_cascade.c");
    std::fs::write(&durable, &source).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let logical_path = durable.to_string_lossy().into_owned();
    let intent = cascade_excise_intent(&logical_path, &source);

    let request = DecodeRequest {
        path: logical_path,
        language: Language::Cpp,
        source: source.clone(),
        intents: vec![intent],
        require_smt_admission: false,
    };
    let report = decode_with_rollback(
        &mut cache,
        &request,
        Some(&stage4_timeout_report()),
        Some(durable.as_path()),
        false,
        false,
    )
    .unwrap();

    let rollback = report.rollback.expect("rollback report attached");
    assert!(rollback.within_5ms);
    assert!(rollback.pointer_reset);
    assert_eq!(report.modified_source, source);
    assert_eq!(report.applied, 0);
    assert_eq!(std::fs::read_to_string(&durable).unwrap(), source);
}

#[test]
fn real_np_hard_timeout_triggers_o1_rollback() {
    // Produce a genuine ENGINE-403 TimedOut report via inject_np_hard, then
    // interrupt a complex excision with that Stage 4 Deny.
    let (fixture_path, source) = cascade_fixture();
    let parsed = parse_source(&fixture_path, &source, Language::Cpp).unwrap();
    let mut stream_cache = AstCache::open_in_memory().unwrap();
    stream_cache.upsert_parse(&parsed).unwrap();
    let ranked = serialize_ranked_cached(
        &stream_cache,
        &fixture_path,
        Some(source.as_str()),
        StreamOptions::default(),
        RankOptions {
            threshold_percentile: Some(40.0),
            ..RankOptions::default()
        },
    )
    .expect("ranked stream");

    let intent = cascade_excise_intent(&fixture_path, &source);
    let options = GatekeepOptions {
        budget: SMT_TIME_BUDGET,
        inject_np_hard: true,
        bmc: true,
    };
    let gate = gatekeep_offline_with(&ranked, std::slice::from_ref(&intent), &options);
    assert_eq!(gate.verdict, GateVerdict::TimedOut);
    assert!(!gate.decoder_admitted);
    assert!(is_stage4_deny(&gate));

    let dir = tempdir().unwrap();
    let durable = dir.path().join("rollback_cascade.c");
    let cache_path = dir.path().join("cache.db");
    std::fs::write(&durable, &source).unwrap();
    let baseline_bytes = std::fs::read(&durable).unwrap();
    let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
    let logical_path = durable.to_string_lossy().into_owned();

    let mut workspace = SurgeryWorkspace::begin(
        &mut cache,
        &logical_path,
        &source,
        Language::Cpp,
        std::slice::from_ref(&intent.target_hash),
    )
    .unwrap();
    workspace.bind_durable_path(&durable).unwrap();
    workspace.speculate_surgery(&[intent]).unwrap();
    assert_ne!(workspace.live_source(), source.as_str());

    // Time only the O(1) pointer reset (DoD: under 5 ms).
    let started = Instant::now();
    let rollback = workspace.abort_on_stage4_deny(&gate).unwrap();
    let wall = started.elapsed();

    assert!(rollback.pointer_reset);
    assert!(!rollback.reparsed);
    assert!(
        rollback.within_5ms && wall < Duration::from_millis(5),
        "rollback {} ms / wall {} ms exceed 5 ms",
        rollback.elapsed_ms,
        wall.as_secs_f64() * 1000.0
    );
    assert_eq!(std::fs::read(&durable).unwrap(), baseline_bytes);
    assert!(workspace.cache_matches_baseline(&cache).unwrap());
    assert_eq!(workspace.live_source(), source.as_str());
}
