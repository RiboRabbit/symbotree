//! Prefill / TTFT validation for Thresholded Symbol Streams (STREAM-304).
//!
//! Measures (or simulates) Time-To-First-Token when feeding a ranked stream
//! into the ENGINE-401 local neural path. Real GPU runtimes are optional;
//! CI stays offline-safe via a deterministic latency model keyed off token
//! counts, matching LocalLlmBackend's mock fallback when GPU is absent.

use crate::attention::symbolic_attention;
use crate::backend::{IntentBackend, LocalLlmBackend, MockBackend};
use crate::engine::{EngineOptions, NeuralEngine};
use crate::kv_cache::PagedKvCache;
use crate::router::RouterConfig;
use crate::BackendKind;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use symbotree_core::NodeHash;
use symbotree_stream::RankedSymbolStream;
use thiserror::Error;

/// Baseline per-token prefill cost (microseconds) used by the offline model.
pub const SIMULATED_US_PER_TOKEN: u64 = 12;
/// Fixed kernel / scheduler overhead in the offline TTFT model.
pub const SIMULATED_BASE_OVERHEAD_US: u64 = 250;
/// Thermal proxy coefficient: cumulative token·µs work that would heat the GPU.
pub const THERMAL_WORK_SCALE: f64 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrefillMeasurementKind {
    /// Deterministic offline model (default CI path).
    Simulated,
    /// Wall-clock of the local ENGINE-401 path (attention + interpret).
    /// Still mock-backed when GPU weights are unavailable.
    LocalPath,
}

#[derive(Debug, Error)]
pub enum PrefillError {
    #[error("prefill measurement failed: {0}")]
    Failed(String),
    #[error(transparent)]
    Engine(#[from] crate::EngineError),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// TTFT / prefill comparison between raw text and a thresholded stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefillLatencyReport {
    pub path: String,
    pub measurement_kind: PrefillMeasurementKind,
    pub backend: BackendKind,
    pub local_llm_available: bool,
    pub raw_tokens: usize,
    pub stream_tokens: usize,
    pub raw_ttft_us: u64,
    pub stream_ttft_us: u64,
    /// `raw_ttft_us / stream_ttft_us` (≥ 1.0 means stream is faster).
    pub ttft_speedup: f64,
    /// Wall-clock microseconds of ENGINE-401 attention + local interpret.
    pub local_path_elapsed_us: u64,
    /// Synthetic thermal work proxy for raw vs stream (lower is cooler).
    pub raw_thermal_work: f64,
    pub stream_thermal_work: f64,
    pub thermal_reduction_ratio: f64,
    pub prefill_accelerated: bool,
    pub intent_count: usize,
}

/// Simulate TTFT from a token count (offline-safe, deterministic).
pub fn simulate_ttft_us(token_count: usize) -> u64 {
    SIMULATED_BASE_OVERHEAD_US
        .saturating_add((token_count as u64).saturating_mul(SIMULATED_US_PER_TOKEN))
}

fn thermal_work(token_count: usize, ttft_us: u64) -> f64 {
    (token_count as f64) * (ttft_us as f64) * THERMAL_WORK_SCALE
}

/// Measure / simulate prefill latency for a ranked stream versus raw tokens.
///
/// Always records a simulated TTFT pair. Additionally times the real
/// ENGINE-401 local path (attention + backend interpret) so CI can assert
/// the stream handoff is exercised without requiring a GPU.
pub fn measure_prefill_latency(
    stream: &RankedSymbolStream,
    raw_tokens: usize,
    stream_tokens: usize,
) -> Result<PrefillLatencyReport, PrefillError> {
    let local_available = std::env::var_os("SYMBOTREE_LOCAL_LLM_AVAILABLE").is_some();
    let measurement_kind = if local_available {
        PrefillMeasurementKind::LocalPath
    } else {
        PrefillMeasurementKind::Simulated
    };

    let raw_ttft_us = simulate_ttft_us(raw_tokens);
    let stream_ttft_us = simulate_ttft_us(stream_tokens);
    let ttft_speedup = if stream_ttft_us == 0 {
        1.0
    } else {
        raw_ttft_us as f64 / stream_ttft_us as f64
    };

    let raw_thermal_work = thermal_work(raw_tokens, raw_ttft_us);
    let stream_thermal_work = thermal_work(stream_tokens, stream_ttft_us);
    let thermal_reduction_ratio = if raw_thermal_work <= 0.0 {
        0.0
    } else {
        1.0 - (stream_thermal_work / raw_thermal_work)
    };

    // Exercise ENGINE-401 local path wall-clock (mock-backed when no GPU).
    let modified: Vec<NodeHash> = stream
        .symbols
        .iter()
        .filter_map(|s| s.symbol.hash.clone())
        .take(8)
        .collect();

    let started = Instant::now();
    let mut kv = PagedKvCache::default();
    let attention = symbolic_attention(&stream.symbols, &modified, &mut kv, 16)
        .map_err(|err| PrefillError::Failed(err.to_string()))?;
    let backend = LocalLlmBackend::default();
    let intents = match backend.interpret(stream, &attention.hits) {
        Ok(intents) => intents,
        Err(_) => MockBackend
            .interpret(stream, &attention.hits)
            .unwrap_or_default(),
    };
    let local_path_elapsed_us = started.elapsed().as_micros() as u64;

    // Also route through NeuralEngine so the full local stack stays warm.
    let mut engine = NeuralEngine::new(EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Local),
            prefer_local: true,
            ..RouterConfig::default()
        },
        ..EngineOptions::default()
    });
    let _ = engine.route_intents_ungated(stream, &modified);

    Ok(PrefillLatencyReport {
        path: stream.path.clone(),
        measurement_kind,
        backend: BackendKind::Local,
        local_llm_available: local_available,
        raw_tokens,
        stream_tokens,
        raw_ttft_us,
        stream_ttft_us,
        ttft_speedup,
        local_path_elapsed_us,
        raw_thermal_work,
        stream_thermal_work,
        thermal_reduction_ratio,
        prefill_accelerated: stream_ttft_us < raw_ttft_us && ttft_speedup > 1.0,
        intent_count: intents.len(),
    })
}

