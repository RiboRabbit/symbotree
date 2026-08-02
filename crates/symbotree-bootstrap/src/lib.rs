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
//!
//! BOOTSTRAP-703 Stage 3 (Full Self-Hosting Execution) configures the Local
//! AST Surgery Decoder to emit compiled binary targets for the parser,
//! symbolic encoder, and AST surgical patcher; hot-swaps the running process
//! image onto those binaries; and verifies multi-pass edits with zero
//! degradation while remaining independent of the Stage 0 host compiler.
//!
//! AUTONOMY-1503 emits a machine-readable architect capability + risk
//! inventory over the first-party crates (analysis only).

mod architect_inventory;
mod host_parse;
mod self_host;
mod self_optimize;

pub use architect_inventory::{
    assert_architect_inventory_dod, build_architect_inventory, build_architect_inventory_at,
    crate_entrypoint, detect_missing_crates, fixture_subset_paths, ArchitectInventory,
    ArchitectInventoryOptions, ComponentInventory, FindingCategory, InventoryFinding,
    INVENTORY_SCHEMA_VERSION, INVENTORY_TICKET, REQUIRED_COMPONENTS,
};
pub use host_parse::{
    assert_host_parity, count_raw_functions, count_raw_lines, discover_host_sources, host_parse,
    host_parse_repo, FileParity, HostParseOptions, HostParseReport, MappedEntity, MappedEntityKind,
    DEFAULT_HOST_SKIP_DIRS, HOST_SOURCE_EXTENSIONS,
};
pub use self_host::{
    assert_self_host_dod, emit_core_module_source, emit_self_hosted_encoder_module,
    emit_self_hosted_parser_module, emit_self_hosted_patcher_module, encode_h_node_ref,
    fnv1a64_strip_ws, hot_swap_binary, hot_swap_running_process, inject_self_host_fixture,
    run_self_host, run_self_host_file, run_self_host_injected, CoreModuleArtifact, CoreModuleKind,
    HotSwapReport, MultipassEditPass, SelfHostOptions, SelfHostReport, ACTIVE_ENCODER_NAME,
    ACTIVE_PARSER_NAME, ACTIVE_PATCHER_NAME, ACTIVE_PROCESS_NAME, DEFAULT_MULTIPASS_EDITS,
    SELF_HOSTED_ENCODER_KIND, SELF_HOSTED_PARSER_KIND, SELF_HOSTED_PATCHER_KIND,
};
pub use self_optimize::{
    assert_self_optimize_dod, contains_inefficient_sort, emit_optimized_native_sort_module,
    inject_inefficient_sorting_loop, run_self_optimize, run_self_optimize_file,
    run_self_optimize_injected, Bottleneck, RewriteCandidate, SelfOptimizeOptions,
    SelfOptimizeReport, ShadowGraphReport, INEFFICIENT_SORT_MARKER, MIN_IMPROVEMENT_RATIO,
    PGO_OPTIMIZED_SORT_KIND, SORT_BENCH_ITERS, SORT_BENCH_N,
};
