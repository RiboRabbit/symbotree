//! Python-to-C++ translation pipeline for quantitative research scripts
//! (QUANT-901).
//!
//! Parses Pandas / NumPy-style Python into the Symbotree AST, maps structural
//! operations into the unified Abstract Semantic Graph (ASG), emits a strictly
//! typed C++ translation unit, and records \(H_{node\_py}\) alongside
//! \(H_{node\_cpp}\) in the SQLite AST cache.

mod emit;
mod ops;
mod pipeline;
mod validate;

pub use emit::{emit_black_scholes_harness, emit_cpp_translation, emit_ma_crossover_harness};
pub use ops::{discover_quant_ops, QuantOp, QuantOpKind};
pub use pipeline::{translate_python_to_cpp, TranslateOptions, TranslateReport};
pub use validate::{
    assert_black_scholes_math_match, assert_ma_crossover_math_match, fixture_prices,
    python_black_scholes_call, python_black_scholes_put, python_ma_crossover_signal,
    MathMatchReport, BS_K, BS_R, BS_S, BS_SIGMA, BS_T, MATH_EPSILON,
};
