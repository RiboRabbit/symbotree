//! Python-to-C++ translation pipeline for quantitative research scripts
//! (QUANT-901), low-latency C++ execution module generation (QUANT-902),
//! Z3 structural risk gatekeeping (QUANT-903), and eBPF / bpftime latency
//! profiling for trade execution (QUANT-904).
//!
//! QUANT-901 parses Pandas / NumPy-style Python into the Symbotree AST, maps
//! structural operations into the unified Abstract Semantic Graph (ASG), emits
//! a strictly typed C++ translation unit, and records \(H_{node\_py}\) alongside
//! \(H_{node\_cpp}\) in the SQLite AST cache.
//!
//! QUANT-902 drives the Local AST Surgery Decoder over that translation to
//! emit locality-/branch-optimized native modules, compiles them with `g++`,
//! and benchmarks ≥10× latency improvement versus the Python baseline.
//!
//! QUANT-903 runs ENGINE-402/403 Z3/OfflineSmt BMC over the generated module
//! AST so \(P(\text{OrderExecution}) \mid P(\text{RiskCheckPassed}) = 1\);
//! exception-branch risk bypasses are rejected and block module emission.
//!
//! QUANT-904 attaches bpftime userspace probes to high-risk execution /
//! risk-check AST nodes, measures TTFT-equivalent signal→order latency,
//! maps spikes to static \(H_{node}\) hashes, and feeds an additive PGO hook.

mod emit;
mod latency_profile;
mod module;
mod ops;
mod pipeline;
mod risk_gate;
mod validate;

pub use emit::{emit_black_scholes_harness, emit_cpp_translation, emit_ma_crossover_harness};
pub use latency_profile::{
    discover_quant_latency_targets, profile_execution_latency, profile_module_report,
    LatencyProfileOptions, LatencyProfileReport, LatencySample, PgoHotNode, PgoLatencyHook,
    PgoProfileHint, ABSOLUTE_OVERHEAD_ACCEPT_RATIO, HF_SIM_ITERS, HF_SIM_N, KERNEL_UPROBE_TAX_NS,
    MAX_PROBE_OVERHEAD_RATIO, SPIKE_MEDIAN_MULTIPLIER,
};
pub use module::{
    benchmark_python_vs_cpp, generate_execution_module, generate_execution_module_from_python,
    module_fixture_prices, LatencyBenchReport, ModuleOptions, ModuleReport, BENCH_ITERS, BENCH_N,
    MIN_SPEEDUP,
};
pub use ops::{discover_quant_ops, QuantOp, QuantOpKind};
pub use pipeline::{translate_python_to_cpp, TranslateOptions, TranslateReport};
pub use risk_gate::{
    analyze_risk_structure, ensure_risk_scaffold, gate_execution_module,
    inject_exception_risk_bypass, ranked_module_stream, world_from_analysis, RiskGateOptions,
    RiskGateReport, RiskStructureAnalysis, EXCEPTION_BYPASS_TRADE_ENTRY,
    RISK_GATE_THRESHOLD_PERCENTILE, RISK_SCAFFOLD,
};
pub use validate::{
    assert_black_scholes_math_match, assert_ma_crossover_math_match, fixture_prices,
    python_black_scholes_call, python_black_scholes_put, python_ma_crossover_signal,
    MathMatchReport, BS_K, BS_R, BS_S, BS_SIGMA, BS_T, MATH_EPSILON,
};
