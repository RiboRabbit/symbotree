//! Agentic Function-Calling Schema & RPC Daemon (CLI-1102 / `symbotreed`).
//!
//! Exposes MCP-compliant tool definitions over a token-authenticated UNIX
//! domain socket JSON-RPC surface. Tool handlers call into the same
//! parse / hash / stream / patch / scan platform crates that back CLI-1101
//! (`symbotree`), preserving DECODER-501..504 admission + O(1) rollback and
//! ENGINE-401..404 gatekeeping invariants.
//!
//! AUTONOMY-1502 adds an authenticated TCP remote MCP/API gateway
//! (`--listen HOST:PORT`) with a least-privilege autonomy tool allowlist so
//! Cursor can reach soak deployments without unauthenticated public exposure.
//!
//! CLOUD-1603 maps the Cloud Run `PORT` env to `0.0.0.0:$PORT` when neither
//! `--listen` nor `SYMBOTREE_LISTEN` is set, so the same image can serve the
//! hosted Cursor MCP edge without reworking allowlist semantics.
//!
//! CLOUD-1604 adds the `autonomy-edge` allowlist preset (stricter than soak
//! `autonomy`) and documents Secret Manager → `SYMBOTREE_RPC_TOKEN` injection
//! for the public Cloud Run URL.
//!
//! INSTRUMENT-601 embeds the bpftime userspace probe engine in
//! [`DaemonState::probes`] so agents can attach selective high-risk AST
//! probes without root / kernel uprobes.
//!
//! INSTRUMENT-602 extends the surface with heap→AST object staleness and
//! exception-path telemetry (`trace_object_staleness` / `list_stale_objects`).
//!
//! INSTRUMENT-603 extends the surface with USDT NOP injection and marker
//! attach for JIT / GC languages.
//!
//! INSTRUMENT-604 adds lock-free eBPF ring-buffer drain
//! (`drain_probe_telemetry` / `list_telemetry_events`) for Stage 4 Deny and
//! staleness post-mortem telemetry.
//!
//! AUTONOMY-1504 adds durable self-heal queue tools
//! (`list_heal_queue` / `ingest_heal_queue`).
//!
//! CTXPACK-1802 adds the offline [`session_accounting`] harness, which
//! measures session-level token totals for a packed run against a raw-read
//! baseline over the documented benchmark task list. It is a measurement
//! surface only: no socket, no network, no GPU.
//!
//! SYMBODOC-3809 adds [`symbodoc_session`], the docs dual of that harness
//! (`focus=docs:` on the existing `pack_context` tool; `mcp_tools_new=0`).
//!
//! CTXPACK-2001 adds [`delivery`], which generates the non-Cursor delivery
//! channels for the packed-context discipline (`InitializeResult.instructions`
//! and a portable memory file) from the one canonical rules file, so a
//! Gemini CLI or Claude Code session gets the rules and not just the tool.
//!
//! CTXPACK-2002 adds [`real_repo_baseline`], a second measurement artifact
//! *beside* the frozen synthetic STREAM-304 one: it measures `pack_context` over
//! the repository's own git-tracked sources and ratchets against regression, so
//! the published numbers say which corpus they came from.

pub mod agent_leases;
pub mod agent_tool_paths;
pub mod allowlist;
pub mod auth;
pub mod bref_fleet_gate;
pub mod community;
pub mod delivery;
pub mod e3_crdt;
pub mod e6_sticky;
pub mod e_infinity_cov;
pub mod engram_ledger;
pub mod engram_meaning;
pub mod engram_replay;
pub mod file_minhash;
pub mod fleet_kpi_gate;
pub mod fluency_multi_host_soak;
pub mod fs_identity;
pub mod homeostasis;
pub mod k_agent_eval;
pub mod mcp;
pub mod mission_compiler;
pub mod mission_q;
pub mod multi_host_soak;
pub mod online_plasticity;
pub mod ontology;
pub mod pack_reply_journal;
pub mod parse_epoch;
pub mod peg;
pub mod platform;
pub mod playbook_observation;
pub mod quotient;
pub mod real_repo_baseline;
pub mod residual_roam;
pub mod scip_ingest;
pub mod server;
pub mod session_accounting;
pub mod span_clamp;
pub mod structured_refuse;
pub mod symbodoc;
pub mod symbodoc_edge_poa;
pub mod symbodoc_session;
pub mod task_algebra_suite;
pub mod task_orchestrator;
pub mod team_fluency;
pub mod ultimate_fluency_poa;
pub mod workspace_fs;
pub mod world;
pub mod world_commit;