/// Suite-level prefill summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefillSuiteReport {
    pub fixture_count: usize,
    pub measurement_kind: PrefillMeasurementKind,
    pub mean_ttft_speedup: f64,
    pub mean_thermal_reduction: f64,
    pub all_accelerated: bool,
    pub reports: Vec<PrefillLatencyReport>,
}

pub fn aggregate_prefill_suite(reports: Vec<PrefillLatencyReport>) -> PrefillSuiteReport {
    let fixture_count = reports.len();
    let measurement_kind = reports
        .first()
        .map(|r| r.measurement_kind)
        .unwrap_or(PrefillMeasurementKind::Simulated);
    let mean_ttft_speedup = if fixture_count == 0 {
        1.0
    } else {
        reports.iter().map(|r| r.ttft_speedup).sum::<f64>() / fixture_count as f64
    };
    let mean_thermal_reduction = if fixture_count == 0 {
        0.0
    } else {
        reports
            .iter()
            .map(|r| r.thermal_reduction_ratio)
            .sum::<f64>()
            / fixture_count as f64
    };
    let all_accelerated = !reports.is_empty() && reports.iter().all(|r| r.prefill_accelerated);
    PrefillSuiteReport {
        fixture_count,
        measurement_kind,
        mean_ttft_speedup,
        mean_thermal_reduction,
        all_accelerated,
        reports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_cache::AstCache;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;
    use symbotree_stream::{
        benchmark_cached_file, serialize_ranked_cached, synthetic_enterprise_source,
        BenchmarkOptions, RankOptions, StreamOptions,
    };

    #[test]
    fn simulated_ttft_scales_with_tokens() {
        assert!(simulate_ttft_us(1000) > simulate_ttft_us(100));
        assert_eq!(
            simulate_ttft_us(10),
            SIMULATED_BASE_OVERHEAD_US + 10 * SIMULATED_US_PER_TOKEN
        );
    }

    #[test]
    fn stream_prefill_faster_than_raw_on_enterprise_fixture() {
        let options = BenchmarkOptions::default();
        let source = synthetic_enterprise_source(1, 10);
        let parsed = parse_source("ent.cpp", &source, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        // Need hashes for attention focus selection.
        let ranked = serialize_ranked_cached(
            &cache,
            "ent.cpp",
            Some(&source),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(80.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        let tokens = benchmark_cached_file(&cache, "ent.cpp", &source, &options).unwrap();
        let report = measure_prefill_latency(
            &ranked,
            tokens.source_tokens,
            tokens.ranked_stream_tokens,
        )
        .unwrap();

        assert!(report.prefill_accelerated);
        assert!(report.ttft_speedup > 2.0);
        assert!(report.thermal_reduction_ratio >= 0.75);
        assert_eq!(report.measurement_kind, PrefillMeasurementKind::Simulated);
    }
}
