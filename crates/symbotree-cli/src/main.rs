//! Symbotree unified CLI (CLI-1101).
//!
//! Subcommands map to the core pipeline: parse → hash → stream → patch/scan,
//! plus the Phase-3 intent/decode/doctor surface built by ENGINE/DECODER tickets.
//!
//! Every subcommand that reads source code goes through the CACHE-203
//! masking boundary, so nothing this binary prints or persists can contain a
//! credential. `parse`, `hash` and `mask` additionally record what they
//! masked into the local encrypted vault (created lazily, only when a
//! secret is actually found) so DECODER-500 can restore native code later;
//! `diff`/`scan` mask without recording, because they are the batch/CI hot
//! path and never need the reverse mapping.
//!
//! Exit codes (CLI-1101): 0 success, 1 surgery/application error, 2 SMT
//! validation failure. Clap usage errors also exit non-zero with a
//! descriptive message on stderr.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;
use symbotree_bootstrap::{
    assert_architect_inventory_dod, assert_closed_loop_dod, assert_heal_queue_dod,
    assert_host_parity, assert_self_heal_dod, assert_self_host_dod, assert_self_optimize_dod,
    build_architect_inventory, build_self_heal_dod_queue, default_queue_path, host_parse_repo,
    inject_inefficient_sorting_loop, inject_self_host_fixture, load_heal_queue, run_closed_loop,
    run_heal_queue_ingest, run_self_heal_queue, run_self_host, run_self_host_file,
    run_self_optimize, run_self_optimize_file, ArchitectInventoryOptions, ClosedLoopOptions,
    HealClass, HealIngestPaths, HealQueueOptions, HostParseOptions, SelfHealOptions,
    SelfHostOptions, SelfOptimizeOptions, DEFAULT_SANDBOX_DIR, DEFAULT_SELF_HEAL_ARTIFACT_DIR,
};
use symbotree_cache::{AstCache, HashMode};
use symbotree_core::{
    audit_payload, mask_source, ExitCode, Language, MaskedSource, ParseResult, SecretVault,
    SurgeryIntent, SurgeryOp,
};
use symbotree_decoder::{
    decode_locally, decode_with_rollback, find_named_subtree, is_stage4_deny, localize_intents,
    parse_intent_batch_str, DecodeRequest, NativeCompiler,
};
use symbotree_engine::{
    aggregate_prefill_suite, gatekeep_intents_parallel_with, measure_prefill_latency,
    run_autonomous_edit_loop, BackendKind, EngineOptions, GateVerdict, GatekeepOptions,
    NeuralEngine, PrefillLatencyReport, RouterConfig,
};
use symbotree_parser::{
    map_cross_language_boundaries, parse_masked_source, parse_source, AsgParseUnit,
    ParserWorkerPool, WorkerPoolConfig,
};
use symbotree_quant::{
    generate_execution_module_from_python, translate_python_to_cpp, ModuleOptions, TranslateOptions,
};
use symbotree_sast::{
    audit_package_update, findings_to_sarif, plan_remediations, scan_changed_subtrees,
    vulnerability_scan_cleared, AdmissionDecision, SastFinding, SupplyChainAuditOptions,
};
use symbotree_stream::{
    aggregate_suite, benchmark_cached_file, encode_dense, serialize_cached,
    serialize_ranked_cached, BenchmarkOptions, RankOptions, StreamOptions, TokenReductionReport,
};
use tracing::info_span;
use tracing_subscriber::fmt::format::FmtSpan;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

/// Process-wide OTLP tracer provider (OBS-1301). Kept alive for the CLI
/// lifetime and shut down on exit when `SYMBOTREE_LOG=trace` exports spans.
static OTEL_PROVIDER: OnceLock<SdkTracerProvider> = OnceLock::new();

#[derive(Debug, Parser)]
#[command(
    name = "symbotree",
    version,
    about = "Neuro-symbolic AST engineering CLI",
    long_about = "Unified Symbotree CLI (CLI-1101): parse, hash, stream, patch, and scan source code via deterministic AST operations, with structured JSON/text output and standard exit codes (0 success, 1 surgery error, 2 SMT validation failure)."
)]
struct Cli {
    /// Output format
    #[arg(long, global = true, default_value = "json")]
    format: OutputFormat,

    /// Optional SQLite cache path (default: .symbotree/cache.db)
    #[arg(long, global = true)]
    cache: Option<PathBuf>,

    /// Encrypted mask -> plaintext vault (default: alongside the cache, as
    /// secrets.vault). Created only once a secret is actually masked.
    #[arg(long, global = true)]
    vault: Option<PathBuf>,

