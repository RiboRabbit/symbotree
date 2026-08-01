//! ENGINE-402 DoD: Z3 SMT structural gatekeeping accept + reject paths.

use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryOp};
use symbotree_engine::{
    gatekeep_offline, inject_risk_bypass_intents, route_and_gatekeep, BackendKind, EngineOptions,
    GateVerdict, NeuralEngine, RouterConfig, SatResult, StructuralWorld, VRAM_HARD_CEILING_BYTES,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};

const TRADE_CPP: &str = include_str!("../../../samples/intent/trade.cpp");
const VULN_CPP: &str = include_str!("../../../samples/intent/vuln.cpp");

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
fn sound_engine_intents_are_smt_approved() {
    let stream = ranked_stream("samples/intent/vuln.cpp", VULN_CPP);
    // vuln.cpp has risk_check but no order_execute — secure replaces are SAT.
    let gated = route_and_gatekeep(&stream).unwrap();
    assert!(!gated.routing.emitted_syntax);
    assert_eq!(gated.routing.backend, BackendKind::Mock);
    assert!(!gated.routing.intents.is_empty());
    assert_eq!(gated.gatekeeping.verdict, GateVerdict::Approved);
    assert!(gated.decoder_admitted);
    assert!(gated.gatekeeping.decoder_admitted);
    assert!(matches!(gated.gatekeeping.sat, SatResult::Sat { .. }));
    assert!(gated.gatekeeping.cpu_threaded);
    assert!(gated.routing.vram.peak_bytes <= VRAM_HARD_CEILING_BYTES);
}

#[test]
fn trade_fixture_exposes_risk_and_order_boundaries() {
    let stream = ranked_stream("samples/intent/trade.cpp", TRADE_CPP);
    let world = StructuralWorld::from_stream(&stream);
    assert!(
        world.risk_check_present,
        "trade fixture must expose risk_check Semantic Anchor"
    );
    assert!(
        world.order_execution_present,
        "trade fixture must expose order_execute boundary"
    );
}

#[test]
fn malformed_risk_bypass_is_rejected_and_blocked_from_decoder() {
    let stream = ranked_stream("samples/intent/trade.cpp", TRADE_CPP);
    let bypass = inject_risk_bypass_intents(&stream);
    assert!(!bypass.is_empty(), "expected risk_check hashes to excise");
    assert!(bypass
        .iter()
        .all(|b| matches!(b.operation, SurgeryOp::Excise)));
    assert!(bypass[0].rationale.contains("MALFORMED"));

    // Malformed Excise of every risk_check node while order_execute remains.
    let report = gatekeep_offline(&stream, &bypass);
    assert_eq!(report.verdict, GateVerdict::Rejected);
    assert!(
        !report.decoder_admitted,
        "decoder must not see rejected intents"
    );
    assert!(matches!(report.sat, SatResult::Unsat));
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.contains("risk_check") || v.contains("bypass")),
        "expected risk_check bypass violation, got {:?}",
        report.violations
    );
    assert!(report.approved_intents.is_empty());
    assert!(!report.rejected_intents.is_empty());
    assert!(!report.world_after.risk_check_present);
    assert!(report.world_after.order_execution_present);
}

#[test]
fn inject_risk_bypass_engine_option_flags_violation() {
    let stream = ranked_stream("samples/intent/trade.cpp", TRADE_CPP);
    let mut engine = NeuralEngine::new(EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Mock),
            ..RouterConfig::default()
        },
        smt_gate: true,
        inject_risk_bypass: true,
        ..EngineOptions::default()
    });
    let report = engine.route_intents(&stream, &[]).unwrap();
    let gate = report.gatekeeping.expect("smt gate report");
    assert_eq!(gate.verdict, GateVerdict::Rejected);
    assert!(!gate.decoder_admitted);
    let decoder = report.decoder_intents.expect("decoder intent set");
    assert!(
        decoder.is_empty(),
        "rejected batch must admit zero intents to DECODER-*"
    );
}

#[test]
fn axiom_holds_when_order_removed_but_risk_remains() {
    let stream = ranked_stream("samples/intent/trade.cpp", TRADE_CPP);
    let world = StructuralWorld::from_stream(&stream);
    // Both the function definition and its call site carry order_execute hashes.
    let intents: Vec<_> = world
        .order_execution_hashes
        .iter()
        .map(|order_hash| symbotree_core::SurgeryIntent {
            target_hash: order_hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_order_gate".into(),
            },
            rationale: "replace order_execute with secured gate node".into(),
        })
        .collect();
    assert!(!intents.is_empty());
    let report = gatekeep_offline(&stream, &intents);
    assert_eq!(report.verdict, GateVerdict::Approved);
    assert!(report.decoder_admitted);
    assert!(report.world_after.risk_check_present);
    assert!(!report.world_after.order_execution_present);
}
