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
//!
//! AUTONOMY-1504 aggregates soak / CI / SAST / ring-buffer / failing-test
//! regressions into a durable self-heal queue (bugs are first-class).
//!
//! AUTONOMY-1505 runs ENGINE→Z3/BMC→DECODER surgical self-heal / optimize
//! per heal-queue item under Shadow Graph with DECODER-504 rollback.
//!
//! AUTONOMY-1506 closes the loop: Cursor (via remote MCP) drives
//! analyze → queue → heal against the soak deployment, then promotes via
//! branch/PR/CI only (dry-run plan or apply sandbox; never silent main).

mod architect_inventory;
mod closed_loop;
mod heal_queue;
mod host_parse;
mod self_heal;
mod self_host;
mod self_optimize;

pub use architect_inventory::{
    assert_architect_inventory_dod, build_architect_inventory, build_architect_inventory_at,
    crate_entrypoint, detect_missing_crates, fixture_subset_paths, ArchitectInventory,
    ArchitectInventoryOptions, ComponentInventory, FindingCategory, InventoryFinding,
    INVENTORY_SCHEMA_VERSION, INVENTORY_TICKET, REQUIRED_COMPONENTS,
};
pub use closed_loop::{
    assert_closed_loop_dod, check_ci_gate_surface, corpus_fixture_only, evaluate_l5_promote,
    load_promote_status, resolve_l5_unlock, run_closed_loop, ArtifactMapping,
    CiDiscoveryComplexity, CiDiscoveryHonesty, ClosedLoopOptions, ClosedLoopReport,
    ClosedLoopStageReport, L5GateDecision, L5GateInput, L5UnlockStatus, PromotePlan, PromoteStatus,
    WorldToRepoHonesty, CI_DISCOVERY_CLAIM_BOUND, CI_DISCOVERY_SOURCE, CI_DISCOVERY_TICKET,
    CI_DISCOVERY_WORKFLOWS, CLOSED_LOOP_TICKET, DEFAULT_LEASE_STUB, DEFAULT_PROMOTE_STATUS_PATH,
    DEFAULT_SANDBOX_DIR, L5_PROMOTE_TICKET, L5_UNLOCK_ARTIFACT_REL, L5_UNLOCK_ENV, L5_UNLOCK_ID,
    REQUIRED_CI_GATES, WORLD_TO_REPO_TICKET,
};
pub use heal_queue::{
    assert_heal_queue_dod, build_heal_queue_dod_demo, default_queue_path, enqueue_unique,
    infer_component, ingest_ci_report, ingest_sast_findings, ingest_soak_summary,
    ingest_telemetry_events, ingest_test_report, inject_known_bug_fixture, load_heal_queue,
    run_heal_queue_ingest, save_heal_queue, HealClass, HealIngestPaths, HealItem, HealQueue,
    HealQueueOptions, HealSource, DEFAULT_HEAL_QUEUE_PATH, HEAL_QUEUE_SCHEMA_VERSION,
    HEAL_QUEUE_TICKET, KNOWN_BUG_FIXTURE_PATH, KNOWN_BUG_MARKER,
};
pub use host_parse::{
    assert_host_parity, count_raw_functions, count_raw_lines, discover_host_sources, host_parse,
    host_parse_repo, FileParity, HostParseOptions, HostParseReport, MappedEntity, MappedEntityKind,
    DEFAULT_HOST_SKIP_DIRS, HOST_SOURCE_EXTENSIONS,
};
pub use self_heal::{
    assert_self_heal_dod, build_self_heal_dod_queue, contains_poisoned_off_by_one,
    inject_micro_opt_fixture, inject_poisoned_bug_fixture, is_poisoned_bug_healed,
    run_self_heal_item, run_self_heal_queue, GateSummary, RollbackSummary, SelfHealItemReport,
    SelfHealOptions, SelfHealReport, ShadowHealReport, DEFAULT_SELF_HEAL_ARTIFACT_DIR,
    HEAL_OFF_BY_ONE_KIND, MICRO_OPT_LOGICAL_PATH, POISONED_BUG_FIXTURE_PATH, POISONED_BUG_MARKER,
    POISONED_BUG_TARGET, SELF_HEAL_TICKET,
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