    /// Mask credentials without recording them; the masks become
    /// irreversible, so DECODER-500 cannot restore native code afterwards.
    #[arg(long, global = true)]
    no_vault: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Json,
    Text,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Parse a source file into a structural AST
    Parse {
        /// Path to source file
        file: PathBuf,
    },
    /// Parse multiple source files concurrently via the CPU worker pool (PARSER-103)
    ParseBatch {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS env
        /// var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Compute and persist \(H_{node}\) structural hashes
    Hash {
        /// Path to source file
        file: PathBuf,
    },
    /// Differential scan: report the cached subtrees invalidated by a
    /// re-parse (CACHE-202). Prefer `scan` for the CLI-1101 public name.
    Diff {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Persist the fresh parse after scanning (write-back)
        #[arg(long)]
        refresh: bool,
        /// Compare structure only (H_node), ignoring token text
        #[arg(long)]
        structural: bool,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Differential / SAST-oriented AST scan (CLI-1101 / CI-1003): report
    /// cached subtrees invalidated by a re-parse (CACHE-202), run SAST AST
    /// pattern queries over modified subtrees only, and optionally emit SARIF.
    Scan {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Persist the fresh parse after scanning (write-back)
        #[arg(long)]
        refresh: bool,
        /// Compare structure only (H_node), ignoring token text
        #[arg(long)]
        structural: bool,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
        /// Write SARIF 2.1.0 findings for GitHub code-scanning annotations
        #[arg(long)]
        sarif: Option<PathBuf>,
        /// Exit with code 1 when SAST findings are present (block merge)
        #[arg(long)]
        fail_on_findings: bool,
        /// Directory of baseline file contents keyed by the same relative
        /// paths as `files`. Seeded into the SQLite cache before the
        /// differential scan so only PR deltas are pattern-queried.
        #[arg(long)]
        baseline_dir: Option<PathBuf>,
    },
    /// Supply-chain zero-trust audit (SECURITY-801): ingest a known-safe
    /// third-party package baseline, differentially scan a version bump, and
    /// block install/merge when unexpected shell/network/disk/SQL sinks appear
    /// without a documented benign capability change.
    SupplyAudit {
        /// Known-safe baseline package directory (cached \(H_{node}\) baseline)
        #[arg(long)]
        baseline_dir: PathBuf,
        /// Candidate package directory (version bump / dependency update)
        #[arg(long)]
        update_dir: PathBuf,
        /// Optional changelog / README path acknowledging new capabilities
        #[arg(long)]
        docs: Option<PathBuf>,
        /// Package name override (defaults to package.name / directory name)
        #[arg(long)]
        package_name: Option<String>,
        /// Baseline version override (defaults to VERSION file)
        #[arg(long)]
        baseline_version: Option<String>,
        /// Update version override (defaults to VERSION file)
        #[arg(long)]
        update_version: Option<String>,
        /// Compare structure only (H_node), ignoring token text
        #[arg(long)]
        structural: bool,
        /// Exit with code 1 when admission is blocked (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        fail_on_attack: bool,
    },
    /// Surgical AST vulnerability patching (SECURITY-802): scan SAST /
    /// supply-chain sink findings and drive Local AST Surgery via structural
    /// SurgeryIntents (NodeHash targets only — never raw LLM syntax).
    VulnPatch {
        /// Paths to source files containing known vulnerabilities
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Verify the surgically rewritten source with gcc / javac
        #[arg(long)]
        compile: bool,
        /// Write modified source next to the input as `<stem>.decoded.<ext>`
        #[arg(long)]
        write: bool,
        /// Require ENGINE-402/403 SMT gatekeeping before decoder admission
        #[arg(long)]
        smt_gate: bool,
        /// PageRank percentile cutoff when --smt-gate routes intents
        #[arg(long, default_value = "40")]
        threshold_percentile: f64,
        /// Worker pool thread count
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Python→C++ quant translation pipeline (QUANT-901): parse Pandas /
    /// NumPy research scripts into the unified ASG, emit strictly typed C++,
    /// and record H_node_py alongside H_node_cpp in the SQLite AST cache.
    Translate {
        /// Paths to Python quant research scripts
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Persist Python + C++ ASTs, translates_to ASG edges, and
        /// H_node_py / H_node_cpp pairs into the SQLite cache (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Write generated C++ next to each input as `<stem>.translated.cpp`
        #[arg(long)]
        write: bool,
        /// Run Black-Scholes (or equivalent) mathematical equivalence checks
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        validate_math: bool,
    },
    /// Low-latency C++ execution module generation (QUANT-902) with optional
    /// QUANT-903 Z3 structural risk gatekeeping and QUANT-904 eBPF latency
    /// profiling: drive the Local AST Surgery Decoder over a QUANT-901
    /// translation, emit locality-/branch-optimized native kernels, compile
    /// with g++ -O3, optionally benchmark ≥10× vs the Python baseline, prove
    /// OrderExecution ⇒ RiskCheckPassed before admit, and attach bpftime
    /// probes that map signal→order latency to static H_node hashes.
    GenerateModule {
        /// Paths to Python quant research scripts
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Persist module AST hashes into the SQLite `execution_modules` table
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Write generated module C++ next to each input as `<stem>.module.cpp`
        #[arg(long)]
        write: bool,
        /// Run Python-vs-C++ latency benchmark (DoD ≥10×)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        benchmark: bool,
        /// Directory for linked native binaries (defaults to a temp path)
        #[arg(long)]
        binary_dir: Option<PathBuf>,
        /// QUANT-903: Z3/OfflineSmt BMC structural risk gate before admit
        #[arg(long, default_value_t = false)]
        smt_gate: bool,
        /// QUANT-903 DoD: inject exception-branch risk bypass (expect SMT reject)
        #[arg(long, default_value_t = false)]
        inject_risk_bypass: bool,
        /// QUANT-904: attach bpftime probes and profile signal→order latency
        #[arg(long, default_value_t = false)]
        latency_profile: bool,
    },
    /// Mask credentials at the local parser boundary and audit the outbound
    /// payload for leaks (CACHE-203)
    Mask {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Exit non-zero if any credential shape survives into the outbound
        /// payload
        #[arg(long)]
        audit: bool,
        /// Include the masked source in the JSON report
        #[arg(long)]
        emit_source: bool,
    },
    /// Map cross-language FFI / import boundaries into the ASG (PARSER-104)
    Asg {
        /// Paths to source files spanning the language boundary
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Persist ASTs + ASG edges into the SQLite cache
        #[arg(long)]
        cache_write: bool,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Flatten cached ASTs into an LLM-readable symbol stream (STREAM-301),
    /// optionally scored / thresholded via PageRank (STREAM-302) with
    /// Semantic Anchor exemption (STREAM-303). With `--benchmark`, also
    /// report STREAM-304 token-reduction / TTFT / prompt-cache metrics.
    Stream {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Include literal markers (still without echoing literal text)
        #[arg(long)]
        literals: bool,
        /// Emit the dense binary encoding as hex instead of the JSON array
        #[arg(long)]
        dense: bool,
        /// Attach PageRank centrality scores to each symbol (STREAM-302)
        #[arg(long)]
        rank: bool,
        /// Drop symbols scoring below this percentile (0..=100); implies --rank
        #[arg(long, value_name = "PERCENTILE")]
        threshold_percentile: Option<f64>,
        /// PageRank damping factor (default 0.85)
        #[arg(long, default_value = "0.85")]
        damping: f64,
        /// Disable STREAM-303 Semantic Anchor exemption (anchors drop like
        /// ordinary low-rank symbols when thresholding)
        #[arg(long)]
        no_semantic_anchors: bool,
        /// STREAM-304: compute token reduction, simulated/local TTFT, and
        /// prompt-cache utilization (implies --rank; default threshold 80)
        #[arg(long)]
        benchmark: bool,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Route a thresholded symbol stream into abstract SurgeryIntent values
    /// (ENGINE-401). Never regenerates raw syntax. Optional `--smt-gate`
    /// enables ENGINE-402/403 Z3 structural gatekeeping with BMC localization
    /// and a hard 50ms budget on CPU threads. Optional `--constrained-decoding`
    /// enables ENGINE-404 logit masking.
    Intent {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// PageRank percentile cutoff before intent routing (default 40)
        #[arg(long, default_value = "40")]
        threshold_percentile: f64,
        /// PageRank damping factor (default 0.85)
        #[arg(long, default_value = "0.85")]
        damping: f64,
        /// Disable STREAM-303 Semantic Anchor exemption
        #[arg(long)]
        no_semantic_anchors: bool,
        /// Force a backend: mock (CI default), local, or cloud
        #[arg(long, value_enum, default_value = "mock")]
        backend: IntentBackendCli,
        /// Run N autonomous edit-loop iterations and report VRAM/KV stats
        #[arg(long, value_name = "N")]
        loop_iterations: Option<usize>,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
        /// ENGINE-402/403: mathematically verify SurgeryIntents with the
        /// offline Z3-compatible SMT backend on multithreaded CPU cores
        /// (BMC-localized + 50ms budget) before any decoder admission.
        #[arg(long)]
        smt_gate: bool,
        /// Override SYMBOTREE_SMT_THREADS for the CPU SMT worker pool.
        #[arg(long, value_name = "N")]
        smt_threads: Option<usize>,
        /// Override SYMBOTREE_SMT_BUDGET_MS (ENGINE-403 hard ceiling; default 50).
        #[arg(long, value_name = "MS")]
        smt_budget_ms: Option<u64>,
        /// Disable ENGINE-403 BMC subtree localization (not recommended).
        #[arg(long)]
        no_bmc: bool,
        /// Testing strategy: inject a malformed Excise of the pre-trade
        /// risk_check node after routing so Z3 must reject the batch.
        #[arg(long)]
        inject_risk_bypass: bool,
        /// Testing strategy (ENGINE-403): inject an NP-hard CNF fragment so
        /// the 50ms budget fires and Cascading Constraint Fallback rejects.
        #[arg(long)]
        inject_np_hard: bool,
        /// ENGINE-404: force SurgeryIntent schema compliance via constrained
        /// decoding and logit masking (Outlines/Guidance-style).
        #[arg(long)]
        constrained_decoding: bool,
        /// Inference temperature for constrained decoding (default 1.5 —
        /// hallucination-inducing stress temperature for ENGINE-404 DoD).
        #[arg(long, default_value = "1.5")]
        temperature: f64,
    },
    /// Apply SMT-admissible SurgeryIntent locally (DECODER-501/502): excise /
    /// inject / replace AST subtrees via H_node localization and local codegen,
    /// preserving surrounding formatting with strict outside-span fidelity.
    /// Prefer `patch --intent` for the CLI-1101 public surgery entry point.
    Decode {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// JSON file or inline JSON payload containing a SurgeryIntent batch
        /// (Protocol Buffer–shaped). When omitted, constructs a
        /// RawSQLExecution → parameterized_query Replace intent for
        /// DECODER-501 fixtures.
        #[arg(long = "intent-json", visible_alias = "intent", value_name = "JSON")]
        intent_json: Option<String>,
        /// Symbolic name of the AST subtree to replace when --intent-json is
        /// omitted (default: RawSQLExecution).
        #[arg(long, default_value = "RawSQLExecution")]
        target_name: String,
        /// replacement_kind for the constructed Replace intent
        #[arg(long, default_value = "parameterized_query")]
        replacement_kind: String,
        /// Verify the surgically rewritten source with gcc / javac
        #[arg(long)]
        compile: bool,
        /// Write modified source next to the input as `<stem>.decoded.<ext>`
        #[arg(long)]
        write: bool,
        /// Require ENGINE-402/403 SMT gatekeeping before applying intents
        #[arg(long)]
        smt_gate: bool,
        /// PageRank percentile cutoff when --smt-gate routes intents
        #[arg(long, default_value = "40")]
        threshold_percentile: f64,
        /// Worker pool thread count
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Invoke the Local Surgery Decoder with a SurgeryIntent JSON payload
    /// (CLI-1101 `patch --intent`). Admission stays behind SMT-approved
    /// intents when `--smt-gate` is set; DECODER-504 O(1) rollback remains
    /// intact on Stage 4 Deny.
    Patch {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// SurgeryIntent JSON payload (inline) or path to a JSON file
        #[arg(long, value_name = "JSON")]
        intent: String,
        /// Verify the surgically rewritten source with gcc / javac
        #[arg(long)]
        compile: bool,
        /// Write modified source next to the input as `<stem>.decoded.<ext>`
        #[arg(long)]
        write: bool,
        /// Require ENGINE-402/403 SMT gatekeeping before applying intents
        #[arg(long)]
        smt_gate: bool,
        /// PageRank percentile cutoff when --smt-gate routes intents
        #[arg(long, default_value = "40")]
        threshold_percentile: f64,
        /// Worker pool thread count
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Stage 1 inception host parse (BOOTSTRAP-701): ingest the active
    /// Symbotree Rust/C++ repository into the SQLite AST graph, map every
    /// internal function and memory pointer to \(H_{node}\), and optionally
    /// assert raw↔AST line/function parity (zero ERROR nodes required).
    HostParse {
        /// Repository root to ingest (defaults to the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Persist ASTs into the SQLite cache (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Assert BOOTSTRAP-701 line/function/AST parity after ingest
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        parity: bool,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS
        /// env var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Stage 2 self-optimization (BOOTSTRAP-702): PGO latency signals →
    /// Neuro-Symbolic Engine → Pareto (latency vs KV-cache VRAM) → Shadow
    /// Graph rewrite of parser/cache hot paths. Halts when
    /// \(H_{current} = H_{cached}\).
    SelfOptimize {
        /// Hot-path source file (defaults to samples/bootstrap/inefficient_sort_parser.cpp)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Inject the DoD inefficient sorting loop instead of reading --path
        #[arg(long, default_value_t = false)]
        inject_inefficient_sort: bool,
        /// Persist ASTs into the SQLite cache (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Sort-benchmark element count
        #[arg(long, default_value_t = 4096)]
        bench_n: usize,
        /// Sort-benchmark iteration count
        #[arg(long, default_value_t = 24)]
        bench_iters: usize,
        /// Directory for optimized native module / binary artifacts
        #[arg(long)]
        binary_dir: Option<PathBuf>,
    },
    /// Stage 3 full self-hosting (BOOTSTRAP-703): Local AST Surgery Decoder
    /// emits compiled binary targets for parser / symbolic encoder / AST
    /// surgical patcher, hot-swaps the active process binaries, and runs a
    /// multi-pass edit exclusively on the self-hosted runtime.
    SelfHost {
        /// Multipass fixture (defaults to samples/bootstrap/self_host_multipass.cpp)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Inject the DoD multipass fixture instead of reading --path
        #[arg(long, default_value_t = false)]
        inject_fixture: bool,
        /// Persist ASTs into the SQLite cache (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Number of surgical edit passes in the e2e harness
        #[arg(long, default_value_t = 3)]
        multipass_edits: usize,
        /// Directory for self-hosted staging / active binaries
        #[arg(long)]
        binary_dir: Option<PathBuf>,
        /// Replace the current process image via execve after hot-swap
        #[arg(long, default_value_t = false)]
        exec_replace: bool,
    },
    /// AUTONOMY-1503 Principal-Architect capability + risk inventory over
    /// first-party crates (host-parse fixture subset; analysis only).
    ArchitectInventory {
        /// Repository root to analyze (defaults to the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Persist ASTs into the SQLite cache (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        cache_write: bool,
        /// Worker pool thread count for the fixture-subset host-parse
        #[arg(long)]
        threads: Option<usize>,
        /// Fail the process when the inventory DoD is not met (missing crates)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        require_dod: bool,
    },
    /// AUTONOMY-1506 closed-loop: Cursor-driven analyze→queue→heal→verify→promote
    /// (dry-run plan or apply sandbox PR; never silent main / force-push).
    ClosedLoop {
        /// Repository root (defaults to the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Durable AUTONOMY-1504 heal-queue JSON path
        #[arg(long)]
        queue: Option<PathBuf>,
        /// Build the DoD heal queue and run shadow self-heal as part of the loop
        #[arg(long, default_value_t = false)]
        demo: bool,
        /// Plan-only (default true). Mutually exclusive with successful apply semantics.
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        dry_run: bool,
        /// Materialize PR artifacts in a sandbox fork/branch (never force-pushes main)
        #[arg(long, default_value_t = false)]
        apply: bool,
        /// Skip the heal stage (reuse existing queue / artifacts)
        #[arg(long, default_value_t = false)]
        skip_heal: bool,
        /// Simulate CI regression so apply-mode exercises clean rollback
        #[arg(long, default_value_t = false)]
        force_regression: bool,
        /// Emit optional OVERSEER-style compliance hook artifacts (default true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        overseer_hooks: bool,
        /// Shadow heal artifact directory
        #[arg(long)]
        artifact_dir: Option<PathBuf>,
        /// Sandbox directory for promote PR artifacts (default: .symbotree/closed-loop-sandbox)
        #[arg(long)]
        sandbox_dir: Option<PathBuf>,
        /// Branch name prefix for heal PRs
        #[arg(long, default_value = "autonomy/heal")]
        branch_prefix: String,
        /// Persist promote-status JSON for MCP list_promote_status
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        persist_status: bool,
        /// Fail when the AUTONOMY-1506 DoD is not met
        #[arg(long, default_value_t = false)]
        require_dod: bool,
    },
    /// AUTONOMY-1505 surgical self-heal / optimize loop (ENGINE→Z3/BMC→DECODER
    /// under Shadow Graph; DECODER-504 rollback on Stage-4 deny).
    SelfHeal {
        /// Repository root (defaults to the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Durable AUTONOMY-1504 heal-queue JSON path
        #[arg(long)]
        queue: Option<PathBuf>,
        /// Build the AUTONOMY-1505 DoD queue (poisoned bug + micro-opt + known bug)
        #[arg(long, default_value_t = false)]
        demo: bool,
        /// Process only this heal item id
        #[arg(long)]
        item_id: Option<String>,
        /// Filter by classification
        #[arg(long, value_enum)]
        classification: Option<HealClassCli>,
        /// Filter by owning component
        #[arg(long)]
        component: Option<String>,
        /// Maximum items to process (0 = all)
        #[arg(long, default_value_t = 0)]
        max_items: usize,
        /// Keep surgery inside Shadow Graph only (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        shadow_only: bool,
        /// Run ENGINE Z3/BMC gatekeeping before decoder admission (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        smt_gate: bool,
        /// Enable BMC localization inside gatekeeping (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        bmc: bool,
        /// Force Stage-4 deny to exercise DECODER-504 O(1) rollback
        #[arg(long, default_value_t = false)]
        force_stage4_deny: bool,
        /// Artifact directory for healed/optimized source (not main tree)
        #[arg(long)]
        artifact_dir: Option<PathBuf>,
        /// Persist queue item status updates after the loop
        #[arg(long, default_value_t = false)]
        persist_queue: bool,
        /// Fail when the AUTONOMY-1505 DoD is not met
        #[arg(long, default_value_t = false)]
        require_dod: bool,
    },
    /// AUTONOMY-1504 durable self-heal queue: aggregate soak/CI/SAST/
    /// ring-buffer/test bugs & regressions (queryable via MCP/API).
    HealQueue {
        /// Repository root (defaults to the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Durable queue JSON path (default: .symbotree/heal-queue.json)
        #[arg(long)]
        queue: Option<PathBuf>,
        /// Inject the known-bug fixture as a heal candidate
        #[arg(long, default_value_t = false)]
        inject_bug: bool,
        /// AUTONOMY-1501 soak summary.json to ingest
        #[arg(long)]
        soak_summary: Option<PathBuf>,
        /// CI flake / failure report JSON
        #[arg(long)]
        ci_report: Option<PathBuf>,
        /// SAST SARIF or findings JSON
        #[arg(long)]
        sast: Option<PathBuf>,
        /// INSTRUMENT-604 telemetry JSON / JSONL
        #[arg(long)]
        telemetry: Option<PathBuf>,
        /// Failing-test report JSON
        #[arg(long)]
        test_report: Option<PathBuf>,
        /// Ingest the samples/heal-queue synthetic failure suite
        #[arg(long, default_value_t = false)]
        ingest_samples: bool,
        /// List the durable queue without ingesting (still writes nothing new)
        #[arg(long, default_value_t = false)]
        list_only: bool,
        /// Persist queue mutations (default: true)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        persist: bool,
        /// Fail when the AUTONOMY-1504 DoD is not met
        #[arg(long, default_value_t = false)]
        require_dod: bool,
    },
    /// Show platform / toolchain status
    Doctor,
}

#[derive(Debug, Clone, ValueEnum)]
enum IntentBackendCli {
    Mock,
    Local,
    Cloud,
}

impl From<&IntentBackendCli> for BackendKind {
    fn from(value: &IntentBackendCli) -> Self {
        match value {
            IntentBackendCli::Mock => BackendKind::Mock,
            IntentBackendCli::Local => BackendKind::Local,
            IntentBackendCli::Cloud => BackendKind::Cloud,
        }
    }
}

#[derive(Debug, Clone, ValueEnum)]
enum HealClassCli {
    BugFix,
    PerformanceOptimize,
    ArchitecturalDebt,
}

impl From<HealClassCli> for HealClass {
    fn from(value: HealClassCli) -> Self {
        match value {
            HealClassCli::BugFix => HealClass::BugFix,
            HealClassCli::PerformanceOptimize => HealClass::PerformanceOptimize,
            HealClassCli::ArchitecturalDebt => HealClass::ArchitecturalDebt,
        }
    }
}

/// OBS-1301 logging / OpenTelemetry bootstrap.
///
/// - `SYMBOTREE_LOG=json` → structured JSON span events on stderr (µs timing)
/// - `SYMBOTREE_LOG=trace` → TRACE filter + JSON spans; when
///   `SYMBOTREE_OTLP_ENDPOINT` / `OTEL_EXPORTER_OTLP_ENDPOINT` is set, also
///   export to Jaeger/OTLP via `tracing-opentelemetry`
/// - otherwise → human-readable fmt on stderr (EnvFilter from SYMBOTREE_LOG
///   when valid, else `info`)
fn init_tracing() {
    let raw = std::env::var("SYMBOTREE_LOG").unwrap_or_default();
    let raw_lower = raw.to_ascii_lowercase();
    let mode_json = raw_lower == "json" || raw_lower.split(',').any(|p| p.trim() == "json");
    let mode_trace = raw_lower == "trace" || raw_lower.split(',').any(|p| p.trim() == "trace");
    let use_json = mode_json || mode_trace;

    let filter = if raw_lower == "json" {
        // Bare `json` is not a valid EnvFilter directive.
        EnvFilter::new("info")
    } else {
        EnvFilter::try_from_env("SYMBOTREE_LOG")
            .or_else(|_| EnvFilter::try_new(if mode_trace { "trace" } else { "info" }))
            .unwrap_or_else(|_| EnvFilter::new("info"))
    };

    let otel_tracer = if mode_trace {
        install_otlp_tracer()
    } else {
        None
    };

    // Spans go to stderr so CLI `--format json` stdout stays a pure contract.
    if use_json {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .json()
            .with_writer(std::io::stderr)
            .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
            .with_target(false)
            .with_current_span(true)
            .with_span_list(true);
        if let Some(tracer) = otel_tracer {
            tracing_subscriber::registry()
                .with(filter)
                .with(fmt_layer)
                .with(tracing_opentelemetry::layer().with_tracer(tracer))
                .init();
        } else {
            tracing_subscriber::registry()
                .with(filter)
                .with(fmt_layer)
                .init();
        }
    } else {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_span_events(FmtSpan::CLOSE)
            .with_target(false);
        if let Some(tracer) = otel_tracer {
            tracing_subscriber::registry()
                .with(filter)
                .with(fmt_layer)
                .with(tracing_opentelemetry::layer().with_tracer(tracer))
                .init();
        } else {
            tracing_subscriber::registry()
                .with(filter)
                .with(fmt_layer)
                .init();
        }
    }
}

/// Build an OpenTelemetry tracer when an OTLP endpoint is configured.
///
/// Endpoint resolution (first match wins):
/// `SYMBOTREE_OTLP_ENDPOINT`, then `OTEL_EXPORTER_OTLP_ENDPOINT`.
fn install_otlp_tracer() -> Option<SdkTracer> {
    let endpoint = std::env::var("SYMBOTREE_OTLP_ENDPOINT")
        .or_else(|_| std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT"))
        .ok()?;

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()
        .ok()?;

    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter)
        .build();
    let tracer = provider.tracer("symbotree");
    let _ = OTEL_PROVIDER.set(provider);
    Some(tracer)
}

fn shutdown_tracing() {
    if let Some(provider) = OTEL_PROVIDER.get() {
        let _ = provider.shutdown();
    }
}

fn command_name(command: &Commands) -> &'static str {
    match command {
        Commands::Parse { .. } => "parse",
        Commands::ParseBatch { .. } => "parse-batch",
        Commands::Hash { .. } => "hash",
        Commands::Diff { .. } => "diff",
        Commands::Scan { .. } => "scan",
        Commands::SupplyAudit { .. } => "supply-audit",
        Commands::VulnPatch { .. } => "vuln-patch",
        Commands::Translate { .. } => "translate",
        Commands::GenerateModule { .. } => "generate-module",
        Commands::Mask { .. } => "mask",
        Commands::Asg { .. } => "asg",
        Commands::Stream { .. } => "stream",
        Commands::Intent { .. } => "intent",
        Commands::Decode { .. } => "decode",
        Commands::Patch { .. } => "patch",
        Commands::HostParse { .. } => "host-parse",
        Commands::SelfOptimize { .. } => "self-optimize",
        Commands::SelfHost { .. } => "self-host",
        Commands::ArchitectInventory { .. } => "architect-inventory",
        Commands::HealQueue { .. } => "heal-queue",
        Commands::SelfHeal { .. } => "self-heal",
        Commands::ClosedLoop { .. } => "closed-loop",
        Commands::Doctor => "doctor",
    }
}

fn cache_path(cli: &Cli) -> PathBuf {
    cli.cache
        .clone()
        .unwrap_or_else(|| PathBuf::from(".symbotree/cache.db"))
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating cache directory {}", parent.display()))?;
    }
    Ok(())
}

fn decoded_output_path(input: &str) -> PathBuf {
    let path = PathBuf::from(input);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("decoded");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("out");
    path.with_file_name(format!("{stem}.decoded.{ext}"))
}

fn vault_path(cli: &Cli) -> PathBuf {
    cli.vault.clone().unwrap_or_else(|| {
        cache_path(cli)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("secrets.vault")
    })
}

/// Open the vault unless the caller opted out. Opening is cheap and creates
/// nothing on disk until a secret is recorded.
fn open_vault(cli: &Cli) -> Result<Option<SecretVault>> {
    if cli.no_vault {
        return Ok(None);
    }
    let path = vault_path(cli);
    let vault = SecretVault::open(&path)
        .with_context(|| format!("opening secret vault {}", path.display()))?;
    Ok(Some(vault))
}

/// Read `path`, mask it at the parser boundary and record whatever was
/// masked, returning the masked buffer.
fn read_masked(path: &Path, vault: Option<&mut SecretVault>) -> Result<MaskedSource> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("reading source file {}", path.display()))?;
    match vault {
        Some(vault) => vault
            .mask_and_record(&source)
            .with_context(|| format!("recording masked credentials for {}", path.display())),
        None => Ok(mask_source(&source)),
    }
}

/// Parse a file the zero-trust way: mask first, record, then hand the masked
/// buffer to Tree-sitter.
fn parse_masked_file(path: &Path, vault: Option<&mut SecretVault>) -> Result<ParseResult> {
    let display = path.to_str().unwrap_or_default();
    let language = Language::from_path(display);
    anyhow::ensure!(
        !matches!(language, Language::Unknown),
        "unsupported language for path: {display}"
    );
    let masked = read_masked(path, vault)?;
    parse_masked_source(display, masked, language)
}

/// Seed the SQLite cache with a baseline revision of `scan_path` so the
/// subsequent differential scan isolates only PR deltas (CI-1003).
fn seed_baseline_parse(cache: &mut AstCache, baseline_dir: &Path, scan_path: &str) -> Result<bool> {
    let baseline_file = baseline_dir.join(scan_path);
    if !baseline_file.is_file() {
        // Also try the basename when the workflow stages flat baseline files.
        let alt = baseline_dir.join(
            Path::new(scan_path)
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new(scan_path)),
        );
        if !alt.is_file() {
            return Ok(false);
        }
        return seed_baseline_file(cache, &alt, scan_path);
    }
    seed_baseline_file(cache, &baseline_file, scan_path)
}

fn seed_baseline_file(cache: &mut AstCache, baseline_file: &Path, scan_path: &str) -> Result<bool> {
    let language = Language::from_path(scan_path);
    anyhow::ensure!(
        !matches!(language, Language::Unknown),
        "unsupported language for baseline path: {scan_path}"
    );
    let source = std::fs::read_to_string(baseline_file).with_context(|| {
        format!(
            "reading baseline file {} for cache key {scan_path}",
            baseline_file.display()
        )
    })?;
    let parsed = parse_source(scan_path, &source, language)?;
    cache.upsert_parse(&parsed)?;
    Ok(true)
}

/// SECURITY-802: scan SAST findings → structural SurgeryIntents → local decode.
#[allow(clippy::too_many_arguments)]
fn run_vuln_patch(
    cli: &Cli,
    files: &[PathBuf],
    compile: bool,
    write: bool,
    smt_gate: bool,
    threshold_percentile: f64,
    threads: Option<usize>,
) -> Result<()> {
    let config = match threads {
        Some(n) => WorkerPoolConfig::with_threads(n),
        None => WorkerPoolConfig::from_env(),
    };
    let pool =
        ParserWorkerPool::new(config).context("failed to initialize the CPU parse worker pool")?;
    let paths: Vec<String> = files
        .iter()
        .map(|f| f.to_str().unwrap_or_default().to_string())
        .collect();
    let parsed_batch = pool.parse_files_blocking(paths.clone());

    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

    let mut results = Vec::new();
    let mut failures = 0usize;
    let mut surgery_failures = 0usize;
    let mut total_findings = 0usize;
    let mut total_patched = 0usize;

    for (path, result) in paths.iter().zip(parsed_batch) {
        match result {
            Ok(parsed) => {
                let source = std::fs::read_to_string(path)
                    .with_context(|| format!("reading source file {path}"))?;
                cache.upsert_parse(&parsed)?;

                let plan = plan_remediations(&parsed, &source);
                total_findings += plan.findings_before.len();
                if plan.intents.is_empty() {
                    results.push(serde_json::json!({
                        "path": path,
                        "ok": true,
                        "findings_before": plan.findings_before.len(),
                        "patched": 0,
                        "intents": [],
                        "llm_syntax_bypassed": true,
                        "cleared": true,
                        "message": "no patchable vulnerabilities",
                    }));
                    continue;
                }

                let intents = plan.intents.clone();
                let mut gatekeeping = None;
                if smt_gate {
                    let stream_options = StreamOptions::default();
                    let rank_options = RankOptions {
                        threshold_percentile: Some(threshold_percentile),
                        ..RankOptions::default()
                    };
                    let ranked = serialize_ranked_cached(
                        &cache,
                        path,
                        Some(source.as_str()),
                        stream_options,
                        rank_options,
                    )?;
                    let mut engine = NeuralEngine::new(EngineOptions {
                        smt_gate: true,
                        ..EngineOptions::default()
                    });
                    let report = engine.route_intents(&ranked, &[])?;
                    match report.gatekeeping {
                        Some(gate)
                            if gate.verdict == GateVerdict::Approved && gate.decoder_admitted =>
                        {
                            // Keep SECURITY-802 remediation intents (SAST-driven);
                            // SMT only admits the batch — never substitute LLM syntax.
                            gatekeeping = Some(gate);
                        }
                        Some(gate) => {
                            surgery_failures += 1;
                            let mut rollback_value = None;
                            if is_stage4_deny(&gate) {
                                let rollback_req = DecodeRequest {
                                    path: path.clone(),
                                    language: parsed.language,
                                    source: source.clone(),
                                    intents: intents.clone(),
                                    require_smt_admission: false,
                                };
                                if let Ok(decoded) = decode_with_rollback(
                                    &mut cache,
                                    &rollback_req,
                                    Some(&gate),
                                    Some(Path::new(path)),
                                    false,
                                    false,
                                ) {
                                    if let Some(rb) = decoded.rollback {
                                        rollback_value =
                                            Some(serde_json::to_value(rb).unwrap_or_default());
                                    }
                                }
                            }
                            let mut payload = serde_json::json!({
                                "path": path,
                                "ok": false,
                                "decoder_admitted": false,
                                "findings_before": plan.findings_before.len(),
                                "gatekeeping": gate,
                            });
                            if let Some(rb) = rollback_value {
                                payload["rollback"] = rb;
                            }
                            results.push(payload);
                            continue;
                        }
                        None => {
                            surgery_failures += 1;
                            results.push(serde_json::json!({
                                "path": path,
                                "ok": false,
                                "error": "SMT gate enabled but no gatekeeping report",
                            }));
                            continue;
                        }
                    }
                }

                if let Err(err) = localize_intents(&cache, path, &intents) {
                    surgery_failures += 1;
                    results.push(serde_json::json!({
                        "path": path,
                        "ok": false,
                        "error": err.to_string(),
                        "findings_before": plan.findings_before.len(),
                    }));
                    continue;
                }

                let compiler = if compile {
                    NativeCompiler::from_path(path)
                } else {
                    None
                };
                let request = DecodeRequest {
                    path: path.clone(),
                    language: parsed.language,
                    source: source.clone(),
                    intents: intents.clone(),
                    require_smt_admission: smt_gate,
                };
                let decoded = if write {
                    decode_with_rollback(
                        &mut cache,
                        &request,
                        gatekeeping.as_ref(),
                        None,
                        false,
                        false,
                    )
                    .and_then(|mut report| {
                        if let Some(kind) = compiler {
                            let c = symbotree_decoder::compile_native(
                                kind,
                                &request.path,
                                &report.modified_source,
                            )
                            .map_err(|err| {
                                symbotree_decoder::SurgeryError::CompileFailed {
                                    detail: err.to_string(),
                                }
                            })?;
                            if !c.success {
                                return Err(symbotree_decoder::SurgeryError::CompileFailed {
                                    detail: format!(
                                        "native {} failed (status={:?}): {}",
                                        c.compiler.as_str(),
                                        c.status_code,
                                        c.stderr
                                    ),
                                });
                            }
                            report.compile = Some(c);
                        }
                        Ok(report)
                    })
                } else {
                    decode_locally(&request, gatekeeping.as_ref(), compiler)
                };

                match decoded {
                    Ok(decoded) => {
                        if write {
                            let out = decoded_output_path(path);
                            std::fs::write(&out, &decoded.modified_source)
                                .with_context(|| format!("writing {}", out.display()))?;
                        }
                        let reparsed =
                            parse_source(path, &decoded.modified_source, parsed.language)
                                .with_context(|| format!("re-parse after vuln-patch {path}"))?;
                        let cleared =
                            vulnerability_scan_cleared(&reparsed, &decoded.modified_source);
                        total_patched += decoded.replaced + decoded.excised + decoded.injected;
                        let mut value = serde_json::to_value(&decoded)?;
                        if let Some(obj) = value.as_object_mut() {
                            obj.insert(
                                "findings_before".into(),
                                serde_json::json!(plan.findings_before.len()),
                            );
                            obj.insert(
                                "remediation_kinds".into(),
                                serde_json::json!(plan
                                    .plans
                                    .iter()
                                    .map(|p| &p.replacement_kind)
                                    .collect::<Vec<_>>()),
                            );
                            obj.insert("cleared".into(), serde_json::json!(cleared));
                            obj.insert("llm_syntax_bypassed".into(), serde_json::json!(true));
                            obj.insert(
                                "intents".into(),
                                serde_json::to_value(&intents).unwrap_or_default(),
                            );
                        }
                        if !cleared || !decoded.fidelity.outside_identical {
                            surgery_failures += 1;
                            if let Some(obj) = value.as_object_mut() {
                                obj.insert("ok".into(), serde_json::json!(false));
                            }
                        }
                        results.push(value);
                    }
                    Err(err) => {
                        surgery_failures += 1;
                        results.push(serde_json::json!({
                            "path": path,
                            "ok": false,
                            "error": err.to_string(),
                            "findings_before": plan.findings_before.len(),
                        }));
                    }
                }
            }
            Err(err) => {
                failures += 1;
                tracing::error!(path = %path, error = %err, "vuln-patch parse failed");
            }
        }
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "files": paths.len(),
                "failed": failures,
                "surgery_failed": surgery_failures,
                "findings_before": total_findings,
                "patched_ops": total_patched,
                "smt_gate": smt_gate,
                "compile": compile,
                "llm_syntax_bypassed": true,
                "results": results,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "vuln-patch {} files (findings_before={total_findings}, patched_ops={total_patched}, surgery_failed={surgery_failures})",
                paths.len()
            );
            for result in &results {
                if let Some(path) = result.get("path").and_then(|v| v.as_str()) {
                    println!("# {path}");
                }
                if let Some(cleared) = result.get("cleared") {
                    println!("  cleared={cleared}");
                }
                if let Some(err) = result.get("error").and_then(|v| v.as_str()) {
                    println!("  error={err}");
                }
            }
        }
    }

    if failures != 0 || surgery_failures != 0 {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

struct GenerateModuleArgs<'a> {
    files: &'a [PathBuf],
    cache_write: bool,
    write: bool,
    benchmark: bool,
    binary_dir: Option<PathBuf>,
    smt_gate: bool,
    inject_risk_bypass: bool,
    latency_profile: bool,
}

struct HostParseArgs {
    root: Option<PathBuf>,
    cache_write: bool,
    parity: bool,
    threads: Option<usize>,
}

struct ArchitectInventoryArgs {
    root: Option<PathBuf>,
    cache_write: bool,
    threads: Option<usize>,
    require_dod: bool,
}

struct HealQueueArgs {
    root: Option<PathBuf>,
    queue: Option<PathBuf>,
    inject_bug: bool,
    soak_summary: Option<PathBuf>,
    ci_report: Option<PathBuf>,
    sast: Option<PathBuf>,
    telemetry: Option<PathBuf>,
    test_report: Option<PathBuf>,
    ingest_samples: bool,
    list_only: bool,
    persist: bool,
    require_dod: bool,
}

struct SelfHealArgs {
    root: Option<PathBuf>,
    queue: Option<PathBuf>,
    demo: bool,
    item_id: Option<String>,
    classification: Option<HealClassCli>,
    component: Option<String>,
    max_items: usize,
    shadow_only: bool,
    smt_gate: bool,
    bmc: bool,
    force_stage4_deny: bool,
    artifact_dir: Option<PathBuf>,
    persist_queue: bool,
    require_dod: bool,
}

struct ClosedLoopArgs {
    root: Option<PathBuf>,
    queue: Option<PathBuf>,
    demo: bool,
    dry_run: bool,
    apply: bool,
    skip_heal: bool,
    force_regression: bool,
    overseer_hooks: bool,
    artifact_dir: Option<PathBuf>,
    sandbox_dir: Option<PathBuf>,
    branch_prefix: String,
    persist_status: bool,
    require_dod: bool,
}

struct SelfOptimizeArgs {
    path: Option<PathBuf>,
    inject_inefficient_sort: bool,
    cache_write: bool,
    bench_n: usize,
    bench_iters: usize,
    binary_dir: Option<PathBuf>,
}

struct SelfHostArgs {
    path: Option<PathBuf>,
    inject_fixture: bool,
    cache_write: bool,
    multipass_edits: usize,
    binary_dir: Option<PathBuf>,
    exec_replace: bool,
}

/// BOOTSTRAP-703: Stage 3 full self-hosting execution.
fn run_self_host_cmd(cli: &Cli, args: SelfHostArgs) -> Result<()> {
    let SelfHostArgs {
        path,
        inject_fixture,
        cache_write,
        multipass_edits,
        binary_dir,
        exec_replace,
    } = args;
    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().context("cache path is not UTF-8")?)?;

    let options = SelfHostOptions {
        cache_write,
        binary_dir,
        multipass_edits,
        exec_replace,
        ..SelfHostOptions::default()
    };

    let report = if inject_fixture {
        let source = inject_self_host_fixture();
        let logical = path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "samples/bootstrap/injected_self_host.cpp".into());
        run_self_host(&mut cache, &source, &logical, &options)?
    } else {
        let fixture =
            path.unwrap_or_else(|| PathBuf::from("samples/bootstrap/self_host_multipass.cpp"));
        let fixture = if fixture.is_absolute() {
            fixture
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(fixture)
        };
        run_self_host_file(&mut cache, &fixture, &options)?
    };

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "self-host",
                "cache": db.display().to_string(),
                "report": report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "self-host modules={} hot_swaps={} multipass={} host_independent={} \
                 deterministic={} zero_degradation={} accuracy={} ok={}",
                report.modules.len(),
                report.hot_swaps.len(),
                report.multipass.len(),
                report.host_independent,
                report.deterministic_match,
                report.zero_degradation,
                report.parsing_accuracy_ok,
                report.ok
            );
            println!("  {}", report.detail);
        }
    }

    assert_self_host_dod(&report).with_context(|| report.detail.clone())?;
    if !report.ok {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// BOOTSTRAP-702: PGO / Pareto / Shadow Graph self-optimization loop.
fn run_self_optimize_cmd(cli: &Cli, args: SelfOptimizeArgs) -> Result<()> {
    let SelfOptimizeArgs {
        path,
        inject_inefficient_sort,
        cache_write,
        bench_n,
        bench_iters,
        binary_dir,
    } = args;
    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().context("cache path is not UTF-8")?)?;

    let options = SelfOptimizeOptions {
        cache_write,
        bench_n,
        bench_iters,
        binary_dir,
        ..SelfOptimizeOptions::default()
    };

    let report = if inject_inefficient_sort {
        let source = inject_inefficient_sorting_loop();
        let logical = path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "samples/bootstrap/injected_sort.cpp".into());
        run_self_optimize(&mut cache, &logical, &source, &options)?
    } else {
        let fixture =
            path.unwrap_or_else(|| PathBuf::from("samples/bootstrap/inefficient_sort_parser.cpp"));
        let fixture = if fixture.is_absolute() {
            fixture
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(fixture)
        };
        run_self_optimize_file(&mut cache, &fixture, &options)?
    };

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "self-optimize",
                "cache": db.display().to_string(),
                "report": report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "self-optimize path={} bottleneck={} rewritten={} improvement={:.1}% \
                 halted_on_hash_match={} ok={}",
                report.path,
                report.bottleneck_detected,
                report.rewritten,
                report.improvement_pct,
                report.halted_on_hash_match,
                report.ok
            );
            println!("  {}", report.detail);
        }
    }

    assert_self_optimize_dod(&report).with_context(|| report.detail.clone())?;
    if !report.ok {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// AUTONOMY-1506: Cursor-driven closed-loop analyze→queue→heal→verify→promote.
fn run_closed_loop_cmd(cli: &Cli, args: ClosedLoopArgs) -> Result<()> {
    let ClosedLoopArgs {
        root,
        queue,
        demo,
        dry_run,
        apply,
        skip_heal,
        force_regression,
        overseer_hooks,
        artifact_dir,
        sandbox_dir,
        branch_prefix,
        persist_status,
        require_dod,
    } = args;

    let repo_root = root
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let queue_path = queue.unwrap_or_else(|| default_queue_path(&repo_root));
    let artifact_dir =
        artifact_dir.unwrap_or_else(|| repo_root.join(DEFAULT_SELF_HEAL_ARTIFACT_DIR));
    let sandbox_dir = sandbox_dir.unwrap_or_else(|| repo_root.join(DEFAULT_SANDBOX_DIR));

    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().context("cache path is not UTF-8")?)?;

    let options = ClosedLoopOptions {
        // Apply wins over dry-run when both are set.
        dry_run: if apply { false } else { dry_run },
        apply,
        demo,
        queue: Some(queue_path),
        artifact_dir: Some(artifact_dir),
        sandbox_dir: Some(sandbox_dir),
        branch_prefix,
        skip_heal,
        force_regression,
        overseer_hooks,
        persist_status,
        ..ClosedLoopOptions::default()
    };

    let report = run_closed_loop(&repo_root, &mut cache, &options)?;
    if require_dod {
        assert_closed_loop_dod(&report).with_context(|| report.detail.clone())?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "closed-loop",
                "report": report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "closed-loop mode={} ok={} rolled_back={} main_untouched={} \
                 force_push_main={} branch={} pr_artifact={:?} detail={}",
                report.mode,
                report.ok,
                report.rolled_back,
                report.main_untouched,
                report.force_push_main,
                report.plan.branch,
                report.pr_artifact_path,
                report.detail
            );
        }
    }
    if !report.ok {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// AUTONOMY-1505: ENGINE→Z3/BMC→DECODER surgical self-heal / optimize loop.
fn run_self_heal_cmd(cli: &Cli, args: SelfHealArgs) -> Result<()> {
    let SelfHealArgs {
        root,
        queue,
        demo,
        item_id,
        classification,
        component,
        max_items,
        shadow_only,
        smt_gate,
        bmc,
        force_stage4_deny,
        artifact_dir,
        persist_queue,
        require_dod,
    } = args;
    let repo_root = root
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let queue_path = queue.unwrap_or_else(|| default_queue_path(&repo_root));
    let artifact_dir =
        artifact_dir.unwrap_or_else(|| repo_root.join(DEFAULT_SELF_HEAL_ARTIFACT_DIR));

    if demo || require_dod || !queue_path.exists() {
        build_self_heal_dod_queue(&repo_root, &queue_path)?;
    }

    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().context("cache path is not UTF-8")?)?;

    let options = SelfHealOptions {
        shadow_only,
        commit_durable: false,
        commit_cache: false,
        smt_gate,
        bmc,
        max_items,
        item_id,
        classification: classification.map(HealClass::from),
        component,
        artifact_dir: Some(artifact_dir.clone()),
        force_stage4_deny,
        persist_queue,
    };

    let report = run_self_heal_queue(&repo_root, &queue_path, &mut cache, &options)?;

    if require_dod && !force_stage4_deny {
        assert_self_heal_dod(&report).with_context(|| report.detail.clone())?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "self-heal",
                "queue_path": queue_path.display().to_string(),
                "artifact_dir": artifact_dir.display().to_string(),
                "report": report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "self-heal items={} healed={} optimized={} rolled_back={} noop_halt={} \
                 durable_main_untouched={} shadow_only={} ok={} detail={}",
                report.item_count,
                report.healed,
                report.optimized,
                report.rolled_back,
                report.noop_halt,
                report.durable_main_untouched,
                report.shadow_only,
                report.ok,
                report.detail
            );
            for item in &report.items {
                println!(
                    "  - [{}] {} status={} healed={} optimized={} rollback={} path={}",
                    item.classification.as_str(),
                    item.item_id,
                    item.status,
                    item.healed,
                    item.optimized,
                    item.rollback.is_some(),
                    item.path.as_deref().unwrap_or("-"),
                );
            }
        }
    }

    if !report.ok && require_dod && !force_stage4_deny {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// AUTONOMY-1504: durable self-heal queue ingest / list.
fn run_heal_queue(cli: &Cli, args: HealQueueArgs) -> Result<()> {
    let HealQueueArgs {
        root,
        queue,
        inject_bug,
        soak_summary,
        ci_report,
        sast,
        telemetry,
        test_report,
        ingest_samples,
        list_only,
        persist,
        require_dod,
    } = args;
    let repo_root = root
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let queue_path = queue.unwrap_or_else(|| default_queue_path(&repo_root));

    let heal_queue = if list_only {
        load_heal_queue(&queue_path)?
    } else {
        let samples = repo_root.join("samples/heal-queue");
        let paths = HealIngestPaths {
            soak_summary: soak_summary
                .or_else(|| ingest_samples.then(|| samples.join("soak_failure_summary.json"))),
            ci_report: ci_report
                .or_else(|| ingest_samples.then(|| samples.join("ci_flake_report.json"))),
            sast_doc: sast.or_else(|| ingest_samples.then(|| samples.join("sast_findings.json"))),
            telemetry: telemetry
                .or_else(|| ingest_samples.then(|| samples.join("telemetry_anomalies.jsonl"))),
            test_report: test_report
                .or_else(|| ingest_samples.then(|| samples.join("failing_tests.json"))),
        };
        let inject = inject_bug || ingest_samples || require_dod;
        run_heal_queue_ingest(
            &repo_root,
            &queue_path,
            &paths,
            inject,
            &HealQueueOptions { persist },
        )?
    };

    if require_dod {
        assert_heal_queue_dod(&heal_queue).with_context(|| heal_queue.detail.clone())?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "heal-queue",
                "queue_path": queue_path.display().to_string(),
                "queue": heal_queue,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "heal-queue path={} items={} rejected_noise={} ok={} detail={}",
                queue_path.display(),
                heal_queue.items.len(),
                heal_queue.rejected_noise,
                heal_queue.ok,
                heal_queue.detail
            );
            for item in &heal_queue.items {
                println!(
                    "  - [{}] {} component={} class={} path={} repro_steps={}",
                    item.source.as_str(),
                    item.title,
                    item.component,
                    item.classification.as_str(),
                    item.path.as_deref().unwrap_or("-"),
                    item.reproduction.len()
                );
            }
        }
    }
    Ok(())
}

