//! Python-to-C++ translation pipeline for quantitative research scripts
//! (QUANT-901) and low-latency C++ execution module generation (QUANT-902).
//!
//! QUANT-901 parses Pandas / NumPy-style Python into the Symbotree AST, maps
//! structural operations into the unified Abstract Semantic Graph (ASG), emits
//! a strictly typed C++ translation unit, and records \(H_{node\_py}\) alongside
//! \(H_{node\_cpp}\) in the SQLite AST cache.
//!
//! QUANT-902 drives the Local AST Surgery Decoder over that translation to
//! emit locality-/branch-optimized native modules, compiles them with `g++`,
//! and benchmarks ≥10× latency improvement versus the Python baseline.

mod emit;
mod module;
mod ops;
mod pipeline;
mod validate;

pub use emit::{emit_black_scholes_harness, emit_cpp_translation, emit_ma_crossover_harness};
pub use module::{
    benchmark_python_vs_cpp, generate_execution_module, generate_execution_module_from_python,
    module_fixture_prices, LatencyBenchReport, ModuleOptions, ModuleReport, BENCH_ITERS, BENCH_N,
    MIN_SPEEDUP,
};
pub use ops::{discover_quant_ops, QuantOp, QuantOpKind};
pub use pipeline::{translate_python_to_cpp, TranslateOptions, TranslateReport};
pub use validate::{
    assert_black_scholes_math_match, assert_ma_crossover_math_match, fixture_prices,
    python_black_scholes_call, python_black_scholes_put, python_ma_crossover_signal,
    MathMatchReport, BS_K, BS_R, BS_S, BS_SIGMA, BS_T, MATH_EPSILON,
};
