//! Self-hosting bootstrap pipeline (BOOTSTRAP-700).
//!
//! BOOTSTRAP-701 Stage 1 (Inception / Host Parse) ingests the active
//! Symbotree Rust/C++ repository through the standard multi-grammar parser,
//! materializes an internal SQLite AST node graph whose \(H_{node}\) values
//! match the physical codebase structure, and asserts line/function parity
//! between raw sources and the generated AST.
//!
//! BOOTSTRAP-702 Stage 2 (Self-Optimization) consumes QUANT-904
//! [`PgoLatencyHook`] signals, routes bottlenecks through the Neuro-Symbolic
//! Engine, selects rewrites on a Pareto frontier (latency vs KV-cache VRAM),
//! and applies them inside an isolated Shadow Graph — halting when
//! \(H_{current} = H_{cached}\).

mod host_parse;
mod self_optimize;

pub use host_parse::{
    assert_host_parity, count_raw_functions, count_raw_lines, discover_host_sources, host_parse,
    host_parse_repo, FileParity, HostParseOptions, HostParseReport, MappedEntity, MappedEntityKind,
    DEFAULT_HOST_SKIP_DIRS, HOST_SOURCE_EXTENSIONS,
};
pub use self_optimize::{
    assert_self_optimize_dod, contains_inefficient_sort, emit_optimized_native_sort_module,
    inject_inefficient_sorting_loop, run_self_optimize, run_self_optimize_file,
    run_self_optimize_injected, Bottleneck, RewriteCandidate, SelfOptimizeOptions,
    SelfOptimizeReport, ShadowGraphReport, INEFFICIENT_SORT_MARKER, MIN_IMPROVEMENT_RATIO,
    PGO_OPTIMIZED_SORT_KIND, SORT_BENCH_ITERS, SORT_BENCH_N,
};
