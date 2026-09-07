//! ENGINE-401 DoD: ranked stream → structural SurgeryIntent + VRAM loop.

use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryOp};
use symbotree_engine::{
    assert_structural_only, route_structural_intents, run_autonomous_edit_loop, BackendKind,
    EngineOptions, NeuralEngine, RouterConfig, AUTONOMOUS_LOOP_ITERATIONS, VRAM_HARD_CEILING_BYTES,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};

const VULN_CPP: &str = include_str!("../../../samples/intent/vuln.cpp");

fn ranked_vuln_stream() -> symbotree_stream::RankedSymbolStream {
    let parsed = parse_source("samples/intent/vuln.cpp", VULN_CPP, Language::Cpp).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    serialize_ranked_cached(
        &cache,
        "samples/intent/vuln.cpp",
        Some(VULN_CPP),
        StreamOptions::default(),
        RankOptions {
            threshold_percentile: Some(40.0),
            ..RankOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn mock_backend_emits_structural_replace_intents() {
    let stream = ranked_vuln_stream();
    assert!(
        stream
            .symbols
            .iter()
            .all(|s| { !matches!(s.symbol.kind.as_str(), "{" | "}" | ";" | "(" | ")" | ",") }),
        "STREAM-301 punctuation invariant broken before engine handoff"
    );

    let report = route_structural_intents(&stream).unwrap();
    assert!(!report.emitted_syntax);
    assert_eq!(report.backend, BackendKind::Mock);
    assert_eq!(report.actual_backend, BackendKind::Mock);
    assert!(!report.no_supported_match);
    assert!(
        report.observation_partial,
        "vuln stream is thresholded; ranked view is not the whole program"
    );
    assert!(!report.intents.is_empty());
    assert_structural_only(&report.intents).unwrap();

    let has_secure_replace = report.intents.iter().any(|intent| {
        matches!(
            &intent.operation,
            SurgeryOp::Replace { replacement_kind }
                if replacement_kind == "secure_copy" || replacement_kind == "secure_alloc"
        ) || matches!(
            &intent.operation,
            SurgeryOp::Inject { replacement_kind } if replacement_kind == "risk_guard"
        )
    });
    assert!(
        has_secure_replace,
        "expected replace/inject intents for strcpy/malloc/risk_check, got {:?}",
        report.intents
    );

    // Every intent targets a NodeHash present in the ranked stream.
    let hashes: std::collections::HashSet<_> = stream
        .symbols
        .iter()
        .filter_map(|s| s.symbol.hash.as_ref().map(|h| h.as_str()))
        .collect();
    for intent in &report.intents {
        assert!(
            hashes.contains(intent.target_hash.as_str()),
            "intent target {} missing from stream hashes",
            intent.target_hash.as_str()
        );
        assert!(
            !intent.rationale.contains('{') && !intent.rationale.contains("int main"),
            "rationale must not embed raw syntax bodies"
        );
    }

    assert!(report.vram.peak_bytes <= VRAM_HARD_CEILING_BYTES);
    assert!(report.attention.token_slots > 0);
}

#[test]
fn local_router_still_yields_structural_intents_offline() {
    let stream = ranked_vuln_stream();
    let mut engine = NeuralEngine::new(EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Local),
            ..RouterConfig::default()
        },
        ..EngineOptions::default()
    });
    let report = engine.route_intents(&stream, &[]).unwrap();
    assert_eq!(report.backend, BackendKind::Local);
    assert_eq!(report.actual_backend, BackendKind::Mock);
    assert!(!report.no_supported_match);
    assert!(!report.intents.is_empty());
    assert_structural_only(&report.intents).unwrap();
    assert!(!report.emitted_syntax);
}

#[test]
fn autonomous_edit_loop_1000_iters_stays_under_24gib() {
    let stream = ranked_vuln_stream();
    let report = run_autonomous_edit_loop(&stream, AUTONOMOUS_LOOP_ITERATIONS).unwrap();
    assert_eq!(report.iterations, AUTONOMOUS_LOOP_ITERATIONS);
    assert!(report.intents_emitted >= AUTONOMOUS_LOOP_ITERATIONS);
    assert!(!report.oom, "KV/VRAM accounting reported OOM");
    assert!(report.within_hard_ceiling);
    assert!(report.peak_vram_bytes <= VRAM_HARD_CEILING_BYTES);
    assert!(
        report.kv_evictions > 0,
        "expected paged KV evictions during the continuous loop"
    );
    let last = report.last.expect("last report");
    assert!(!last.emitted_syntax);
    assert_structural_only(&last.intents).unwrap();
}

#[test]
fn benign_hashed_stream_does_not_invent_secure_node() {
    use symbotree_core::NodeHash;
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    let stream = symbotree_stream::RankedSymbolStream {
        path: "samples/intent/benign.cpp".into(),
        language: Language::Cpp,
        symbols: vec![RankedSymbol {
            symbol: StreamSymbol {
                op: IntentOp::Call,
                kind: "call_expression".into(),
                node_id: 3,
                depth: 2,
                named: true,
                name: Some("printf".into()),
                hash: Some(NodeHash::from_bytes(b"printf")),
            },
            score: 0.9,
            is_anchor: false,
            anchor_kind: None,
        }],
        source_node_count: 4,
        threshold_percentile: Some(40.0),
        cutoff_score: Some(0.1),
        pre_threshold_count: 1,
        anchor_count: 0,
        threshold_floor_applied: false,
        pre_had_control_flow: false,
        pre_had_func: false,
    };

    let report = route_structural_intents(&stream).expect("benign search is success, not a crash");
    assert!(report.intents.is_empty());
    assert!(report.no_supported_match);
    assert_eq!(report.backend, BackendKind::Mock);
    assert_eq!(report.actual_backend, BackendKind::Mock);
    assert!(!report.observation_partial);
}