fn run_architect_inventory(cli: &Cli, args: ArchitectInventoryArgs) -> Result<()> {
    let ArchitectInventoryArgs {
        root,
        cache_write,
        threads,
        require_dod,
    } = args;
    let repo_root = root
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().context("cache path is not UTF-8")?)?;

    let options = ArchitectInventoryOptions {
        threads,
        cache_write,
        ..ArchitectInventoryOptions::default()
    };
    let inventory = build_architect_inventory(&repo_root, &mut cache, &options)?;
    if require_dod {
        assert_architect_inventory_dod(&inventory).with_context(|| inventory.detail.clone())?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "architect-inventory",
                "cache": db.display().to_string(),
                "inventory": inventory,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "architect-inventory root={} components={} findings={} missing={} \
                 host_parse_files={} host_parse_mapped={} ok={}",
                inventory.root,
                inventory.components.len(),
                inventory.findings.len(),
                inventory.missing_crates.len(),
                inventory.host_parse_files,
                inventory.host_parse_mapped,
                inventory.ok
            );
            for component in &inventory.components {
                println!(
                    "  {} present={} entrypoint={} mapped={} root_h_node={}",
                    component.component,
                    component.present,
                    component.entrypoint.as_deref().unwrap_or("-"),
                    component.mapped_entities,
                    component.root_h_node.as_deref().unwrap_or("-")
                );
            }
        }
    }
    if require_dod && !inventory.ok {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

fn run_host_parse(cli: &Cli, args: HostParseArgs) -> Result<()> {
    let HostParseArgs {
        root,
        cache_write,
        parity,
        threads,
    } = args;
    let repo_root = root
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let db = cache_path(cli);
    ensure_parent(&db)?;

    let options = HostParseOptions {
        threads,
        cache_write,
        require_error_free: true,
        require_parity: parity,
        ..HostParseOptions::default()
    };

    let report = host_parse_repo(&repo_root, &db, &options)?;
    if parity {
        assert_host_parity(&report).with_context(|| report.detail.clone())?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "command": "host-parse",
                "cache": db.display().to_string(),
                "parity": parity,
                "cache_write": cache_write,
                "report": report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "host-parse root={} files={}/{} ast_nodes={} functions={} memory_pointers={} \
                 raw_lines={} ast_lines={} raw_functions={} ast_functions={} \
                 error_free={} parity_ok={} ok={}",
                report.root,
                report.files_parsed,
                report.files_discovered,
                report.total_ast_nodes,
                report.functions_mapped,
                report.memory_pointers_mapped,
                report.total_raw_lines,
                report.total_ast_lines,
                report.total_raw_functions,
                report.total_ast_functions,
                report.error_free,
                report.parity_ok,
                report.ok
            );
            println!("  {}", report.detail);
        }
    }

    if !report.ok {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// QUANT-902/903/904: Decoder-emitted low-latency C++ execution modules with
/// optional Z3 structural risk gatekeeping and bpftime latency profiling.
fn run_generate_module(cli: &Cli, args: GenerateModuleArgs<'_>) -> Result<()> {
    let GenerateModuleArgs {
        files,
        cache_write,
        write,
        benchmark,
        binary_dir,
        smt_gate,
        inject_risk_bypass,
        latency_profile,
    } = args;
    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

    let mut results = Vec::new();
    let mut failures = 0usize;
    let mut smt_rejected = 0usize;
    // Latency profiling needs risk_check / order_execute AST nodes; enable
    // the QUANT-903 scaffold path when profiling without an explicit gate.
    let smt_gate = smt_gate || inject_risk_bypass || latency_profile;

    for file in files {
        let path = file.to_str().unwrap_or_default().to_string();
        if !path.ends_with(".py") {
            failures += 1;
            results.push(serde_json::json!({
                "path": path,
                "ok": false,
                "error": "QUANT-902 generate-module expects a Python (.py) research script",
            }));
            continue;
        }
        let source = match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(err) => {
                failures += 1;
                results.push(serde_json::json!({
                    "path": path,
                    "ok": false,
                    "error": format!("read failed: {err}"),
                }));
                continue;
            }
        };

        let translate_options = TranslateOptions {
            cache_write,
            validate_math: false,
            cpp_path: None,
        };
        let module_options = ModuleOptions {
            cache_write,
            benchmark: benchmark && !inject_risk_bypass,
            binary_dir: binary_dir.clone(),
            smt_gate,
            inject_risk_bypass,
            latency_profile: latency_profile && !inject_risk_bypass,
            ..ModuleOptions::default()
        };

        match generate_execution_module_from_python(
            &path,
            &source,
            &mut cache,
            &translate_options,
            &module_options,
        ) {
            Ok(report) => {
                if write && !report.module_blocked {
                    let out = PathBuf::from(&report.module_path);
                    if let Some(parent) = out.parent() {
                        std::fs::create_dir_all(parent).ok();
                    }
                    std::fs::write(&out, &report.module_source)
                        .with_context(|| format!("writing {}", out.display()))?;
                }
                if report.module_blocked
                    || report
                        .risk_gate
                        .as_ref()
                        .is_some_and(|g| !g.module_admitted)
                {
                    smt_rejected += 1;
                } else if !report.ok {
                    failures += 1;
                }
                results.push(serde_json::to_value(&report)?);
            }
            Err(err) => {
                failures += 1;
                tracing::error!(path = %path, error = %err, "generate-module failed");
                results.push(serde_json::json!({
                    "path": path,
                    "ok": false,
                    "error": err.to_string(),
                }));
            }
        }
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "files": files.len(),
                "failed": failures,
                "smt_rejected": smt_rejected,
                "cache_write": cache_write,
                "benchmark": benchmark,
                "smt_gate": smt_gate,
                "inject_risk_bypass": inject_risk_bypass,
                "latency_profile": latency_profile,
                "results": results,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "generate-module {} files (failed={failures}, smt_rejected={smt_rejected}, \
                 benchmark={benchmark}, smt_gate={smt_gate}, latency_profile={latency_profile})",
                files.len()
            );
            for result in &results {
                if let Some(path) = result.get("py_path").and_then(|v| v.as_str()) {
                    println!("# {path}");
                } else if let Some(path) = result.get("path").and_then(|v| v.as_str()) {
                    println!("# {path}");
                }
                if let Some(module) = result.get("module_path").and_then(|v| v.as_str()) {
                    println!("  module={module}");
                }
                if let Some(bin) = result.get("binary_path").and_then(|v| v.as_str()) {
                    println!("  binary={bin}");
                }
                if let Some(bench) = result.get("bench") {
                    if let Some(speedup) = bench.get("speedup").and_then(|v| v.as_f64()) {
                        println!("  speedup={speedup:.2}x");
                    }
                }
                if let Some(gate) = result.get("risk_gate") {
                    if let Some(verdict) = gate
                        .get("gatekeeping")
                        .and_then(|g| g.get("verdict"))
                        .and_then(|v| v.as_str())
                    {
                        println!("  risk_gate={verdict}");
                    }
                }
                if let Some(profile) = result.get("latency_profile") {
                    if let Some(median) = profile
                        .get("signal_to_order_median_ns")
                        .and_then(|v| v.as_u64())
                    {
                        println!("  latency_profile signal→order_median_ns={median}");
                    }
                }
                if let Some(err) = result.get("error").and_then(|v| v.as_str()) {
                    println!("  error={err}");
                }
            }
        }
    }

    if smt_rejected != 0 {
        std::process::exit(ExitCode::SmtValidationFailure as i32);
    }
    if failures != 0 {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// QUANT-901: Python→C++ quant translation with H_node_py / H_node_cpp cache.
fn run_translate(
    cli: &Cli,
    files: &[PathBuf],
    cache_write: bool,
    write: bool,
    validate_math: bool,
) -> Result<()> {
    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

    let mut results = Vec::new();
    let mut failures = 0usize;

    for file in files {
        let path = file.to_str().unwrap_or_default().to_string();
        if !path.ends_with(".py") {
            failures += 1;
            results.push(serde_json::json!({
                "path": path,
                "ok": false,
                "error": "QUANT-901 translate expects a Python (.py) research script",
            }));
            continue;
        }
        let source = match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(err) => {
                failures += 1;
                results.push(serde_json::json!({
                    "path": path,
                    "ok": false,
                    "error": format!("read failed: {err}"),
                }));
                continue;
            }
        };

        let options = TranslateOptions {
            cache_write,
            validate_math,
            cpp_path: None,
        };
        match translate_python_to_cpp(&path, &source, &mut cache, &options) {
            Ok(report) => {
                if write {
                    let out = PathBuf::from(&report.cpp_path);
                    if let Some(parent) = out.parent() {
                        std::fs::create_dir_all(parent).ok();
                    }
                    std::fs::write(&out, &report.cpp_source)
                        .with_context(|| format!("writing {}", out.display()))?;
                }
                if !report.ok {
                    failures += 1;
                }
                results.push(serde_json::to_value(&report)?);
            }
            Err(err) => {
                failures += 1;
                tracing::error!(path = %path, error = %err, "translate failed");
                results.push(serde_json::json!({
                    "path": path,
                    "ok": false,
                    "error": err.to_string(),
                }));
            }
        }
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "files": files.len(),
                "failed": failures,
                "cache_write": cache_write,
                "validate_math": validate_math,
                "results": results,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "translate {} files (failed={failures}, cache_write={cache_write})",
                files.len()
            );
            for result in &results {
                if let Some(path) = result.get("py_path").and_then(|v| v.as_str()) {
                    println!("# {path}");
                } else if let Some(path) = result.get("path").and_then(|v| v.as_str()) {
                    println!("# {path}");
                }
                if let Some(cpp) = result.get("cpp_path").and_then(|v| v.as_str()) {
                    println!("  cpp={cpp}");
                }
                if let Some(kinds) = result.get("mapped_op_kinds") {
                    println!("  ops={kinds}");
                }
                if let Some(err) = result.get("error").and_then(|v| v.as_str()) {
                    println!("  error={err}");
                }
            }
        }
    }

    if failures != 0 {
        std::process::exit(ExitCode::SurgeryError as i32);
    }
    Ok(())
}

