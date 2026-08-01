//! ENGINE-404 DoD: constrained decoding + logit masking under high temperature.
//!
//! Sets inference temperature to `T = 1.5` to intentionally induce
//! hallucinations, then asserts logit masking keeps every emitted command
//! inside the SurgeryIntent / SurgeryOp / NodeHash schema — no malformed JSON,
//! Markdown fences, or raw syntax.

use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryOp};
use symbotree_engine::{
    assert_structural_only, schema_compliant, BackendKind, ConstrainedDecoder, EngineOptions,
    NeuralEngine, RouterConfig, HALLUCINATION_STRESS_TEMPERATURE, HALLUCINATION_TOKENS,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};

const VULN_CPP: &str = include_str!("../../../samples/intent/vuln.cpp");
const HALLUCINATE_CPP: &str = include_str!("../../../samples/intent/hallucinate.cpp");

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
fn stress_temperature_is_one_point_five() {
    assert!((HALLUCINATION_STRESS_TEMPERATURE - 1.5).abs() < f64::EPSILON);
}

#[test]
fn constrained_decoding_at_t15_is_100_percent_schema_compliant() {
    let stream = ranked_stream("samples/intent/vuln.cpp", VULN_CPP);
    let mut engine = NeuralEngine::new(EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Mock),
            ..RouterConfig::default()
        },
        constrained_decoding: true,
        temperature: HALLUCINATION_STRESS_TEMPERATURE,
        ..EngineOptions::default()
    });
    let report = engine.route_intents(&stream, &[]).unwrap();
    assert!(!report.emitted_syntax);
    assert!(report.constrained.is_some());
    let cd = report.constrained.as_ref().unwrap();
    assert_eq!(cd.temperature, 1.5);
    assert!(cd.schema_compliant);
    assert!(cd.hallucination_logits_present);
    assert!(cd.hallucination_tokens_zeroed > 0);
    assert!(cd.mask.tokens_masked_to_zero > 0);
    assert_structural_only(&report.intents).unwrap();
    assert!(schema_compliant(&report.intents));
    for h in HALLUCINATION_TOKENS {
        assert!(
            !cd.generated_json.contains(h),
            "hallucination artifact `{h}` leaked into constrained output"
        );
    }
    assert!(!cd.generated_json.contains("```"));
    // Round-trip JSON must parse as SurgeryIntent only.
    let parsed: Vec<symbotree_core::SurgeryIntent> =
        serde_json::from_str(&cd.generated_json).unwrap();
    assert_eq!(parsed.len(), report.intents.len());
    assert!(!parsed.is_empty());
    for intent in &parsed {
        assert!(matches!(
            intent.operation,
            SurgeryOp::Excise | SurgeryOp::Inject { .. } | SurgeryOp::Replace { .. }
        ));
        assert_eq!(intent.target_hash.as_str().len(), 64);
    }
}

#[test]
fn high_temperature_multi_seed_stress_stays_perfectly_compliant() {
    let stream = ranked_stream("samples/intent/hallucinate.cpp", HALLUCINATE_CPP);
    let mut failures = 0usize;
    let mut runs = 0usize;
    for seed in 0u64..64 {
        let mut engine = NeuralEngine::new(EngineOptions {
            router: RouterConfig {
                force: Some(BackendKind::Mock),
                ..RouterConfig::default()
            },
            constrained_decoding: true,
            temperature: 1.5,
            constrained_seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            ..EngineOptions::default()
        });
        let report = engine.route_intents(&stream, &[]).unwrap();
        runs += 1;
        let cd = report.constrained.expect("constrained report");
        let ok = cd.schema_compliant
            && !cd.emitted_syntax
            && schema_compliant(&report.intents)
            && assert_structural_only(&report.intents).is_ok()
            && serde_json::from_str::<Vec<symbotree_core::SurgeryIntent>>(&cd.generated_json)
                .is_ok()
            && !cd.generated_json.contains("```")
            && !cd.generated_json.contains("strcpy(dst")
            && !cd.generated_json.contains("int main");
        if !ok {
            failures += 1;
        }
        assert!(
            cd.hallucination_logits_present,
            "seed {seed}: expected raw logits to prefer hallucinations before masking"
        );
    }
    assert_eq!(runs, 64);
    assert_eq!(
        failures, 0,
        "logit masking must keep 100% schema compliance at T=1.5 across seeds"
    );
}

#[test]
fn decoder_rejects_raw_syntax_candidates() {
    let decoder = ConstrainedDecoder::default().with_temperature(1.5);
    let bad = symbotree_core::SurgeryIntent {
        target_hash: symbotree_core::NodeHash::from_bytes(b"x"),
        operation: SurgeryOp::Replace {
            replacement_kind: "strcpy(dst, src);".into(),
        },
        rationale: "```cpp\nint main(){}\n```".into(),
    };
    assert!(decoder.decode(&[bad]).is_err());
}