pub use allowlist::{
    ToolAllowlist, ALL_PRESET, AUTONOMY_EDGE_PRESET, AUTONOMY_EDGE_TOOLS, AUTONOMY_PRESET,
    AUTONOMY_READONLY_TOOLS, EDGE_MUTATOR_DENYLIST, KERNEL_4203_MUTATOR_NM_TOKENS,
    KERNEL_4203_TICKET,
};

pub use auth::{generate_token, resolve_token, AuthError, AuthToken};
pub use delivery::{
    delivery_channel_tokens, mcp_instructions, memory_file, rule_ids, rule_sections,
    DeliveryChannelTokens, RuleSection, DELIVERY_CHANNEL_NAMES, MEMORY_FILE_REL_PATH,
    MIN_CHANNEL_TOKEN_SHARE, PACKED_AGENT_RULES, RULES_REL_PATH,
};
pub use fs_identity::{
    attach_fs_identity, detect_fs_identity, with_fs_identity, FsIdentity, FsIdentityReport,
    FS_IDENTITY_LOCAL, FS_IDENTITY_PLANE_SPLIT, FS_IDENTITY_SESSION,
};
pub use mcp::{mcp_tools, McpTool, MCP_PROTOCOL_VERSION};
pub use parse_epoch::{
    note_and_bind_for_apply, BoundPath, BoundPathError, KERNEL_4201_TICKET,
    KERNEL_4202_APPLY_EPOCH, KERNEL_4202_TICKET,
};
#[cfg(not(feature = "public-edge"))]
pub use platform::execute_ast_surgery;
pub use platform::{
    attach_bpftime_probes, attach_usdt_probes, detach_bpftime_probes, drain_probe_telemetry,
    ingest_heal_queue, inject_usdt_markers, list_heal_queue, list_probe_targets,
    list_promote_status, list_stale_objects, list_telemetry_events, pack_context, query_ast_node,
    run_closed_loop_tool, run_sast_scan, trace_object_staleness, AttachBpftimeProbesRequest,
    AttachUsdtProbesRequest, DetachBpftimeProbesRequest, DrainProbeTelemetryRequest,
    ExecuteAstSurgeryRequest, IngestHealQueueRequest, InjectUsdtMarkersRequest,
    ListHealQueueRequest, ListProbeTargetsRequest, ListPromoteStatusRequest,
    ListStaleObjectsRequest, ListTelemetryEventsRequest, PackContextRequest, PlatformError,
    QueryAstNodeRequest, RunClosedLoopRequest, RunSastScanRequest, TraceObjectStalenessRequest,
    DEFAULT_PACK_EDIT_DEPTH, DEFAULT_PACK_THRESHOLD_PERCENTILE, DEFAULT_RESPONSE_BUDGET_TOKENS,
    PACK_SCHEMA_PREFIX_REF,
};
pub use real_repo_baseline::{
    compare_to_baseline, load_baseline, repo_fit_ratio, run_real_repo_baseline,
    travel_mandatory_for_repo_fit, world_repo_fit_ratchet, world_repo_fit_ratchet_from_committed,
    Distribution, FileMeasurement, RealRepoBaselineOptions, RealRepoBaselineReport,
    WorldRepoFitRatchet, CORPUS_ROOTS, MIN_SOURCE_BYTES, RATCHET_TOLERANCE,
};
pub use server::{
    default_socket_path, listen_spec_from_port, listen_spec_from_port_env, parse_listen_addr,
    serve_unix, DaemonConfig, DaemonState,
};
pub use session_accounting::{
    project_world_session_envelope, run_session_accounting, session_tasks,
    SessionAccountingOptions, SessionAccountingReport, SessionTask, SessionTaskReport,
    SessionTotals, WorldSessionEnvelopeReport, SESSION_REDUCTION_TARGET,
};
pub use symbotree_instrument::ProbeManager;
pub use workspace_fs::{
    handle_workspace_fs_rpc, session_active, session_id_from_env, take_last_bytes_source,
    write_allowed, BytesSource, PathResolver, ENV_SESSION_PLANE_FALLBACK, ENV_WORKSPACE_SESSION,
};