/// SECURITY-801 supply-chain zero-trust audit against a known-safe baseline.
#[allow(clippy::too_many_arguments)]
fn run_supply_chain_audit(
    cli: &Cli,
    baseline_dir: &Path,
    update_dir: &Path,
    docs: Option<&PathBuf>,
    package_name: Option<&str>,
    baseline_version: Option<&str>,
    update_version: Option<&str>,
    structural: bool,
    fail_on_attack: bool,
) -> Result<()> {
    let documentation = match docs {
        Some(path) => Some(
            std::fs::read_to_string(path)
                .with_context(|| format!("reading supply-chain docs {}", path.display()))?,
        ),
        None => None,
    };
    let options = SupplyChainAuditOptions {
        package_name: package_name.map(str::to_owned),
        baseline_version: baseline_version.map(str::to_owned),
        update_version: update_version.map(str::to_owned),
        documentation,
        hash_mode: Some(if structural {
            HashMode::Structural
        } else {
            HashMode::Content
        }),
    };
    let report = audit_package_update(baseline_dir, update_dir, &options, |path, source, lang| {
        parse_source(path, source, lang).map_err(|e| format!("{e:#}"))
    })
    .with_context(|| {
        format!(
            "supply-chain audit baseline={} update={}",
            baseline_dir.display(),
            update_dir.display()
        )
    })?;

    match cli.format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        OutputFormat::Text => {
            println!(
                "supply-audit {} {}→{}: admission={} blocked={} unexpected={} benign_structural={}",
                report.package_name,
                report.baseline_version,
                report.update_version,
                report.admission.as_str(),
                report.blocked,
                report.unexpected_findings.len(),
                report.benign_structural_changes
            );
            for finding in &report.unexpected_findings {
                println!(
                    "  [{}] {} {} (documented={})",
                    finding.rule_id, finding.path, finding.matched_name, finding.documented
                );
            }
        }
    }

    if fail_on_attack && matches!(report.admission, AdmissionDecision::Blocked) {
        anyhow::bail!(
            "supply-chain attack detected: {} unexpected sink(s); blocking install/merge admission",
            report.unexpected_findings.len()
        );
    }
    Ok(())
}

