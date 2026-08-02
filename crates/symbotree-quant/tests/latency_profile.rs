//! QUANT-904 DoD: bpftime probes measure C++ module execution latency and
//! correlate spikes strictly to static AST node hashes (H_node).

use std::path::PathBuf;

use symbotree_cache::AstCache;
use symbotree_core::telemetry::TelemetryKind;
use symbotree_decoder::cpp_toolchain_available;
use symbotree_instrument::{HighRiskKind, ProbeManager};
use symbotree_quant::{
    generate_execution_module_from_python, profile_execution_latency, LatencyProfileOptions,
    ModuleOptions, TranslateOptions,
};

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/quant")
        .join(name)
}

#[test]
fn hf_fixture_probes_map_latency_to_h_node() {
    let path = sample("hf_latency_sim.cpp");
    let source = std::fs::read_to_string(&path).expect("read hf_latency_sim.cpp");
    let mut cache = AstCache::open_in_memory().unwrap();

    let report = profile_execution_latency(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        None,
        &LatencyProfileOptions {
            hf_iters: 1_024,
            measure_overhead: true,
            emit_telemetry: true,
            ..LatencyProfileOptions::default()
        },
    )
    .expect("QUANT-904 HF profile");

    assert!(
        report
            .targets
            .iter()
            .any(|t| t.risk_kind == HighRiskKind::RiskCheck),
        "must probe risk_check AST nodes"
    );
    assert!(
        report
            .targets
            .iter()
            .any(|t| t.risk_kind == HighRiskKind::OrderExecution),
        "must probe order_execute AST nodes"
    );
    assert!(
        report
            .targets
            .iter()
            .any(|t| t.risk_kind == HighRiskKind::SignalGeneration),
        "must probe signal-generation AST nodes"
    );

    assert!(report.hashes_correlated, "{}", report.detail);
    assert!(!report.designated_hashes.is_empty());
    assert!(!report.samples.is_empty());
    for sample in &report.samples {
        assert!(
            report
                .designated_hashes
                .iter()
                .any(|h| h == &sample.node_hash),
            "sample H_node {:?} not in designated set",
            sample.node_hash
        );
        // Every sample must resolve in the SQLite AST cache.
        let row = cache
            .node_by_hash(path.to_str().unwrap(), &sample.node_hash)
            .unwrap();
        assert!(
            row.is_some(),
            "H_node {:?} missing from cache",
            sample.node_hash
        );
    }

    assert!(report.pgo.ready_for_bootstrap_pgo);
    assert!(report.signal_to_order_median_ns > 0);
    assert!(
        report.overhead_insignificant,
        "overhead={:?}",
        report.overhead_ratio
    );
    assert!(report.rootless, "attach must remain rootless");
    assert!(report.ok, "{}", report.detail);

    if cpp_toolchain_available() {
        assert!(report.binary_path.is_some());
        assert!(report.attachments > 0, "expected bpftime attachments");
    }
}

#[test]
fn generated_module_latency_profile_correlates_ast_nodes() {
    let path = sample("ma_crossover.py");
    let source = std::fs::read_to_string(&path).expect("read ma_crossover.py");
    let path_str = path.to_str().unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let report = generate_execution_module_from_python(
        path_str,
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
        &ModuleOptions {
            cache_write: true,
            benchmark: false,
            smt_gate: true,
            latency_profile: true,
            ..ModuleOptions::default()
        },
    )
    .expect("QUANT-902/903/904 module + latency profile");

    assert!(!report.module_blocked);
    let profile = report
        .latency_profile
        .as_ref()
        .expect("latency_profile present");
    assert!(profile.hashes_correlated, "{}", profile.detail);
    assert!(profile.overhead_insignificant);
    assert!(profile.pgo.ready_for_bootstrap_pgo);
    assert!(profile
        .targets
        .iter()
        .any(|t| t.risk_kind == HighRiskKind::RiskCheck));
    assert!(profile
        .targets
        .iter()
        .any(|t| t.risk_kind == HighRiskKind::OrderExecution));
    assert!(report.ok, "module+profile not ok: {}", profile.detail);
}

#[test]
fn telemetry_latency_events_carry_h_node() {
    let path = sample("trade_sound.cpp");
    let source = std::fs::read_to_string(&path).unwrap();
    let source = format!(
        "#include <vector>\n{source}\nstd::vector<int> moving_average_crossover(const std::vector<double>& p, int a, int b) {{\n  (void)p; (void)a; (void)b; return {{1}};\n}}\n"
    );
    let mut cache = AstCache::open_in_memory().unwrap();
    let probes = ProbeManager::new();
    let _ = probes; // ensure global sink installed before profiling

    let report = profile_execution_latency(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        None,
        &LatencyProfileOptions {
            hf_iters: 128,
            measure_overhead: false,
            emit_telemetry: true,
            ..LatencyProfileOptions::default()
        },
    )
    .expect("profile");

    assert!(report.telemetry_emitted > 0 || !report.samples.is_empty());
    // Re-emit through a fresh manager to inspect drain shape.
    let mgr = ProbeManager::new();
    for sample in report.samples.iter().take(4) {
        let ok = mgr.emit_telemetry(
            symbotree_core::telemetry::TelemetryEvent::execution_latency(
                sample.node_hash.clone(),
                &report.module_path,
                sample.latency_ns,
                sample.spike,
                "unit",
            ),
        );
        assert!(ok);
    }
    let drained = mgr.drain_telemetry_all();
    assert!(
        drained
            .iter()
            .any(|e| e.kind == TelemetryKind::ExecutionLatency && e.node_hash.is_some()),
        "expected ExecutionLatency events with H_node: {drained:?}"
    );
    for event in drained
        .iter()
        .filter(|e| e.kind == TelemetryKind::ExecutionLatency)
    {
        let hash = event.node_hash.as_ref().expect("H_node required");
        assert!(
            report.designated_hashes.iter().any(|h| h == hash),
            "telemetry H_node {hash:?} not in designated set"
        );
    }
}
