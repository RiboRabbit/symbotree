//! ENGINE-403 DoD: BMC subtree localization + 50ms time budget + Cascading
//! Constraint Fallback.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryOp};
use symbotree_engine::{
    gatekeep_offline, gatekeep_offline_with, inject_risk_bypass_intents, localize_bmc_scope,
    localize_stream, BackendKind, EngineOptions, GateVerdict, GatekeepOptions, NeuralEngine,
    RouterConfig, SatResult, StructuralWorld, SMT_TIME_BUDGET,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};

const NP_HARD_CPP: &str = include_str!("../../../samples/intent/np_hard.cpp");
const TRADE_CPP: &str = include_str!("../../../samples/intent/trade.cpp");

fn ranked_stream(path: &str, source: &str) -> symbotree_stream::RankedSymbolStream {
    let parsed = parse_source(path, source, Language::Cpp).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    serialize_ranked_cached(
        &cache,
        path,
        Some(source),
        StreamOptions::default(),
        RankOptions {
            threshold_percentile: Some(40.0),
            ..RankOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn bmc_does_not_evaluate_global_application_state() {
    let stream = ranked_stream("samples/intent/np_hard.cpp", NP_HARD_CPP);
    let world = StructuralWorld::from_stream(&stream);
    assert!(world.risk_check_present);
    assert!(world.order_execution_present);

    // Local modification: replace order_execute with a secured gate.
    let intents: Vec<_> = world
        .order_execution_hashes
        .iter()
        .map(|h| symbotree_core::SurgeryIntent {
            target_hash: h.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_order_gate".into(),
            },
            rationale: "local subtree harden".into(),
        })
        .collect();
    assert!(!intents.is_empty());

    let scope = localize_bmc_scope(&stream, &intents);
    assert!(
        !scope.evaluated_global,
        "BMC must never mark global evaluation"
    );
    assert!(
        scope.excluded_global_symbols >= 1,
        "np_hard fixture must exclude unrelated helpers from the BMC scope; excluded={}",
        scope.excluded_global_symbols
    );

    let local = localize_stream(&stream, &scope);
    let helper_leaked = local.symbols.iter().any(|s| {
        s.symbol
            .name
            .as_deref()
            .is_some_and(|n| n.starts_with("helper_global"))
    });
    assert!(
        !helper_leaked,
        "localized stream must drop helper_global_* application state"
    );

    let report = gatekeep_offline(&stream, &intents);
    assert_eq!(report.verdict, GateVerdict::Approved);
    assert!(report.decoder_admitted);
    let bmc = report.bmc.expect("bmc telemetry");
    assert!(!bmc.scope.evaluated_global);
    assert!(bmc.scope.excluded_global_symbols >= 1);
    assert!(!bmc.budget.timed_out);
    assert_eq!(bmc.budget.budget_ms, 50);
}

#[test]
fn risk_bypass_still_rejected_under_bmc_localization() {
    let stream = ranked_stream("samples/intent/trade.cpp", TRADE_CPP);
    let bypass = inject_risk_bypass_intents(&stream);
    let report = gatekeep_offline(&stream, &bypass);
    assert_eq!(report.verdict, GateVerdict::Rejected);
    assert!(!report.decoder_admitted);
    assert!(matches!(report.sat, SatResult::Unsat));
    let bmc = report.bmc.expect("bmc");
    assert!(!bmc.scope.evaluated_global);
}

#[test]
fn np_hard_proof_aborts_at_50ms_with_cascading_fallback() {
    let stream = ranked_stream("samples/intent/np_hard.cpp", NP_HARD_CPP);
    let world = StructuralWorld::from_stream(&stream);
    let intents: Vec<_> = world
        .order_execution_hashes
        .iter()
        .map(|h| symbotree_core::SurgeryIntent {
            target_hash: h.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_order_gate".into(),
            },
            rationale: "sound if solvable".into(),
        })
        .collect();

    let report = gatekeep_offline_with(
        &stream,
        &intents,
        &GatekeepOptions {
            budget: SMT_TIME_BUDGET,
            inject_np_hard: true,
            bmc: true,
        },
    );

    assert_eq!(report.verdict, GateVerdict::TimedOut);
    assert!(
        !report.decoder_admitted,
        "Cascading Constraint Fallback must block decoder admission"
    );
    assert!(matches!(report.sat, SatResult::Timeout));
    assert!(report.violations.iter().any(|v| v == "smt_timeout"));
    assert!(report
        .violations
        .iter()
        .any(|v| v == "cascading_constraint_fallback"));

    let bmc = report.bmc.expect("bmc");
    assert!(bmc.np_hard_injected);
    assert!(bmc.budget.timed_out);
    assert_eq!(bmc.budget.budget_ms, 50);
    assert!(
        bmc.budget.elapsed_ms >= 50,
        "must reach the 50ms boundary, got {}ms",
        bmc.budget.elapsed_ms
    );
    assert!(
        bmc.budget.elapsed_ms < 250,
        "must abort near the 50ms boundary, got {}ms",
        bmc.budget.elapsed_ms
    );
    let fallback = bmc.fallback.expect("cascading fallback");
    assert!(!fallback.decoder_admitted);
}

#[test]
fn timeout_on_cpu_worker_does_not_block_async_progress() {
    let progressed = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&progressed);
    let pumper = thread::spawn(move || {
        for _ in 0..40 {
            flag.store(true, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(2));
        }
    });

    let stream = ranked_stream("samples/intent/np_hard.cpp", NP_HARD_CPP);
    let mut engine = NeuralEngine::new(EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Mock),
            ..RouterConfig::default()
        },
        smt_gate: true,
        inject_np_hard: true,
        smt_budget: Duration::from_millis(50),
        bmc: true,
        ..EngineOptions::default()
    });
    let report = engine.route_intents(&stream, &[]).unwrap();
    pumper.join().unwrap();

    assert!(
        progressed.load(Ordering::SeqCst),
        "main/async progress must continue while SMT worker burns the budget"
    );
    let gate = report.gatekeeping.expect("gate");
    assert_eq!(gate.verdict, GateVerdict::TimedOut);
    assert!(!gate.decoder_admitted);
    assert!(gate.cpu_threaded);
    let decoder = report.decoder_intents.expect("decoder set");
    assert!(decoder.is_empty());
}