/// Shared CACHE-202 differential scan used by `diff` and CI-1003 `scan`.
#[allow(clippy::too_many_arguments)]
fn run_differential_scan(
    cli: &Cli,
    files: &[PathBuf],
    refresh: bool,
    structural: bool,
    threads: Option<usize>,
    sast: bool,
    sarif_path: Option<&PathBuf>,
    fail_on_findings: bool,
    baseline_dir: Option<&PathBuf>,
) -> Result<()> {
    let mode = if structural {
        HashMode::Structural
    } else {
        HashMode::Content
    };
    let config = match threads {
        Some(n) => WorkerPoolConfig::with_threads(n),
        None => WorkerPoolConfig::from_env(),
    };
    let pool =
        ParserWorkerPool::new(config).context("failed to initialize the CPU parse worker pool")?;
    let paths: Vec<String> = files
        .iter()
        .map(|f| f.to_str().unwrap_or_default().to_string())
        .collect();
    let parsed_batch = pool.parse_files_blocking(paths.clone());

    let db = cache_path(cli);
    ensure_parent(&db)?;
    let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

    if let Some(baseline) = baseline_dir {
        for path in &paths {
            seed_baseline_parse(&mut cache, baseline, path)?;
        }
    }

    let mut failures = 0usize;
    let mut changed_files = 0usize;
    let mut payloads = Vec::with_capacity(parsed_batch.len());
    let mut all_findings: Vec<SastFinding> = Vec::new();
    let mut total_scanned_nodes = 0usize;
    let mut total_skipped_nodes = 0usize;

    for (path, result) in paths.iter().zip(parsed_batch) {
        let parsed = match result {
            Ok(parsed) => parsed,
            Err(err) => {
                failures += 1;
                payloads.push(serde_json::json!({
                    "path": path,
                    "ok": false,
                    "error": format!("{err:#}"),
                }));
                continue;
            }
        };

        let (diff, rewrote_rows) = if refresh {
            let report = cache.refresh_parse_with(&parsed, mode)?;
            (report.diff, report.rewrote_rows)
        } else {
            (cache.diff_parse_with(&parsed, mode)?, false)
        };
        if !diff.is_unchanged() {
            changed_files += 1;
        }

        let mut file_payload = serde_json::json!({
            "path": path,
            "ok": true,
            "was_cached": diff.was_cached,
            "unchanged": diff.is_unchanged(),
            "root_hash": diff.current_root_hash,
            "cached_root_hash": diff.cached_root_hash,
            "changed_subtrees": diff.changes.len(),
            "changed_node_ids": diff.changed_node_ids(),
            "changed_node_count": diff.changed_node_count(),
            "invalidated_node_ids": diff.invalidated_node_ids,
            "unchanged_subtree_roots": diff.unchanged_subtree_roots.len(),
            "rewrote_rows": rewrote_rows,
            "changes": diff.changes,
        });

        if sast {
            // Recover masked source for identifier spelling (CACHE-203).
            let masked = read_masked(Path::new(path), None)?;
            let report = scan_changed_subtrees(&parsed, &masked.text, &diff);
            total_scanned_nodes += report.stats.scanned_node_count;
            total_skipped_nodes += report.stats.skipped_unchanged_node_estimate;
            all_findings.extend(report.findings.iter().cloned());
            file_payload["sast"] = serde_json::json!({
                "findings": report.findings,
                "finding_count": report.findings.len(),
                "stats": report.stats,
            });
        }

        payloads.push(file_payload);
    }

    if let Some(sarif_out) = sarif_path {
        let doc = findings_to_sarif(&all_findings);
        ensure_parent(sarif_out)?;
        std::fs::write(sarif_out, serde_json::to_string_pretty(&doc)?)
            .with_context(|| format!("writing SARIF to {}", sarif_out.display()))?;
    }

    match cli.format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "mode": mode,
                "cache": db,
                "refresh": refresh,
                "sast": sast,
                "total": paths.len(),
                "changed_files": changed_files,
                "failed": failures,
                "finding_count": all_findings.len(),
                "findings": all_findings,
                "scanned_node_count": total_scanned_nodes,
                "skipped_unchanged_node_estimate": total_skipped_nodes,
                "sarif": sarif_path.map(|p| p.display().to_string()),
                "results": payloads,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        OutputFormat::Text => {
            println!(
                "scanned {} files: {changed_files} changed, {failures} failed, {} findings",
                paths.len(),
                all_findings.len()
            );
            for payload in &payloads {
                println!("{payload}");
            }
        }
    }

    if failures != 0 {
        anyhow::bail!("{failures} of {} files failed to parse", paths.len());
    }
    if sast && fail_on_findings && !all_findings.is_empty() {
        anyhow::bail!(
            "SAST found {} vulnerable pattern(s); failing CI check",
            all_findings.len()
        );
    }
    Ok(())
}

/// Load a SurgeryIntent batch from an inline JSON payload or a filesystem path
/// (CLI-1101 `patch --intent` / `decode --intent-json`).
fn load_intent_payload(spec: &str) -> Result<Vec<SurgeryIntent>> {
    let trimmed = spec.trim();
    anyhow::ensure!(
        !trimmed.is_empty(),
        "intent payload is empty; pass inline JSON or a path to a JSON file"
    );
    // Avoid naming the binding `raw`: tree-sitter-rust 0.23 treats `&raw` as
    // the start of a Rust-2024 raw-pointer expression and emits ERROR nodes,
    // which breaks BOOTSTRAP-701's ERROR-free host-parse DoD.
    let payload = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        trimmed.to_string()
    } else {
        std::fs::read_to_string(trimmed)
            .with_context(|| format!("reading intent JSON from path `{trimmed}`"))?
    };
    parse_intent_batch_str(&payload)
        .map_err(|err| anyhow::anyhow!("invalid SurgeryIntent JSON: {err}"))
}

fn emit_error(format: &OutputFormat, err: &anyhow::Error) {
    match format {
        OutputFormat::Json => {
            let payload = serde_json::json!({
                "ok": false,
                "error": format!("{err:#}"),
            });
            eprintln!("{payload}");
        }
        OutputFormat::Text => {
            eprintln!("error: {err:#}");
        }
    }
}

fn main() {
    init_tracing();
    let cli = Cli::parse();
    let format = cli.format.clone();
    let result = run(cli);
    shutdown_tracing();
    if let Err(err) = result {
        emit_error(&format, &err);
        std::process::exit(ExitCode::SurgeryError as i32);
    }
}

fn run(cli: Cli) -> Result<()> {
    // OBS-1301: root span for CLI → Parser → SQLite → (SMT) → Decoder.
    let command = command_name(&cli.command);
    let span = info_span!(
        "cli_request",
        command = command,
        elapsed_us = tracing::field::Empty,
        span_id = tracing::field::Empty,
    );
    let _guard = span.enter();
    let started = std::time::Instant::now();
    if let Some(id) = tracing::Span::current().id() {
        span.record("span_id", tracing::field::display(format_args!("{id:?}")));
    }

    let result = run_command(cli);
    span.record("elapsed_us", started.elapsed().as_micros() as u64);
    result
}

fn run_command(cli: Cli) -> Result<()> {
    match &cli.command {
        Commands::Parse { file } => {
            let started = Instant::now();
            let mut vault = open_vault(&cli)?;
            let parsed = parse_masked_file(file, vault.as_mut())?;
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            match cli.format {
                OutputFormat::Json => {
                    let mut value = serde_json::to_value(&parsed)?;
                    if let Some(obj) = value.as_object_mut() {
                        obj.insert("elapsed_ms".into(), serde_json::json!(elapsed_ms));
                    }
                    println!("{}", serde_json::to_string_pretty(&value)?);
                }
                OutputFormat::Text => {
                    println!(
                        "path={} language={} nodes={} redactions={} root_hash={} elapsed_ms={elapsed_ms:.3}",
                        parsed.path,
                        parsed.language.as_str(),
                        parsed.node_count,
                        parsed.redactions.len(),
                        parsed.root.hash.as_str()
                    );
                }
            }
        }
        Commands::ParseBatch { files, threads } => {
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(*n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();
            let results = pool.parse_files_blocking(paths.clone());

            let mut ok_count = 0usize;
            let mut payloads = Vec::with_capacity(results.len());
            for (path, result) in paths.iter().zip(results) {
                match result {
                    Ok(parsed) => {
                        ok_count += 1;
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": parsed.language.as_str(),
                            "node_count": parsed.node_count,
                            "root_hash": parsed.root.hash,
                            "source_hash": parsed.source_hash,
                        }));
                    }
                    Err(err) => {
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": false,
                            "error": format!("{err:#}"),
                        }));
                    }
                }
            }

            match cli.format {
                OutputFormat::Json => {
                    let payload = serde_json::json!({
                        "threads": pool.config().threads,
                        "total": paths.len(),
                        "succeeded": ok_count,
                        "results": payloads,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "parsed {ok_count}/{} files using {} worker threads",
                        paths.len(),
                        pool.config().threads
                    );
                    for payload in &payloads {
                        println!("{payload}");
                    }
                }
            }

            if ok_count != paths.len() {
                anyhow::bail!(
                    "{} of {} files failed to parse",
                    paths.len() - ok_count,
                    paths.len()
                );
            }
        }
        Commands::Hash { file } => {
            let path = file.to_str().unwrap_or_default();
            let mut vault = open_vault(&cli)?;
            let parsed = parse_masked_file(file, vault.as_mut())?;
            let db = cache_path(&cli);
            ensure_parent(&db)?;
            let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;
            cache.upsert_parse(&parsed)?;
            let hashes = cache.node_hashes(path)?;
            let payload = serde_json::json!({
                "path": path,
                "root_hash": parsed.root.hash,
                "content_root_hash": parsed.root.content_hash,
                "source_hash": parsed.source_hash,
                "node_count": parsed.node_count,
                "nodes": hashes.iter().map(|(id, kind, hash)| {
                    serde_json::json!({
                        "id": id,
                        "kind": kind,
                        "hash": hash,
                    })
                }).collect::<Vec<_>>(),
                "redactions": parsed.redactions,
                "cache": db,
            });
            match cli.format {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&payload)?),
                OutputFormat::Text => {
                    println!(
                        "cached {} nodes ({} redactions) for {} root={}",
                        parsed.node_count,
                        parsed.redactions.len(),
                        path,
                        parsed.root.hash.as_str()
                    );
                }
            }
        }
        Commands::Diff {
            files,
            refresh,
            structural,
            threads,
        } => {
            run_differential_scan(
                &cli,
                files,
                *refresh,
                *structural,
                *threads,
                /* sast */ false,
                None,
                false,
                None,
            )?;
        }
        Commands::Scan {
            files,
            refresh,
            structural,
            threads,
            sarif,
            fail_on_findings,
            baseline_dir,
        } => {
            run_differential_scan(
                &cli,
                files,
                *refresh,
                *structural,
                *threads,
                /* sast */ true,
                sarif.as_ref(),
                *fail_on_findings,
                baseline_dir.as_ref(),
            )?;
        }
        Commands::SupplyAudit {
            baseline_dir,
            update_dir,
            docs,
            package_name,
            baseline_version,
            update_version,
            structural,
            fail_on_attack,
        } => {
            run_supply_chain_audit(
                &cli,
                baseline_dir,
                update_dir,
                docs.as_ref(),
                package_name.as_deref(),
                baseline_version.as_deref(),
                update_version.as_deref(),
                *structural,
                *fail_on_attack,
            )?;
        }
        Commands::VulnPatch {
            files,
            compile,
            write,
            smt_gate,
            threshold_percentile,
            threads,
        } => {
            run_vuln_patch(
                &cli,
                files,
                *compile,
                *write,
                *smt_gate,
                *threshold_percentile,
                *threads,
            )?;
        }
        Commands::Translate {
            files,
            cache_write,
            write,
            validate_math,
        } => {
            run_translate(&cli, files, *cache_write, *write, *validate_math)?;
        }
        Commands::GenerateModule {
            files,
            cache_write,
            write,
            benchmark,
            binary_dir,
            smt_gate,
            inject_risk_bypass,
            latency_profile,
        } => {
            run_generate_module(
                &cli,
                GenerateModuleArgs {
                    files,
                    cache_write: *cache_write,
                    write: *write,
                    benchmark: *benchmark,
                    binary_dir: binary_dir.clone(),
                    smt_gate: *smt_gate,
                    inject_risk_bypass: *inject_risk_bypass,
                    latency_profile: *latency_profile,
                },
            )?;
        }
        Commands::Mask {
            files,
            audit,
            emit_source,
        } => {
            let mut vault = open_vault(&cli)?;
            let mut payloads = Vec::with_capacity(files.len());
            let mut recorded = 0usize;
            let mut leaked = false;

            for file in files {
                let path = file.to_str().unwrap_or("masked");
                let masked = read_masked(file, vault.as_mut())?;
                recorded += masked.discovered_secrets().len();

                // Re-parse the masked buffer when the language is known,
                // both to prove pipeline continuity and to get the AST
                // payload the audit has to clear.
                let language = Language::from_path(path);
                let parsed = if matches!(language, Language::Unknown) {
                    None
                } else {
                    Some(parse_masked_source(path, masked.clone(), language)?)
                };

                let mut findings = Vec::new();
                let mut audit_text = |origin: &str, text: &str| {
                    for finding in audit_payload(text) {
                        leaked = true;
                        findings.push(serde_json::json!({
                            "origin": origin,
                            "kind": finding.kind,
                            "start_byte": finding.start_byte,
                            "end_byte": finding.end_byte,
                            "expected_mask": finding.expected_mask,
                        }));
                    }
                };
                audit_text("masked_source", &masked.text);
                if let Some(parsed) = &parsed {
                    audit_text("ast_payload", &serde_json::to_string(parsed)?);
                }

                let redactions = parsed
                    .as_ref()
                    .map(|parsed| parsed.redactions.clone())
                    .unwrap_or_else(|| masked.redactions.clone());
                let mut result = serde_json::json!({
                    "path": path,
                    "language": language.as_str(),
                    "parsed": parsed.is_some(),
                    "masked_secrets": masked.discovered_secrets().len(),
                    "redactions": redactions,
                    "audit_findings": findings,
                });
                if *emit_source {
                    result["masked_source"] = serde_json::json!(masked.text);
                }
                payloads.push(result);

                if matches!(cli.format, OutputFormat::Text) {
                    print!("{}", masked.text);
                }
            }

            if matches!(cli.format, OutputFormat::Json) {
                let payload = serde_json::json!({
                    "total": files.len(),
                    "masked_secrets": recorded,
                    "vault": vault.as_ref().map(|v| v.path().display().to_string()),
                    "vault_entries": vault.as_ref().map(SecretVault::len),
                    "leaked": leaked,
                    "results": payloads,
                });
                println!("{}", serde_json::to_string_pretty(&payload)?);
            }

            if *audit && leaked {
                anyhow::bail!(
                    "credential shapes survived masking in the outbound payload; \
                     see audit_findings"
                );
            }
        }
        Commands::Asg {
            files,
            cache_write,
            threads,
        } => {
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(*n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();

            // Parse on the PARSER-103 worker pool, then re-derive the same
            // deterministic CACHE-203 masked text so ASG walks see comment /
            // identifier leaves that match the ParseResult spans.
            let parsed_batch = pool.parse_files_blocking(paths.clone());
            let mut units = Vec::with_capacity(paths.len());
            let mut failures = 0usize;
            for (path, result) in paths.iter().zip(parsed_batch) {
                match result {
                    Ok(parsed) => {
                        let source = std::fs::read_to_string(path)
                            .with_context(|| format!("reading source file {path}"))?;
                        let masked = mask_source(&source);
                        units.push(AsgParseUnit {
                            parsed,
                            source: masked.text,
                        });
                    }
                    Err(_) => failures += 1,
                }
            }

            let mapping = map_cross_language_boundaries(&units);
            let connections = mapping.connection_labels();

            let mut cache_path_out: Option<PathBuf> = None;
            let mut cached_edges = 0usize;
            if *cache_write {
                let db = cache_path(&cli);
                ensure_parent(&db)?;
                let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;
                let unit_paths: Vec<String> =
                    units.iter().map(|unit| unit.parsed.path.clone()).collect();
                for unit in &units {
                    cache.upsert_parse(&unit.parsed)?;
                }
                cache.replace_asg_edges(&unit_paths, &mapping.edges)?;
                cached_edges = cache.asg_edges()?.len();
                cache_path_out = Some(db);
            }

            match cli.format {
                OutputFormat::Json => {
                    let payload = serde_json::json!({
                        "total_files": paths.len(),
                        "parsed": units.len(),
                        "failed": failures,
                        "symbol_count": mapping.symbols.len(),
                        "edge_count": mapping.edges.len(),
                        "connections": connections,
                        "symbols": mapping.symbols,
                        "edges": mapping.edges,
                        "cache": cache_path_out,
                        "cached_asg_edges": cached_edges,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "mapped {} ASG edges across {} files ({} symbols)",
                        mapping.edges.len(),
                        units.len(),
                        mapping.symbols.len()
                    );
                    for label in &connections {
                        println!("{label}");
                    }
                }
            }

            if failures != 0 {
                anyhow::bail!("{failures} of {} files failed to parse", paths.len());
            }
        }
        Commands::Stream {
            files,
            literals,
            dense,
            rank,
            threshold_percentile,
            damping,
            no_semantic_anchors,
            benchmark,
            threads,
        } => {
            // Parse once via the PARSER-103 pool, upsert into the SQLite AST
            // cache, then serialize from the cached tree (STREAM-301: traverse
            // cache, do not re-walk a separate ad-hoc parser). STREAM-302
            // optionally scores the same stream with PageRank and truncates
            // below a percentile cutoff. STREAM-303 discovers PARSER-104 ASG
            // boundaries across the batch first so cross-language endpoints
            // are tagged as Semantic Anchors and bypass truncation.
            // STREAM-304 `--benchmark` implies ranking and defaults the
            // threshold to 80% when the caller did not set one.
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(*n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();
            let parsed_batch = pool.parse_files_blocking(paths.clone());

            let db = cache_path(&cli);
            ensure_parent(&db)?;
            let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

            let options = StreamOptions {
                include_literals: *literals,
                ..StreamOptions::default()
            };
            let effective_threshold = if *benchmark && threshold_percentile.is_none() {
                Some(80.0)
            } else {
                *threshold_percentile
            };
            let apply_rank = *rank || effective_threshold.is_some() || *benchmark;
            let rank_options = RankOptions {
                damping: *damping,
                threshold_percentile: effective_threshold,
                exempt_semantic_anchors: !*no_semantic_anchors,
                ..RankOptions::default()
            };
            rank_options
                .validate()
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            let bench_options = BenchmarkOptions {
                stream: options.clone(),
                rank: rank_options.clone(),
                ..BenchmarkOptions::default()
            };

            // Collect successful parses + masked sources so we can upsert,
            // map ASG boundaries (when ranking), then stream/rank per file.
            let mut units: Vec<(String, ParseResult, MaskedSource)> =
                Vec::with_capacity(paths.len());
            let mut failures = 0usize;
            let mut payloads = Vec::with_capacity(paths.len());
            for (path, result) in paths.iter().zip(parsed_batch) {
                match result {
                    Ok(parsed) => {
                        let source = std::fs::read_to_string(path)
                            .with_context(|| format!("reading source file {path}"))?;
                        let masked = mask_source(&source);
                        cache.upsert_parse(&parsed)?;
                        units.push((path.clone(), parsed, masked));
                    }
                    Err(err) => {
                        failures += 1;
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": false,
                            "error": format!("{err:#}"),
                        }));
                    }
                }
            }

            let mut asg_edge_count = 0usize;
            if apply_rank && rank_options.exempt_semantic_anchors && units.len() >= 2 {
                let asg_units: Vec<AsgParseUnit> = units
                    .iter()
                    .map(|(_, parsed, masked)| AsgParseUnit {
                        parsed: parsed.clone(),
                        source: masked.text.clone(),
                    })
                    .collect();
                let mapping = map_cross_language_boundaries(&asg_units);
                let unit_paths: Vec<String> =
                    units.iter().map(|(path, _, _)| path.clone()).collect();
                cache.replace_asg_edges(&unit_paths, &mapping.edges)?;
                asg_edge_count = cache.asg_edges()?.len();
            }

            let mut total_symbols = 0usize;
            let mut total_pre_threshold = 0usize;
            let mut total_anchors = 0usize;
            let mut token_reports: Vec<TokenReductionReport> = Vec::new();
            let mut prefill_reports: Vec<PrefillLatencyReport> = Vec::new();

            for (path, _parsed, masked) in &units {
                if apply_rank {
                    let ranked = serialize_ranked_cached(
                        &cache,
                        path,
                        Some(&masked.text),
                        options.clone(),
                        rank_options.clone(),
                    )?;
                    total_symbols += ranked.symbols.len();
                    total_pre_threshold += ranked.pre_threshold_count;
                    total_anchors += ranked.anchor_count;

                    if *benchmark {
                        let token_report =
                            benchmark_cached_file(&cache, path, &masked.text, &bench_options)?;
                        let prefill = measure_prefill_latency(
                            &ranked,
                            token_report.source_tokens,
                            token_report.ranked_stream_tokens,
                        )?;
                        token_reports.push(token_report);
                        prefill_reports.push(prefill);
                    }

                    if *dense {
                        let stream = ranked.clone().into_symbol_stream();
                        let bytes = encode_dense(&stream);
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": ranked.language.as_str(),
                            "source_node_count": ranked.source_node_count,
                            "symbol_count": ranked.symbols.len(),
                            "pre_threshold_count": ranked.pre_threshold_count,
                            "threshold_percentile": ranked.threshold_percentile,
                            "cutoff_score": ranked.cutoff_score,
                            "anchor_count": ranked.anchor_count,
                            "dense_hex": hex::encode(bytes),
                        }));
                    } else {
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": ranked.language.as_str(),
                            "source_node_count": ranked.source_node_count,
                            "symbol_count": ranked.symbols.len(),
                            "pre_threshold_count": ranked.pre_threshold_count,
                            "threshold_percentile": ranked.threshold_percentile,
                            "cutoff_score": ranked.cutoff_score,
                            "anchor_count": ranked.anchor_count,
                            "symbols": ranked.symbols,
                        }));
                    }
                } else {
                    let stream =
                        serialize_cached(&cache, path, Some(&masked.text), options.clone())?;
                    total_symbols += stream.symbols.len();
                    total_pre_threshold += stream.symbols.len();

                    if *dense {
                        let bytes = encode_dense(&stream);
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": stream.language.as_str(),
                            "source_node_count": stream.source_node_count,
                            "symbol_count": stream.symbols.len(),
                            "dense_hex": hex::encode(bytes),
                        }));
                    } else {
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": stream.language.as_str(),
                            "source_node_count": stream.source_node_count,
                            "symbol_count": stream.symbols.len(),
                            "symbols": stream.symbols,
                        }));
                    }
                }
            }

            let token_suite = if *benchmark {
                Some(aggregate_suite(token_reports, &bench_options))
            } else {
                None
            };
            let prefill_suite = if *benchmark {
                Some(aggregate_prefill_suite(prefill_reports))
            } else {
                None
            };

            match cli.format {
                OutputFormat::Json => {
                    let mut payload = serde_json::json!({
                        "cache": db,
                        "total": paths.len(),
                        "failed": failures,
                        "total_symbols": total_symbols,
                        "total_pre_threshold": total_pre_threshold,
                        "total_anchors": total_anchors,
                        "asg_edge_count": asg_edge_count,
                        "ranked": apply_rank,
                        "semantic_anchors": apply_rank && !*no_semantic_anchors,
                        "threshold_percentile": effective_threshold,
                        "dense": dense,
                        "benchmark": benchmark,
                        "results": payloads,
                    });
                    if let Some(suite) = &token_suite {
                        payload["token_reduction"] = serde_json::to_value(suite)?;
                    }
                    if let Some(suite) = &prefill_suite {
                        payload["prefill"] = serde_json::to_value(suite)?;
                    }
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "streamed {} files into {total_symbols} symbols ({failures} failed{})",
                        paths.len(),
                        if apply_rank {
                            format!(", ranked; pre-threshold {total_pre_threshold}")
                        } else {
                            String::new()
                        }
                    );
                    for payload in &payloads {
                        if let Some(symbols) = payload.get("symbols").and_then(|v| v.as_array()) {
                            println!(
                                "# {}",
                                payload.get("path").and_then(|v| v.as_str()).unwrap_or("?")
                            );
                            for symbol in symbols {
                                let op = symbol.get("op").and_then(|v| v.as_str()).unwrap_or("?");
                                let name =
                                    symbol.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                let score = symbol
                                    .get("score")
                                    .and_then(|v| v.as_f64())
                                    .map(|s| format!(" score={s:.6}"))
                                    .unwrap_or_default();
                                if name.is_empty() {
                                    println!("  {op}{score}");
                                } else {
                                    println!("  {op} {name}{score}");
                                }
                            }
                        }
                    }
                    if let Some(suite) = &token_suite {
                        println!(
                            "STREAM-304 token reduction: {:.2}% (target 75%), prompt-cache util {:.2}% (target 90%), context_loss={}",
                            suite.reduction_percent,
                            suite.prompt_cache_utilization * 100.0,
                            suite.context_loss_errors
                        );
                    }
                    if let Some(suite) = &prefill_suite {
                        println!(
                            "STREAM-304 prefill: mean TTFT speedup {:.2}x, thermal reduction {:.2}%, all_accelerated={}",
                            suite.mean_ttft_speedup,
                            suite.mean_thermal_reduction * 100.0,
                            suite.all_accelerated
                        );
                    }
                }
            }

            if failures != 0 {
                anyhow::bail!("{failures} of {} files failed to parse", paths.len());
            }
            if let Some(suite) = &token_suite {
                if suite.context_loss_errors > 0 {
                    anyhow::bail!(
                        "STREAM-304 context-loss errors on {} fixture(s)",
                        suite.context_loss_errors
                    );
                }
                if !suite.meets_reduction_target {
                    anyhow::bail!(
                        "STREAM-304 token reduction {:.2}% below 75% target",
                        suite.reduction_percent
                    );
                }
                if !suite.meets_prompt_cache_target {
                    anyhow::bail!(
                        "STREAM-304 prompt-cache utilization {:.2}% below 90% target",
                        suite.prompt_cache_utilization * 100.0
                    );
                }
            }
            if let Some(suite) = &prefill_suite {
                if !suite.all_accelerated {
                    anyhow::bail!("STREAM-304 prefill was not accelerated on every fixture");
                }
            }
        }
        Commands::Intent {
            files,
            threshold_percentile,
            damping,
            no_semantic_anchors,
            backend,
            loop_iterations,
            threads,
            smt_gate,
            smt_threads,
            smt_budget_ms,
            no_bmc,
            inject_risk_bypass,
            inject_np_hard,
            constrained_decoding,
            temperature,
        } => {
            // ENGINE-401: parse → rank/threshold (STREAM-302/303) → structural
            // SurgeryIntent routing. Optional ENGINE-404 constrained decoding
            // applies logit masking at the generation layer. Optional
            // ENGINE-402/403 SMT gatekeeping (BMC + 50ms budget) runs on CPU
            // threads after routing.
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(*n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();
            let parsed_batch = pool.parse_files_blocking(paths.clone());

            let db = cache_path(&cli);
            ensure_parent(&db)?;
            let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

            let stream_options = StreamOptions::default();
            let rank_options = RankOptions {
                damping: *damping,
                threshold_percentile: Some(*threshold_percentile),
                exempt_semantic_anchors: !*no_semantic_anchors,
                ..RankOptions::default()
            };
            rank_options
                .validate()
                .map_err(|err| anyhow::anyhow!("{err}"))?;

            let mut units: Vec<(String, ParseResult, MaskedSource)> =
                Vec::with_capacity(paths.len());
            let mut failures = 0usize;
            for (path, result) in paths.iter().zip(parsed_batch) {
                match result {
                    Ok(parsed) => {
                        let source = std::fs::read_to_string(path)
                            .with_context(|| format!("reading source file {path}"))?;
                        let masked = mask_source(&source);
                        cache.upsert_parse(&parsed)?;
                        units.push((path.clone(), parsed, masked));
                    }
                    Err(err) => {
                        failures += 1;
                        tracing::error!(path = %path, error = %err, "intent parse failed");
                    }
                }
            }

            // Discover ASG edges for Semantic Anchor exemption when multi-file.
            if rank_options.exempt_semantic_anchors && units.len() >= 2 {
                let asg_units: Vec<AsgParseUnit> = units
                    .iter()
                    .map(|(_, parsed, masked)| AsgParseUnit {
                        parsed: parsed.clone(),
                        source: masked.text.clone(),
                    })
                    .collect();
                let mapping = map_cross_language_boundaries(&asg_units);
                let unit_paths: Vec<String> =
                    units.iter().map(|(path, _, _)| path.clone()).collect();
                cache.replace_asg_edges(&unit_paths, &mapping.edges)?;
            }

            let forced: BackendKind = backend.into();
            let engine_options = EngineOptions {
                router: RouterConfig {
                    force: Some(forced),
                    ..RouterConfig::default()
                },
                smt_gate: *smt_gate || *inject_risk_bypass || *inject_np_hard,
                smt_threads: *smt_threads,
                inject_risk_bypass: *inject_risk_bypass,
                bmc: !*no_bmc,
                smt_budget: smt_budget_ms
                    .map(std::time::Duration::from_millis)
                    .unwrap_or(symbotree_engine::SMT_TIME_BUDGET),
                inject_np_hard: *inject_np_hard,
                constrained_decoding: *constrained_decoding,
                temperature: *temperature,
                ..EngineOptions::default()
            };

            let mut reports = Vec::new();
            let mut total_intents = 0usize;
            let mut peak_vram = 0u64;
            let mut smt_rejected = 0usize;
            let mut decoder_admitted_total = 0usize;
            let mut schema_compliant_total = 0usize;
            let mut constrained_runs = 0usize;
            let mut any_emitted_syntax = false;

            for (path, _parsed, masked) in &units {
                let ranked = serialize_ranked_cached(
                    &cache,
                    path,
                    Some(masked.text.as_str()),
                    stream_options.clone(),
                    rank_options.clone(),
                )?;

                if let Some(iters) = loop_iterations {
                    let loop_report = run_autonomous_edit_loop(&ranked, *iters)?;
                    peak_vram = peak_vram.max(loop_report.peak_vram_bytes);
                    total_intents += loop_report.intents_emitted;
                    reports.push(serde_json::json!({
                        "path": path,
                        "loop": loop_report,
                    }));
                } else {
                    let mut engine = NeuralEngine::new(engine_options.clone());
                    let report = engine.route_intents(&ranked, &[])?;
                    peak_vram = peak_vram.max(report.vram.peak_bytes);
                    total_intents += report.intents.len();
                    any_emitted_syntax = any_emitted_syntax || report.emitted_syntax;
                    if let Some(cd) = report.constrained.as_ref() {
                        constrained_runs = constrained_runs.saturating_add(1);
                        if cd.schema_compliant && !cd.emitted_syntax {
                            schema_compliant_total =
                                schema_compliant_total.saturating_add(cd.intents.len());
                        }
                    }
                    if let Some(gate) = report.gatekeeping.as_ref() {
                        if gate.verdict != GateVerdict::Approved || !gate.decoder_admitted {
                            smt_rejected = smt_rejected.saturating_add(1);
                        } else {
                            decoder_admitted_total =
                                decoder_admitted_total.saturating_add(gate.approved_intents.len());
                        }
                    } else {
                        decoder_admitted_total =
                            decoder_admitted_total.saturating_add(report.intents.len());
                    }
                    reports.push(serde_json::to_value(report)?);
                }
            }

            match cli.format {
                OutputFormat::Json => {
                    let payload = serde_json::json!({
                        "files": units.len(),
                        "failed": failures,
                        "backend": forced,
                        "threshold_percentile": threshold_percentile,
                        "total_intents": total_intents,
                        "peak_vram_bytes": peak_vram,
                        "emitted_syntax": any_emitted_syntax,
                        "smt_gate": *smt_gate || *inject_risk_bypass || *inject_np_hard,
                        "inject_risk_bypass": *inject_risk_bypass,
                        "inject_np_hard": *inject_np_hard,
                        "bmc": !*no_bmc,
                        "smt_budget_ms": engine_options.smt_budget.as_millis() as u64,
                        "smt_rejected": smt_rejected,
                        "decoder_admitted_intents": decoder_admitted_total,
                        "constrained_decoding": *constrained_decoding,
                        "temperature": temperature,
                        "constrained_runs": constrained_runs,
                        "schema_compliant_intents": schema_compliant_total,
                        "results": reports,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "intent-routed {} files into {total_intents} structural intents (peak_vram={peak_vram}, smt_rejected={smt_rejected})",
                        units.len()
                    );
                    for report in &reports {
                        if let Some(path) = report.get("path").and_then(|v| v.as_str()) {
                            println!("# {path}");
                        }
                        if let Some(intents) = report.get("intents").and_then(|v| v.as_array()) {
                            for intent in intents {
                                let op = intent
                                    .get("operation")
                                    .map(|v| v.to_string())
                                    .unwrap_or_else(|| "?".into());
                                let target = intent
                                    .get("target_hash")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("?");
                                println!("  {op} @ {target}");
                            }
                        }
                        if let Some(gate) = report.get("gatekeeping") {
                            let verdict =
                                gate.get("verdict").and_then(|v| v.as_str()).unwrap_or("?");
                            let admitted = gate
                                .get("decoder_admitted")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            println!("  smt={verdict} decoder_admitted={admitted}");
                        }
                    }
                }
            }

            if failures != 0 {
                anyhow::bail!("{failures} of {} files failed to parse", paths.len());
            }
            if smt_rejected != 0 {
                // ENGINE-402: exit with the reserved SMT validation failure code
                // so orchestrators can distinguish gatekeeping blocks from IO errors.
                std::process::exit(ExitCode::SmtValidationFailure as i32);
            }
        }
        Commands::Decode { .. } | Commands::Patch { .. } => {
            // Normalize Patch (required `--intent`) and Decode onto one surgery
            // path. Patch always supplies a payload; Decode may construct a
            // default RawSQLExecution → parameterized_query Replace.
            let (
                files,
                intent_spec,
                target_name,
                replacement_kind,
                compile,
                write,
                smt_gate,
                threshold_percentile,
                threads,
            ) = match &cli.command {
                Commands::Decode {
                    files,
                    intent_json,
                    target_name,
                    replacement_kind,
                    compile,
                    write,
                    smt_gate,
                    threshold_percentile,
                    threads,
                } => (
                    files,
                    intent_json.as_deref(),
                    target_name.as_str(),
                    replacement_kind.as_str(),
                    *compile,
                    *write,
                    *smt_gate,
                    *threshold_percentile,
                    *threads,
                ),
                Commands::Patch {
                    files,
                    intent,
                    compile,
                    write,
                    smt_gate,
                    threshold_percentile,
                    threads,
                } => (
                    files,
                    Some(intent.as_str()),
                    "RawSQLExecution",
                    "parameterized_query",
                    *compile,
                    *write,
                    *smt_gate,
                    *threshold_percentile,
                    *threads,
                ),
                _ => unreachable!("decode/patch arm"),
            };

            // DECODER-501: local AST surgery. When --smt-gate is set, intents
            // must be decoder-admitted by ENGINE-402/403 before any splice.
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();
            let parsed_batch = pool.parse_files_blocking(paths.clone());

            let db = cache_path(&cli);
            ensure_parent(&db)?;
            let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;

            let provided_intents = match intent_spec {
                Some(spec) => Some(load_intent_payload(spec)?),
                None => None,
            };

            let mut results = Vec::new();
            let mut failures = 0usize;
            let mut surgery_failures = 0usize;

            for (path, result) in paths.iter().zip(parsed_batch) {
                match result {
                    Ok(parsed) => {
                        let source = std::fs::read_to_string(path)
                            .with_context(|| format!("reading source file {path}"))?;
                        cache.upsert_parse(&parsed)?;

                        let intents = if let Some(batch) = provided_intents.as_ref() {
                            batch.clone()
                        } else {
                            let target = find_named_subtree(&parsed.root, &source, target_name)
                                .ok_or_else(|| {
                                    anyhow::anyhow!(
                                        "no AST subtree named `{target_name}` in {path}"
                                    )
                                })?;
                            vec![SurgeryIntent {
                                target_hash: target.hash.clone(),
                                operation: SurgeryOp::Replace {
                                    replacement_kind: replacement_kind.to_string(),
                                },
                                rationale: format!(
                                    "replace `{target_name}` with `{replacement_kind}`"
                                ),
                            }]
                        };

                        let mut gatekeeping = None;
                        let mut intents = intents;
                        if smt_gate {
                            let stream_options = StreamOptions::default();
                            let rank_options = RankOptions {
                                threshold_percentile: Some(threshold_percentile),
                                ..RankOptions::default()
                            };
                            let ranked = serialize_ranked_cached(
                                &cache,
                                path,
                                Some(source.as_str()),
                                stream_options,
                                rank_options,
                            )?;
                            // ENGINE-405: `route_intents` re-interprets the
                            // stream. Mock may honestly return
                            // no_supported_match when no insecure/alloc/risk
                            // name is present (e.g. RawSQLExecution via
                            // `--intent`). Gate the caller-supplied batch.
                            let report_gate = if let Some(batch) = provided_intents.as_ref() {
                                Some(gatekeep_intents_parallel_with(
                                    &ranked,
                                    batch,
                                    None,
                                    GatekeepOptions::default(),
                                ))
                            } else {
                                let mut engine = NeuralEngine::new(EngineOptions {
                                    smt_gate: true,
                                    ..EngineOptions::default()
                                });
                                engine.route_intents(&ranked, &[])?.gatekeeping
                            };
                            match report_gate {
                                Some(gate)
                                    if gate.verdict == GateVerdict::Approved
                                        && gate.decoder_admitted =>
                                {
                                    if provided_intents.is_none() {
                                        intents = gate.approved_intents.clone();
                                    }
                                    gatekeeping = Some(gate);
                                }
                                Some(gate) => {
                                    // DECODER-504: Stage 4 Deny aborts any
                                    // in-memory workspace transaction with an
                                    // O(1) H_cached pointer reset — never write.
                                    surgery_failures += 1;
                                    let mut rollback_value = None;
                                    if is_stage4_deny(&gate) {
                                        let rollback_req = DecodeRequest {
                                            path: path.clone(),
                                            language: parsed.language,
                                            source: source.clone(),
                                            intents: intents.clone(),
                                            require_smt_admission: false,
                                        };
                                        if let Ok(decoded) = decode_with_rollback(
                                            &mut cache,
                                            &rollback_req,
                                            Some(&gate),
                                            Some(Path::new(path)),
                                            false,
                                            false,
                                        ) {
                                            if let Some(rb) = decoded.rollback {
                                                rollback_value = Some(
                                                    serde_json::to_value(rb).unwrap_or_default(),
                                                );
                                            }
                                        }
                                    }
                                    let mut payload = serde_json::json!({
                                        "path": path,
                                        "ok": false,
                                        "decoder_admitted": false,
                                        "gatekeeping": gate,
                                    });
                                    if let Some(rb) = rollback_value {
                                        payload["rollback"] = rb;
                                    }
                                    results.push(payload);
                                    continue;
                                }
                                None => {
                                    surgery_failures += 1;
                                    results.push(serde_json::json!({
                                        "path": path,
                                        "ok": false,
                                        "error": "SMT gate enabled but no gatekeeping report",
                                    }));
                                    continue;
                                }
                            }
                        }

                        // DoD: query AstCache for precise H_node before surgery.
                        if let Err(err) = localize_intents(&cache, path, &intents) {
                            surgery_failures += 1;
                            results.push(serde_json::json!({
                                "path": path,
                                "ok": false,
                                "error": err.to_string(),
                            }));
                            continue;
                        }

                        let compiler = if compile {
                            NativeCompiler::from_path(path)
                        } else {
                            None
                        };
                        let request = DecodeRequest {
                            path: path.clone(),
                            language: parsed.language,
                            source: source.clone(),
                            intents,
                            require_smt_admission: smt_gate,
                        };
                        // DECODER-504: --write goes through the transactional
                        // workspace so a terminal failure can never persist
                        // partial edits. Compile verification still uses the
                        // non-transactional path (native toolchain probe).
                        let decoded = if write {
                            decode_with_rollback(
                                &mut cache,
                                &request,
                                gatekeeping.as_ref(),
                                None, // write sibling .decoded file below, not in-place
                                false,
                                false,
                            )
                            .and_then(|mut report| {
                                if let Some(kind) = compiler {
                                    let c = symbotree_decoder::compile_native(
                                        kind,
                                        &request.path,
                                        &report.modified_source,
                                    )
                                    .map_err(|err| {
                                        symbotree_decoder::SurgeryError::CompileFailed {
                                            detail: err.to_string(),
                                        }
                                    })?;
                                    if !c.success {
                                        return Err(
                                            symbotree_decoder::SurgeryError::CompileFailed {
                                                detail: format!(
                                                    "native {} failed (status={:?}): {}",
                                                    c.compiler.as_str(),
                                                    c.status_code,
                                                    c.stderr
                                                ),
                                            },
                                        );
                                    }
                                    report.compile = Some(c);
                                }
                                Ok(report)
                            })
                        } else {
                            decode_locally(&request, gatekeeping.as_ref(), compiler)
                        };
                        match decoded {
                            Ok(decoded) => {
                                if write {
                                    let out = decoded_output_path(path);
                                    std::fs::write(&out, &decoded.modified_source)
                                        .with_context(|| format!("writing {}", out.display()))?;
                                }
                                results.push(serde_json::to_value(decoded)?);
                            }
                            Err(err) => {
                                surgery_failures += 1;
                                results.push(serde_json::json!({
                                    "path": path,
                                    "ok": false,
                                    "error": err.to_string(),
                                }));
                            }
                        }
                    }
                    Err(err) => {
                        failures += 1;
                        tracing::error!(path = %path, error = %err, "decode parse failed");
                    }
                }
            }

            match cli.format {
                OutputFormat::Json => {
                    let payload = serde_json::json!({
                        "files": paths.len(),
                        "failed": failures,
                        "surgery_failed": surgery_failures,
                        "smt_gate": smt_gate,
                        "compile": compile,
                        "llm_syntax_bypassed": true,
                        "results": results,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "decoded {} files (surgery_failed={surgery_failures}, compile={compile})",
                        paths.len()
                    );
                    for result in &results {
                        if let Some(path) = result.get("path").and_then(|v| v.as_str()) {
                            println!("# {path}");
                        }
                        if let Some(applied) = result.get("applied") {
                            println!("  applied={applied}");
                        }
                        if let Some(fidelity) = result.get("fidelity") {
                            let outside = fidelity
                                .get("outside_identical")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let local = fidelity
                                .get("diff_local_to_targets")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            println!("  fidelity outside_identical={outside} diff_local={local}");
                        }
                        if let Some(err) = result.get("error").and_then(|v| v.as_str()) {
                            println!("  error={err}");
                        }
                    }
                }
            }

            if failures != 0 || surgery_failures != 0 {
                std::process::exit(ExitCode::SurgeryError as i32);
            }
        }
        Commands::HostParse {
            root,
            cache_write,
            parity,
            threads,
        } => {
            run_host_parse(
                &cli,
                HostParseArgs {
                    root: root.clone(),
                    cache_write: *cache_write,
                    parity: *parity,
                    threads: *threads,
                },
            )?;
        }
        Commands::SelfOptimize {
            path,
            inject_inefficient_sort,
            cache_write,
            bench_n,
            bench_iters,
            binary_dir,
        } => {
            run_self_optimize_cmd(
                &cli,
                SelfOptimizeArgs {
                    path: path.clone(),
                    inject_inefficient_sort: *inject_inefficient_sort,
                    cache_write: *cache_write,
                    bench_n: *bench_n,
                    bench_iters: *bench_iters,
                    binary_dir: binary_dir.clone(),
                },
            )?;
        }
        Commands::SelfHost {
            path,
            inject_fixture,
            cache_write,
            multipass_edits,
            binary_dir,
            exec_replace,
        } => {
            run_self_host_cmd(
                &cli,
                SelfHostArgs {
                    path: path.clone(),
                    inject_fixture: *inject_fixture,
                    cache_write: *cache_write,
                    multipass_edits: *multipass_edits,
                    binary_dir: binary_dir.clone(),
                    exec_replace: *exec_replace,
                },
            )?;
        }
        Commands::ArchitectInventory {
            root,
            cache_write,
            threads,
            require_dod,
        } => {
            run_architect_inventory(
                &cli,
                ArchitectInventoryArgs {
                    root: root.clone(),
                    cache_write: *cache_write,
                    threads: *threads,
                    require_dod: *require_dod,
                },
            )?;
        }
        Commands::HealQueue {
            root,
            queue,
            inject_bug,
            soak_summary,
            ci_report,
            sast,
            telemetry,
            test_report,
            ingest_samples,
            list_only,
            persist,
            require_dod,
        } => {
            run_heal_queue(
                &cli,
                HealQueueArgs {
                    root: root.clone(),
                    queue: queue.clone(),
                    inject_bug: *inject_bug,
                    soak_summary: soak_summary.clone(),
                    ci_report: ci_report.clone(),
                    sast: sast.clone(),
                    telemetry: telemetry.clone(),
                    test_report: test_report.clone(),
                    ingest_samples: *ingest_samples,
                    list_only: *list_only,
                    persist: *persist,
                    require_dod: *require_dod,
                },
            )?;
        }
        Commands::SelfHeal {
            root,
            queue,
            demo,
            item_id,
            classification,
            component,
            max_items,
            shadow_only,
            smt_gate,
            bmc,
            force_stage4_deny,
            artifact_dir,
            persist_queue,
            require_dod,
        } => {
            run_self_heal_cmd(
                &cli,
                SelfHealArgs {
                    root: root.clone(),
                    queue: queue.clone(),
                    demo: *demo,
                    item_id: item_id.clone(),
                    classification: classification.clone(),
                    component: component.clone(),
                    max_items: *max_items,
                    shadow_only: *shadow_only,
                    smt_gate: *smt_gate,
                    bmc: *bmc,
                    force_stage4_deny: *force_stage4_deny,
                    artifact_dir: artifact_dir.clone(),
                    persist_queue: *persist_queue,
                    require_dod: *require_dod,
                },
            )?;
        }
        Commands::ClosedLoop {
            root,
            queue,
            demo,
            dry_run,
            apply,
            skip_heal,
            force_regression,
            overseer_hooks,
            artifact_dir,
            sandbox_dir,
            branch_prefix,
            persist_status,
            require_dod,
        } => {
            run_closed_loop_cmd(
                &cli,
                ClosedLoopArgs {
                    root: root.clone(),
                    queue: queue.clone(),
                    demo: *demo,
                    dry_run: *dry_run,
                    apply: *apply,
                    skip_heal: *skip_heal,
                    force_regression: *force_regression,
                    overseer_hooks: *overseer_hooks,
                    artifact_dir: artifact_dir.clone(),
                    sandbox_dir: sandbox_dir.clone(),
                    branch_prefix: branch_prefix.clone(),
                    persist_status: *persist_status,
                    require_dod: *require_dod,
                },
            )?;
        }
        Commands::Doctor => {
            let payload = serde_json::json!({
                "name": "symbotree",
                "version": env!("CARGO_PKG_VERSION"),
                "phase": "1-foundation + 2-pipeline + 3-stream + 3-engine + 3-decoder + 3-cli + 5-bootstrap + 6-autonomy",
                "components": {
                    "parser": [
                        "python",
                        "rust",
                        "javascript",
                        "cpp",
                        "go",
                        "java",
                        "kotlin",
                        "xml",
                        "sql"
                    ],
                    "cache": "sqlite-wal",
                    "asg": "cross-language boundary edges",
                    "stream": "ast-to-symbol-stream",
                    "engine": "structural-intent-routing+z3-smt-gatekeeping+bmc-time-budget+constrained-decoding",
                    "decoder": "local-ast-surgery-excision-injection+strict-fidelity+topo-dag-lock+o1-rollback",
                    "cli": "parse+hash+stream+patch+scan+supply-audit+vuln-patch+translate+generate-module+host-parse+self-optimize+self-host+architect-inventory+heal-queue+self-heal+closed-loop (CLI-1101/SECURITY-801/802/QUANT-901/902/903/904/BOOTSTRAP-701/702/703/AUTONOMY-1503/1504/1505/1506)",
                    "daemon": "symbotreed MCP/JSON-RPC over token-auth UNIX socket (CLI-1102) + remote TCP gateway (AUTONOMY-1502) + list_heal_queue (AUTONOMY-1504) + run_closed_loop (AUTONOMY-1506)",
                    "sast": "incremental differential SAST + SARIF (CI-1003)",
                    "supply_chain": "zero-trust dependency AST baseline + differential audit (SECURITY-801)",
                    "quant": "python-to-cpp (QUANT-901) + execution modules (QUANT-902) + Z3 risk gate (QUANT-903) + eBPF latency profiling (QUANT-904)",
                    "bootstrap": "stage-1 host-parse (BOOTSTRAP-701) + stage-2 PGO/Pareto self-optimize (BOOTSTRAP-702) + stage-3 full self-hosting (BOOTSTRAP-703) + architect inventory (AUTONOMY-1503) + heal queue (AUTONOMY-1504) + surgical self-heal (AUTONOMY-1505) + closed-loop promote (AUTONOMY-1506)",
                    "orchestrator": "python/symbotree_orchestrator (langgraph)",
                },
                "exit_codes": {
                    "success": 0,
                    "surgery_error": 1,
                    "smt_validation_failure": 2
                },
                "roadmap": "docs/project-files/01-master-plans/EPIC-000-master-execution-roadmap.docx",
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
    }
    Ok(())
}
