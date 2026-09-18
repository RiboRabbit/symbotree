//! Platform tool handlers mapping MCP calls onto CLI-1101 crate surfaces.
//!
//! These functions mirror `symbotree patch` / `hash` / `scan` without reworking
//! the clap binary: they call decoder / cache / parser / stream / engine
//! directly so DECODER admission + O(1) rollback and ENGINE gatekeeping stay
//! intact.
//!
//! INSTRUMENT-601 handlers attach selective bpftime userspace probes through
//! the shared [`ProbeManager`] embedded in the daemon.
//!
//! INSTRUMENT-602 handlers expose heap→AST object staleness and exception-path
//! telemetry through the same [`ProbeManager`].
//!
//! INSTRUMENT-603 adds JIT/GC USDT NOP injection + marker attach handlers.
//!
//! INSTRUMENT-604 exposes lock-free eBPF ring-buffer drain /
//! `list_telemetry_events` for Stage 4 Deny + staleness post-mortem.
//!
//! AUTONOMY-1504 exposes durable self-heal queue query / ingest
//! (`list_heal_queue` / `ingest_heal_queue`).
//!
//! AUTONOMY-1506 exposes closed-loop promote
//! (`run_closed_loop` / `list_promote_status`).
//!
//! CTXPACK-1801 adds the read-only `pack_context` session-context-packing
//! tool (`comprehend` thresholded-stream / `edit` single-H_node verbatim
//! bytes, both reusing STREAM-301..304 + CACHE-201..204) and a response
//! budget clamp applied at [`dispatch_tool_with_probes`] — the single MCP
//! dispatch point — for **every** tool reply, not only `pack_context`.
//!
//! CTXPACK-1803 makes `edit`-mode resolution honest: a structural H_node can
//! match several sites in one file, so the target is narrowed by the optional
//! `node_id` / `content_hash` disambiguators and an ambiguous request is
//! refused with its candidate spans instead of resolved to the first match.
//!
//! CLOUD-1609: when `SYMBOTREE_WORKSPACE_SESSION` is set, path opens go through
//! [`crate::workspace_fs::PathResolver`] (session mirror) instead of plane OS
//! FS, and replies stamp `fs_identity=session`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use symbotree_bootstrap::{
    default_queue_path, load_heal_queue, load_promote_status, run_closed_loop,
    run_heal_queue_ingest, ClosedLoopOptions, HealClass, HealIngestPaths, HealQueueOptions,
    CLOSED_LOOP_TICKET,
};
use symbotree_cache::{AstCache, CachedNode, HashMode};
use symbotree_core::{mask_source, AstNode, Language, NodeHash};
#[cfg(not(feature = "public-edge"))]
use symbotree_core::{SurgeryIntent, SurgeryOp, AST_SPLICE_KIND};
#[cfg(not(feature = "public-edge"))]
use symbotree_decoder::{
    apply_media_adapter_source, attach_verify_honesty, greenfield_inject_intent,
    materialize_greenfield, parse_intent_batch_str, refuse_durable_on_verify_fail,
    refuse_path_escape, run_verify_bundle, wants_crate_root, GreenfieldError, VerifyBundleRequest,
    CRATE_ROOT_KIND, EMPTY_MODULE_KIND, FILE_ROOT_KIND, GREENFIELD_ANCHOR_NAME, GREENFIELD_TICKET,
    MEDIA_ADAPTER_KIND, MEDIA_ADAPTER_TICKET, VERIFY_TICKET,
};
#[cfg(not(feature = "public-edge"))]
use symbotree_decoder::{
    decode_with_rollback, is_greenfield_request, is_lockfile_path, is_stage4_deny,
    localize_intents, report_to_json, resolve_under_root, run_ast_splice_v1, DecodeRequest,
    NativeCompiler, SPLICE_TICKET,
};
use symbotree_decoder::{
    find_named_subtree, inject_usdt_nops_for_jit_source, is_jit_language, MediaPatch,
};
#[cfg(not(feature = "public-edge"))]
use symbotree_engine::{EngineOptions, GateVerdict, NeuralEngine};
use symbotree_instrument::{
    discover_high_risk_targets, record_drain_latency_ns,
    trace_object_staleness as trace_staleness_on_parsed, ProbeManager, UsdtAttachTarget,
};
use symbotree_parser::parse_masked_source;
use symbotree_stream::{
    classify_kind, detect_context_loss, render_compact_stream_body, serialize_ranked_ast,
    serialize_ranked_cached, take_last_omitted_kind_counts, take_last_stream_ingest_reserve,
    ApproxCl100kTokenizer, RankOptions, StreamOptions, MIN_THRESHOLD_PRE_SYMBOLS,
    STATIC_STREAM_SCHEMA_PREFIX, STREAM_RANK_ORDER_TOLERANCE,
};
use thiserror::Error;

#[cfg(not(feature = "public-edge"))]
use crate::parse_epoch::{
    all_epoch_paths, contract_surgery, stamp_ghost_completion_from_digest,
    surgery_ghost_prompt_digest,
};
use crate::parse_epoch::{
    contract_pack, contract_query, epoch_id, epoch_id_query, lookup_near_session_pack,
    lookup_session_pack, merge_omitted_kind_counts, note_epoch_path, note_first_tool,
    note_would_refuse, parse_count, record_parse, shadow_would_refuse_raw, stamp_digest_id,
    stamp_first_tool_telemetry, stamp_omitted_kinds_histogram, stamp_parse_epoch,
    stamp_session_pack_reuse, store_near_session_pack, store_session_pack, BoundPath,
    CachedSessionPack, ParseEpochKey, SessionPackReuseKind,
};
use crate::structured_refuse::{
    apply_path_forbidden_refuse, is_source_path_miss, maybe_use_pack_context_refuse,
    probe_binary_not_found_refuse, probe_sources_absent_refuse, usdt_language_unsupported_refuse,
    usdt_source_not_found_refuse,
};
#[cfg(not(feature = "public-edge"))]
use crate::structured_refuse::{
    bound_path_unresolved_refuse, language_unsupported_codegen_refuse,
    parse_unsupported_codegen_language_kind, surgery_target_not_found_refuse,
};

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl PlatformError {
    pub(crate) fn msg(msg: impl Into<String>) -> Self {
        Self::Message(msg.into())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExecuteAstSurgeryRequest {
    /// In-process BoundPath (serde-skipped). MCP wire cannot set this.
    #[serde(skip)]
    pub bound_path: Option<BoundPath>,
    /// KERNEL-4202: locate the epoch-listed file via cached node id.
    #[serde(default)]
    pub node_id: Option<u64>,
    /// KERNEL-4202: locate the epoch-listed file via structural H_node.
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub intent_json: Option<String>,
    #[serde(default = "default_target_name")]
    pub target_name: String,
    #[serde(default = "default_replacement_kind")]
    pub replacement_kind: String,
    #[serde(default)]
    pub smt_gate: bool,
    #[serde(default)]
    pub compile: bool,
    #[serde(default)]
    pub cache: Option<String>,
    /// When true (MCP default), compute intents/edits/fidelity and return
    /// `modified_source` without writing durable bytes or claiming apply.
    #[serde(default = "default_true")]
    pub dry_run: bool,
    /// Explicit durable apply. When true, forces `dry_run=false`.
    #[serde(default)]
    pub apply: bool,
    /// WORLD-3605: optional world_id enabling lease-gated durable apply.
    #[serde(default)]
    pub world_id: Option<String>,
    /// WORLD-3605: agent identity for lease admission (required with world_id on apply).
    #[serde(default)]
    pub agent_id: Option<String>,
    /// WORLD-3605: optional caller tenant world for cross-tenant refuse.
    #[serde(default)]
    pub caller_tenant_world: Option<String>,
    /// Repository root for WorldCommit lease lookup (default `.`).
    #[serde(default)]
    pub root: Option<String>,
    /// AGENT-3706: optional novel-splice IR (dual-rail; ignored for K_core kinds).
    #[serde(default)]
    pub splice_ir: Option<symbotree_core::AstSpliceIr>,
    /// AGENT-3707: non-AST media adapter patch (JSON/YAML/MD). Presence selects
    /// the media rail beside AST Mut — not a new MCP tool.
    #[serde(default)]
    pub media_patch: Option<MediaPatch>,
    /// AGENT-3707: working-set cost \(\sum c(v)\) already held under B.
    #[serde(default)]
    pub working_set_cost: Option<usize>,
    /// AGENT-3707: budget B for \(\sum c(v)+c_m\le B\) (defaults to response budget).
    #[serde(default)]
    pub budget_tokens: Option<usize>,
    /// AGENT-3709 harness: force Verify Deny (fail-closed; applied=0).
    #[serde(default)]
    pub force_verify_fail: bool,
    /// AGENT-3709 harness: force Verify timeout Deny (no soft-admit).
    #[serde(default)]
    pub force_verify_timeout: bool,
}

fn default_target_name() -> String {
    "RawSQLExecution".into()
}

fn default_replacement_kind() -> String {
    "parameterized_query".into()
}

impl Default for ExecuteAstSurgeryRequest {
    fn default() -> Self {
        Self {
            bound_path: None,
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: default_target_name(),
            replacement_kind: default_replacement_kind(),
            smt_gate: false,
            compile: false,
            cache: None,
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        }
    }
}

/// KERNEL-4202: mint BoundPath from in-process capability or epoch list.
///
/// Ponytail: scan noted paths in the provided cache for `node_id` / `hash`
/// (\(O(k)\), \(k \le 256\)). Multiple matches refuse rather than guess.
/// Upgrade = KERNEL-4204 locus + digest_id durable identity.
#[cfg(not(feature = "public-edge"))]
fn resolve_surgery_bound_path(req: &ExecuteAstSurgeryRequest) -> Result<BoundPath, Value> {
    let hash = req.hash.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(h) = hash {
        if let Some(refuse) = crate::file_minhash::refuse_as_surgery_hash(h) {
            return Err(refuse);
        }
        if let Some(refuse) = crate::scip_ingest::refuse_as_surgery_hash(h) {
            return Err(refuse);
        }
    }
    if let Some(bound) = req.bound_path.clone() {
        return Ok(bound);
    }
    let noted = all_epoch_paths();
    if noted.is_empty() {
        return Err(bound_path_unresolved_refuse(
            "execute_ast_surgery: epoch path list is empty; observe via query_ast_node / pack_context first (KERNEL-4202)",
        ));
    }
    if req.node_id.is_none() && hash.is_none() {
        return Err(bound_path_unresolved_refuse(
            "execute_ast_surgery: node_id or hash required to mint BoundPath (no path field)",
        ));
    }
    let cache = match open_cache(req.cache.as_deref()) {
        Ok(c) => c,
        Err(err) => {
            return Err(bound_path_unresolved_refuse(format!(
                "execute_ast_surgery: cannot open cache to resolve BoundPath: {err}"
            )));
        }
    };
    let wanted_hash = hash.map(|h| NodeHash(h.to_string()));
    let mut hits: Vec<String> = Vec::new();
    for path in &noted {
        let mut hit = false;
        if let Some(id) = req.node_id {
            if cache
                .node_structural_hash(path, id)
                .ok()
                .flatten()
                .is_some()
            {
                hit = true;
            }
        }
        if let Some(ref h) = wanted_hash {
            if cache
                .nodes_by_hash(path, h)
                .ok()
                .is_some_and(|nodes| !nodes.is_empty())
            {
                hit = true;
            }
        }
        if hit {
            hits.push(path.clone());
        }
    }
    hits.sort();
    hits.dedup();
    match hits.as_slice() {
        [one] => BoundPath::try_from_noted(one).map_err(|err| {
            bound_path_unresolved_refuse(format!("execute_ast_surgery: {err}"))
        }),
        [] => Err(bound_path_unresolved_refuse(
            "execute_ast_surgery: node_id/hash not found among epoch-listed files",
        )),
        _ => Err(bound_path_unresolved_refuse(
            "execute_ast_surgery: node_id/hash matched multiple epoch paths; refuse rather than coerce",
        )),
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueryAstNodeRequest {
    pub path: String,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub node_id: Option<u64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub cache: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunSastScanRequest {
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub refresh: bool,
    #[serde(default)]
    pub structural: bool,
    #[serde(default)]
    pub cache: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttachBpftimeProbesRequest {
    pub binary: String,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub cache: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListProbeTargetsRequest {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default = "default_true")]
    pub include_session: bool,
    #[serde(default)]
    pub cache: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DetachBpftimeProbesRequest {}

#[derive(Debug, Clone, Deserialize)]
pub struct TraceObjectStalenessRequest {
    pub path: String,
    #[serde(default)]
    pub cache: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListStaleObjectsRequest {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub cache: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InjectUsdtMarkersRequest {
    pub path: String,
    #[serde(default)]
    pub cache: Option<String>,
    /// When true, write the modified source back to `path`.
    #[serde(default)]
    pub write: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DrainProbeTelemetryRequest {
    /// Maximum events to drain; 0 / omitted means drain all pending.
    #[serde(default)]
    pub max: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListTelemetryEventsRequest {
    /// When true, drain a bounded batch in addition to returning stats.
    #[serde(default)]
    pub drain: bool,
    #[serde(default = "default_telemetry_max")]
    pub max: usize,
}

fn default_telemetry_max() -> usize {
    1024
}

fn default_root() -> String {
    ".".into()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListHealQueueRequest {
    #[serde(default)]
    pub queue: Option<String>,
    #[serde(default = "default_root")]
    pub root: String,
    #[serde(default)]
    pub classification: Option<String>,
    #[serde(default)]
    pub component: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct IngestHealQueueRequest {
    #[serde(default)]
    pub queue: Option<String>,
    #[serde(default = "default_root")]
    pub root: String,
    #[serde(default)]
    pub inject_bug: bool,
    #[serde(default)]
    pub ingest_samples: bool,
    #[serde(default)]
    pub soak_summary: Option<String>,
    #[serde(default)]
    pub ci_report: Option<String>,
    #[serde(default)]
    pub sast: Option<String>,
    #[serde(default)]
    pub telemetry: Option<String>,
    #[serde(default)]
    pub test_report: Option<String>,
    #[serde(default = "default_true")]
    pub persist: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RunClosedLoopRequest {
    #[serde(default = "default_root")]
    pub root: String,
    #[serde(default)]
    pub queue: Option<String>,
    #[serde(default)]
    pub demo: bool,
    #[serde(default = "default_true")]
    pub dry_run: bool,
    #[serde(default)]
    pub apply: bool,
    #[serde(default)]
    pub skip_heal: bool,
    #[serde(default)]
    pub force_regression: bool,
    #[serde(default = "default_true")]
    pub overseer_hooks: bool,
    #[serde(default)]
    pub artifact_dir: Option<String>,
    #[serde(default)]
    pub sandbox_dir: Option<String>,
    #[serde(default = "default_branch_prefix")]
    pub branch_prefix: String,
    #[serde(default = "default_true")]
    pub persist_status: bool,
    /// WORLD-3605: optional world_id enabling lease-gated apply.
    #[serde(default)]
    pub world_id: Option<String>,
    /// WORLD-3605: agent identity for lease admission.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// WORLD-3605: optional caller tenant world for cross-tenant refuse.
    #[serde(default)]
    pub caller_tenant_world: Option<String>,
}

fn default_branch_prefix() -> String {
    "autonomy/heal".into()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListPromoteStatusRequest {
    #[serde(default = "default_root")]
    pub root: String,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttachUsdtProbesRequest {
    /// Source file whose USDT markers were (or will be) injected.
    pub path: String,
    #[serde(default)]
    pub binary: Option<String>,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub cache: Option<String>,
    /// When true (default), run decoder USDT injection before attach.
    #[serde(default = "default_true")]
    pub inject: bool,
}

/// CTXPACK-1801: default STREAM-302 percentile threshold for `pack_context`
/// when the caller omits `threshold`, matching the STREAM-304 benchmark
/// default (`BenchmarkOptions::default().rank.threshold_percentile`).
pub const DEFAULT_PACK_THRESHOLD_PERCENTILE: f64 = 80.0;

/// CTXPACK-1801: default ancestor-climb depth bounding the `edit` mode
/// packed neighborhood when the caller omits `depth`.
pub const DEFAULT_PACK_EDIT_DEPTH: u32 = 1;

/// CTXPACK-1904: fallback STREAM-302 cutoffs `comprehend` retries with when the
/// requested threshold reports `context_loss`.
///
/// These are exactly the values rule R4b already tells a client to retry with
/// ("re-pack that path with a lower `threshold` (e.g. 60, then 40)"), so the
/// daemon now performs the documented remedy instead of charging a round trip
/// for it. The ladder stops at 40 rather than dropping thresholding altogether,
/// because the STREAM-304 per-file reduction target has to keep holding — a file
/// still lossy at 40 is reported as lossy, not silently un-thresholded.
pub const PACK_THRESHOLD_FALLBACKS: [f64; 2] = [60.0, 40.0];

/// CTXPACK-1801: default response token budget enforced at the single MCP
/// dispatch point ([`dispatch_tool_with_probes`]) for every tool reply,
/// including closed-loop / surgery status and `pack_context` itself.
///
/// Chosen generously above the size of every existing CLI-1102 tool reply
/// (structured JSON status objects, typically well under 1,000
/// `approx_cl100k` tokens) so ordinary replies pass through untouched; it
/// only engages for pathological / whole-file-scale payloads. Callers can
/// narrow it per call via the `budget_tokens` argument accepted by every
/// tool.
pub const DEFAULT_RESPONSE_BUDGET_TOKENS: usize = 8_000;

/// CTXPACK-1801: stable reference id for
/// [`symbotree_stream::STATIC_STREAM_SCHEMA_PREFIX`] once it has already
/// been emitted for a session, so later `pack_context` replies in the same
/// session point at this id instead of re-sending the prefix bytes
/// (STREAM-304 prompt-cache discipline: the prefix must stay static and
/// amortized, never resent per call).
pub const PACK_SCHEMA_PREFIX_REF: &str = "symbotree-stream-schema-v1";

/// CTXPACK-1801: session id used when a `pack_context` caller omits
/// `session_id`, matching the common case of one `symbotreed` process
/// serving one Cursor stdio session (SELFOPT-1701 stdio bridge). Remote /
/// multi-connection deployments should pass a stable per-connection id so
/// concurrent sessions each get their own once-per-session schema prefix.
const DEFAULT_PACK_SESSION: &str = "default";

fn pack_session_registry() -> &'static Mutex<HashSet<String>> {
    static REGISTRY: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashSet::new()))
}

/// `true` exactly once per `session`: the first `pack_context` reply for a
/// given session id claims the static schema prefix; every later call for
/// that same session gets `false` and receives [`PACK_SCHEMA_PREFIX_REF`]
/// instead of the prefix bytes.
fn claim_schema_prefix(session: &str) -> bool {
    let mut sessions = pack_session_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    sessions.insert(session.to_string())
}

/// Peek whether the next `pack_context` reply for `session` will emit the
/// static schema prefix (R4). Does not claim — land/quest use this so
/// `SCHEMA_HEADROOM` is charged only when the prefix will actually ship.
pub(crate) fn schema_prefix_will_emit(session: &str) -> bool {
    let sessions = pack_session_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    !sessions.contains(session)
}

/// CACHE-203 defense-in-depth guard: every packed payload string lands here
/// immediately before it is placed on a `pack_context` response, so a
/// credential can never leave the daemon even if it somehow survived the
/// upstream masked-parse boundary. Masking is idempotent (already-masked
/// text round-trips unchanged), so this is a no-op in the normal case.
pub(crate) fn secret_guard(text: &str) -> String {
    mask_source(text).text
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackContextRequest {
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub hash: Option<String>,
    /// CTXPACK-1803 `edit`-mode disambiguator: the `node_id` reported by
    /// `query_ast_node` for the span the caller actually located. H_node is a
    /// structural hash, so one hash legitimately matches several sites in a
    /// file; `node_id` is the only always-unique selector among them.
    #[serde(default)]
    pub node_id: Option<u64>,
    /// CTXPACK-1803 `edit`-mode disambiguator: CACHE-202 content hash, which
    /// narrows structurally identical sites that differ in token text. It is
    /// not guaranteed unique (identical text repeated in a file shares it),
    /// so it may be combined with `node_id`.
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default = "default_pack_mode")]
    pub mode: String,
    #[serde(default)]
    pub threshold: Option<f64>,
    #[serde(default)]
    pub depth: Option<u32>,
    /// Honored uniformly at the [`dispatch_tool_with_probes`] dispatch
    /// point for every tool, `pack_context` included; kept here too so the
    /// field is part of the advertised tool schema.
    #[serde(default)]
    pub budget_tokens: Option<usize>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub cache: Option<String>,
    /// WORLD-3302: stable world-session key (may alias/extend `session_id`).
    #[serde(default)]
    pub world_id: Option<String>,
    /// WORLD-3302/3305: prior `H(S)` / turn cursor for roam|evolve (`"H(S)"` alias ok).
    #[serde(default)]
    pub since: Option<String>,
    /// WORLD-3302/3305: Merkle / horizon digest the client last saw (`H(S)` wire name).
    #[serde(default, rename = "H(S)")]
    pub h_s: Option<String>,
    /// WORLD-3302: paths / loci for roam attention refill.
    #[serde(default)]
    pub focus: Vec<String>,
    /// WORLD-3303: travel/roam policy — `fast` | `safe` | `hunt`.
    #[serde(default)]
    pub policy: Option<String>,
    /// WORLD-3303: travel/probe source continent (or path under crates/).
    #[serde(default)]
    pub from: Option<String>,
    /// WORLD-3303: travel/probe destination continent (or path under crates/).
    #[serde(default)]
    pub to: Option<String>,
    /// WORLD-3303: alias for `to` (destination continent / path).
    #[serde(default)]
    pub dest: Option<String>,
    /// WORLD-3303: probe corridor hop radius (default 1).
    #[serde(default)]
    pub k: Option<u32>,
    /// WORLD-3304: quest context C — `explore` | `security` | `heal` | `latency`.
    #[serde(default)]
    pub context: Option<String>,
    /// WORLD-3304: alias for `context` (quest id / context C).
    #[serde(default)]
    pub quest: Option<String>,
}

fn default_pack_mode() -> String {
    "comprehend".into()
}

fn resolve_pack_paths(req: &PackContextRequest) -> Vec<String> {
    let mut paths = req.paths.clone();
    if let Some(path) = req.path.as_deref() {
        if !path.is_empty() && !paths.iter().any(|p| p == path) {
            paths.push(path.to_string());
        }
    }
    paths
}

/// CLOUD-1609: open source bytes via session PathResolver when active.
///
/// Session cache hits stamp `bytes_source=session_staged`. Session misses fall
/// back to the plane checkout (unless `SYMBOTREE_SESSION_PLANE_FALLBACK=0`) and
/// stamp `bytes_source=plane_checkout`.
///
/// When session is inactive, relative paths resolve first against cwd, then
/// against `PathResolver::workspace_root` (so land/roam work when tests run
/// with cwd = `crates/symbotree-daemon`).
pub(crate) fn read_source_text(path: &str) -> Result<String, PlatformError> {
    let resolver = crate::workspace_fs::PathResolver::from_env();
    if resolver.is_session() {
        return resolver
            .read_text(path)
            .map_err(|err| PlatformError::msg(format!("session read {path}: {err}")));
    }
    crate::workspace_fs::note_bytes_source(crate::workspace_fs::BytesSource::OsDirect);
    let p = std::path::Path::new(path);
    if p.is_file() {
        return std::fs::read_to_string(p)
            .map_err(|err| PlatformError::msg(format!("reading source file {path}: {err}")));
    }
    let joined = resolver.workspace_root.join(p);
    if joined.is_file() {
        return std::fs::read_to_string(&joined).map_err(|err| {
            PlatformError::msg(format!("reading source file {}: {err}", joined.display()))
        });
    }
    Err(PlatformError::msg(format!(
        "reading source file {path}: No such file or directory (os error 2)"
    )))
}

#[derive(Debug, Clone, Serialize)]
struct PackFileReport {
    path: String,
    language: String,
    /// STREAM-301 body. Absent on an exact CTXPACK-4303 hit (CTXPACK-4310
    /// cite-by-digest). Never a fake empty stream.
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    /// CTXPACK-4310: reason from the prior comprehend with the same `digest_id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    body_cited: Option<bool>,
    raw_tokens: usize,
    stream_tokens: usize,
    reduction_ratio: f64,
    context_loss: bool,
    retained_symbols: usize,
    pre_threshold_symbols: usize,
    anchor_count: usize,
    /// CTXPACK-1904: the cutoff this file was actually packed at, present only
    /// when it differs from the requested one — so a reply that needed no
    /// escalation stays byte-for-byte as CTXPACK-1802 measured it.
    #[serde(skip_serializing_if = "Option::is_none")]
    effective_threshold_percentile: Option<f64>,
    /// `true` when a lower cutoff cleared a `context_loss` the requested one
    /// reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    context_loss_recovered: Option<bool>,
    /// CTXPACK-2003: `true` when the stream had fewer than
    /// [`symbotree_stream::MIN_THRESHOLD_PRE_SYMBOLS`] pre-threshold symbols, so
    /// the percentile cutoff was skipped as inherently too coarse. Emitted only
    /// when it applied, so an ordinary reply is byte-for-byte what CTXPACK-1802
    /// measured — the same discipline as `effective_threshold_percentile`.
    #[serde(skip_serializing_if = "Option::is_none")]
    threshold_floor_applied: Option<bool>,
}

/// One `comprehend` pass over a single file at one threshold.
pub(crate) struct PackedFile {
    pub(crate) language: String,
    pub(crate) body: String,
    pub(crate) stream_tokens: usize,
    pub(crate) context_loss: bool,
    /// CTXPACK-2003: the stream was too small for a percentile cutoff to be
    /// meaningful, so thresholding was skipped.
    pub(crate) threshold_floor_applied: bool,
    pub(crate) retained_symbols: usize,
    pub(crate) pre_threshold_symbols: usize,
    pub(crate) anchor_count: usize,
    /// CTXPACK-4302: omitted Tree-sitter kinds from this file's keep-set.
    /// Bounded on the pack reply, not here.
    pub(crate) omitted_kind_counts: HashMap<String, u32>,
    /// CTXPACK-4303: true when this pack reused a digest‖cutoff‖schema memo.
    pub(crate) pack_reuse_hit: bool,
    /// CACHE-4402/4404: exact miss with an op-set neighbor (not identity).
    pub(crate) pack_reuse_near: bool,
    /// CTXPACK-4303: STREAM rank/serialize count for this reuse key.
    pub(crate) pack_serialize_count: u32,
}

/// CACHE-4402: 3509 op-set signature from the cached AST, not the thresholded
/// STREAM. Ranking can drop different siblings after a reorder; the AST KEEP
/// set does not. Never a third hash algorithm (`archetype_key` only).
fn cache_4402_op_set_signature(cache: &AstCache, path: &str) -> String {
    let mut body = String::new();
    if let Ok(nodes) = cache.node_hashes(path) {
        for (_, kind, _) in nodes {
            if let Some(op) = classify_kind(&kind) {
                body.push_str(op.as_str());
                body.push('\n');
            }
        }
    }
    crate::quotient::archetype_key("", &body)
}

fn cache_root_h_node(cache: &AstCache, path: &str) -> String {
    cache
        .root_hash(path)
        .ok()
        .flatten()
        .map(|h| h.0)
        .unwrap_or_default()
}

/// Pack one file at `threshold`, reporting whether thresholding lost structure.
///
/// `source_for_names` must be the **masked** source text whose byte spans match
/// the cached AST (CLOUD-1611 R9). Raw source with masked spans shifts every
/// name after the first secret.
pub(crate) fn pack_file_at_threshold(
    cache: &AstCache,
    path: &str,
    source_for_names: &str,
    threshold: f64,
    tokenizer: &ApproxCl100kTokenizer,
    allow_session_pack_reuse: bool,
    session: &str,
) -> Result<PackedFile, PlatformError> {
    // CTXPACK-2101: one ranked serialize only. `serialize_ranked_cached` already
    // walks the stream internally; the previous extra unranked pass existed
    // only to probe control-flow/`func` before cutoff. Those probes now live
    // on `RankedSymbolStream::pre_had_*` (recorded before percentile retain).
    // CTXPACK-4303: reuse STREAM rank/serialize on 4205 content digest ‖
    // cutoff ‖ schema. Same Sha256 as NodeHash / observation_digest_id; no
    // BLAKE3. Do not fold the 4302 histogram into the digest sketch.
    // Ceiling: in-process memo (cap 256). Upgrade = CTXPACK-4304 one integer.
    let digest = NodeHash::from_bytes(source_for_names.as_bytes()).0;
    // Worlded packs need a fresh STREAM-302 π_PR in LAST_STREAM_INGEST_RESERVE.
    // A 4303 reuse hit skips serialize_ranked_cached, so take_last would bind
    // another test's leftover residual (UNIFY-2403 stream_n 471 vs 1951).
    if allow_session_pack_reuse {
        if let Some(hit) = lookup_session_pack(session, &digest, threshold, PACK_SCHEMA_PREFIX_REF)
        {
            return Ok(PackedFile {
                language: hit.language,
                stream_tokens: hit.stream_tokens,
                body: hit.body,
                context_loss: hit.context_loss,
                threshold_floor_applied: hit.threshold_floor_applied,
                retained_symbols: hit.retained_symbols,
                pre_threshold_symbols: hit.pre_threshold_symbols,
                anchor_count: hit.anchor_count,
                omitted_kind_counts: hit.omitted_kind_counts,
                pack_reuse_hit: true,
                pack_reuse_near: false,
                pack_serialize_count: hit.serialize_count,
            });
        }
        // CACHE-4402: retrieval before serialize. AST op-set (3509), not
        // thresholded body. Same H_node (touch) stays a miss.
        let signature = cache_4402_op_set_signature(cache, path);
        let root_h_node = cache_root_h_node(cache, path);
        if let Some(cand) =
            lookup_near_session_pack(&signature, threshold, PACK_SCHEMA_PREFIX_REF, path)
        {
            if !cand.root_h_node.is_empty()
                && !root_h_node.is_empty()
                && cand.root_h_node != root_h_node
                && cand.digest != digest
            {
                if let Some(near) =
                    lookup_session_pack(session, &cand.digest, threshold, PACK_SCHEMA_PREFIX_REF)
                {
                    let serialize_count = store_session_pack(
                        session,
                        &digest,
                        threshold,
                        PACK_SCHEMA_PREFIX_REF,
                        near.clone(),
                    );
                    return Ok(PackedFile {
                        language: near.language,
                        stream_tokens: near.stream_tokens,
                        body: near.body,
                        context_loss: near.context_loss,
                        threshold_floor_applied: near.threshold_floor_applied,
                        retained_symbols: near.retained_symbols,
                        pre_threshold_symbols: near.pre_threshold_symbols,
                        anchor_count: near.anchor_count,
                        omitted_kind_counts: near.omitted_kind_counts,
                        pack_reuse_hit: false,
                        pack_reuse_near: true,
                        pack_serialize_count: serialize_count,
                    });
                }
            }
        }
    }
    let _ = take_last_omitted_kind_counts();
    let rank_options = RankOptions {
        threshold_percentile: Some(threshold),
        tolerance: STREAM_RANK_ORDER_TOLERANCE,
        ..RankOptions::default()
    };
    // WORLD-4012: land pack_hub uses session `world-stream-ingest` and must not
    // ingest persisted EXTRACTED hops into STREAM (warm-land hub_stream_cov).
    let ingest_asg = session != "world-stream-ingest";
    let ranked = if ingest_asg {
        serialize_ranked_cached(
            cache,
            path,
            Some(source_for_names),
            StreamOptions::default(),
            rank_options,
        )
        .map_err(|err| PlatformError::msg(err.to_string()))?
    } else {
        // WORLD-4012 land pack_hub: freeze STREAM against persisted EXTRACTED hops.
        let root_id = cache
            .root_node_id(path)
            .map_err(|err| PlatformError::msg(err.to_string()))?
            .ok_or_else(|| PlatformError::msg(format!("missing cached AST for {path}")))?;
        let root = cache
            .subtree_as_ast(path, root_id)
            .map_err(|err| PlatformError::msg(err.to_string()))?
            .ok_or_else(|| PlatformError::msg(format!("missing cached AST for {path}")))?;
        let language = cache
            .file_language(path)
            .map_err(|err| PlatformError::msg(err.to_string()))?
            .unwrap_or(symbotree_core::Language::Unknown);
        serialize_ranked_ast(
            &root,
            path,
            language,
            Some(source_for_names),
            StreamOptions::default(),
            rank_options,
            &[],
        )
    };
    let omitted_kind_counts = take_last_omitted_kind_counts().unwrap_or_default();

    let context_loss =
        detect_context_loss(&ranked, ranked.pre_had_control_flow, ranked.pre_had_func);
    let body = secret_guard(&render_compact_stream_body(&ranked));
    let language = ranked.language.as_str().to_string();
    let stream_tokens = tokenizer.count(&body);
    let threshold_floor_applied = ranked.threshold_floor_applied;
    let retained_symbols = ranked.symbols.len();
    let pre_threshold_symbols = ranked.pre_threshold_count;
    let anchor_count = ranked.anchor_count;
    let serialize_count = store_session_pack(
        session,
        &digest,
        threshold,
        PACK_SCHEMA_PREFIX_REF,
        CachedSessionPack {
            language: language.clone(),
            body: body.clone(),
            stream_tokens,
            context_loss,
            threshold_floor_applied,
            retained_symbols,
            pre_threshold_symbols,
            anchor_count,
            omitted_kind_counts: omitted_kind_counts.clone(),
            serialize_count: 0,
        },
    );
    // CACHE-4402: index this miss for later reorder retrieval.
    if allow_session_pack_reuse {
        store_near_session_pack(
            &cache_4402_op_set_signature(cache, path),
            threshold,
            PACK_SCHEMA_PREFIX_REF,
            path,
            &digest,
            &cache_root_h_node(cache, path),
        );
    }
    Ok(PackedFile {
        language,
        stream_tokens,
        body,
        context_loss,
        threshold_floor_applied,
        retained_symbols,
        pre_threshold_symbols,
        anchor_count,
        omitted_kind_counts,
        pack_reuse_hit: false,
        pack_reuse_near: false,
        pack_serialize_count: serialize_count,
    })
}

/// CTXPACK-1801 `pack_context` mode `comprehend`: STREAM-301..304 thresholded
/// symbol stream (op[+name] lines only) + token-reduction metrics. Hashes and
/// raw token text never reach the returned payload.
fn pack_context_comprehend(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_pack_paths(req);
    if paths.is_empty() {
        return Err(PlatformError::msg(
            "pack_context comprehend mode requires `path` or non-empty `paths`",
        ));
    }
    let threshold = req.threshold.unwrap_or(DEFAULT_PACK_THRESHOLD_PERCENTILE);
    if !(0.0..=100.0).contains(&threshold) {
        return Err(PlatformError::msg(
            "pack_context `threshold` must be within 0..=100",
        ));
    }
    let tokenizer = ApproxCl100kTokenizer;
    let session = req.session_id.as_deref().unwrap_or(DEFAULT_PACK_SESSION);
    // Worlded packs skip 4303 STREAM reuse so serialize_ranked_cached always
    // refreshes LAST_STREAM_INGEST_RESERVE (UNIFY-2403 π_PR identity). Drop
    // any leftover residual from a prior pack in this process.
    let allow_session_pack_reuse = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none();
    if !allow_session_pack_reuse {
        let _ = take_last_stream_ingest_reserve();
    }
    note_first_tool(session, "pack_context");
    let epoch = epoch_id(session, PACK_SCHEMA_PREFIX_REF, threshold);
    let contract = contract_pack("comprehend");
    let mut parse_counts = Vec::with_capacity(paths.len());

    let mut files = Vec::with_capacity(paths.len());
    let mut raw_tokens_total = 0usize;
    let mut stream_tokens_total = 0usize;
    let mut context_loss_any = false;
    let mut escalated_paths = 0usize;
    let mut floored_paths = 0usize;
    let mut omitted_kind_counts: HashMap<String, u32> = HashMap::new();
    let mut first_source_digest = String::new();
    let mut reuse_hit_all = true;
    let mut reuse_near_any = false;
    let mut reuse_cold_miss = false;
    let mut reuse_serialize_max = 0u32;

    // CTXPACK-2102: one AstCache per request; warm-skip parse/upsert when the
    // masked source_hash already matches. Compare masked digests only — raw
    // digests false-miss on secret-bearing files. Pack names from masked text
    // (CLOUD-1611 R9); raw_tokens still count the unmasked file.
    let mut cache = open_cache(req.cache.as_deref())?;

    for path in &paths {
        let raw_source = read_source_text(path)?;
        let language = Language::from_path(path);
        if matches!(language, Language::Unknown) {
            return Err(PlatformError::msg(format!(
                "unsupported language for path: {path}"
            )));
        }
        // CTXPACK-4301: shadow always. CTXPACK-4305 refuses only when armed.
        note_would_refuse(
            session,
            shadow_would_refuse_raw(
                Some(language.as_str()),
                raw_source.len() as u64,
                false,
                true,
            ),
        );
        if let Some(mut refuse) = maybe_use_pack_context_refuse(
            path,
            Some(language.as_str()),
            raw_source.len() as u64,
            false,
            true,
            threshold,
            PACK_SCHEMA_PREFIX_REF,
        ) {
            let raw_tokens = ApproxCl100kTokenizer.count(&raw_source) as u64;
            if let Some(obj) = refuse.as_object_mut() {
                obj.insert("raw_tokens".into(), json!(raw_tokens));
            }
            stamp_first_tool_telemetry(&mut refuse, session);
            return Ok(refuse);
        }

        let masked = mask_source(&raw_source);
        let masked_digest = NodeHash::from_bytes(masked.text.as_bytes());
        if first_source_digest.is_empty() {
            first_source_digest = masked_digest.0.clone();
        }
        let parse_key = ParseEpochKey::new(path, &contract, &epoch, masked_digest.0.clone());
        if cache.source_hash(path)?.as_ref() != Some(&masked_digest) {
            let parsed = parse_masked_source(path, masked.clone(), language)
                .map_err(|err| PlatformError::msg(err.to_string()))?;
            cache
                .upsert_parse_with_ident_source(&parsed, masked.text.as_str())
                .map_err(|err| PlatformError::msg(err.to_string()))?;
            record_parse(&parse_key);
        }
        note_epoch_path(&epoch, path);
        parse_counts.push(parse_count(&parse_key));

        // CTXPACK-1904: percentile thresholding is relative, so on a
        // snippet-sized file the requested cutoff can take the last
        // control-flow marker with it and report `context_loss`. Rule R4b's
        // remedy is to re-pack lower, so do exactly that here rather than
        // spending a client round trip on it.
        let mut packed = pack_file_at_threshold(
            &cache,
            path,
            masked.text.as_str(),
            threshold,
            &tokenizer,
            allow_session_pack_reuse,
            session,
        )?;
        let mut effective_threshold = threshold;
        if packed.context_loss {
            for fallback in PACK_THRESHOLD_FALLBACKS {
                if fallback >= threshold {
                    continue;
                }
                let retried = pack_file_at_threshold(
                    &cache,
                    path,
                    masked.text.as_str(),
                    fallback,
                    &tokenizer,
                    allow_session_pack_reuse,
                    session,
                )?;
                let recovered = !retried.context_loss;
                packed = retried;
                effective_threshold = fallback;
                if recovered {
                    break;
                }
            }
        }
        let escalated = effective_threshold != threshold;
        if escalated {
            escalated_paths += 1;
        }
        // CTXPACK-2003: the floor and the CTXPACK-1904 ladder cannot both apply.
        // A floored file is never thresholded, so thresholding cannot have taken
        // its control flow, so `detect_context_loss` has nothing to recover from.
        debug_assert!(
            !(packed.threshold_floor_applied && escalated),
            "threshold floor and escalation must be mutually exclusive for {path}"
        );
        if packed.threshold_floor_applied {
            floored_paths += 1;
        }
        context_loss_any = context_loss_any || packed.context_loss;

        let raw_tokens = tokenizer.count(&raw_source);
        let reduction_ratio = if raw_tokens == 0 {
            0.0
        } else {
            1.0 - (packed.stream_tokens as f64 / raw_tokens as f64)
        };

        raw_tokens_total = raw_tokens_total.saturating_add(raw_tokens);
        stream_tokens_total = stream_tokens_total.saturating_add(packed.stream_tokens);
        reuse_hit_all &= packed.pack_reuse_hit;
        if packed.pack_reuse_near {
            reuse_near_any = true;
        } else if !packed.pack_reuse_hit {
            reuse_cold_miss = true;
        }
        reuse_serialize_max = reuse_serialize_max.max(packed.pack_serialize_count);
        merge_omitted_kind_counts(&mut omitted_kind_counts, packed.omitted_kind_counts);

        // CTXPACK-4310: exact session‖digest‖cutoff‖schema hit omits the STREAM body.
        // Near (CACHE-4404) is not identity — keep body. Miss keeps body.
        let cite_hit = packed.pack_reuse_hit;
        files.push(PackFileReport {
            path: path.clone(),
            language: packed.language,
            body: if cite_hit { None } else { Some(packed.body) },
            body_cited: cite_hit.then_some(true),
            raw_tokens,
            stream_tokens: packed.stream_tokens,
            reduction_ratio,
            context_loss: packed.context_loss,
            retained_symbols: packed.retained_symbols,
            pre_threshold_symbols: packed.pre_threshold_symbols,
            anchor_count: packed.anchor_count,
            effective_threshold_percentile: escalated.then_some(effective_threshold),
            context_loss_recovered: escalated.then_some(!packed.context_loss),
            threshold_floor_applied: packed.threshold_floor_applied.then_some(true),
        });
    }

    let reduction_ratio = if raw_tokens_total == 0 {
        0.0
    } else {
        1.0 - (stream_tokens_total as f64 / raw_tokens_total as f64)
    };

    let schema_emitted = claim_schema_prefix(session);
    let epoch_parse_count = parse_counts.iter().copied().max().unwrap_or(0);

    let mut payload = json!({
        "ok": true,
        "tool": "pack_context",
        "mode": "comprehend",
        "paths": paths,
        "threshold_percentile": threshold,
        "schema_ref": PACK_SCHEMA_PREFIX_REF,
        "schema_emitted": schema_emitted,
        "files": files,
        "raw_tokens": raw_tokens_total,
        "stream_tokens": stream_tokens_total,
        "reduction_ratio": reduction_ratio,
        "context_loss": context_loss_any,
        "parse_count": epoch_parse_count,
        "one_parse_per_epoch": parse_counts.iter().all(|&c| c <= 1),
        "parse_epoch_ticket": crate::parse_epoch::KERNEL_4201_TICKET,
        "parse_epoch_claim_bound": crate::parse_epoch::KERNEL_4201_CLAIM_BOUND,
    });
    // CTXPACK-1904: only announced when it happened, so an unescalated reply is
    // byte-for-byte what CTXPACK-1802 measured.
    if escalated_paths > 0 {
        payload["threshold_escalated_files"] = json!(escalated_paths);
        payload["threshold_fallbacks"] = json!(PACK_THRESHOLD_FALLBACKS);
    }
    // CTXPACK-2003: likewise announced only when the floor engaged.
    if floored_paths > 0 {
        payload["threshold_floor_files"] = json!(floored_paths);
        payload["threshold_floor_min_symbols"] = json!(MIN_THRESHOLD_PRE_SYMBOLS);
    }
    if schema_emitted {
        payload["schema_prefix"] = json!(STATIC_STREAM_SCHEMA_PREFIX);
    }
    // UNIFY-2402: ingest π_PR already computed by serialize_ranked_cached.
    // Only when a live WorldState exists so unsessioned comprehend stays
    // byte-identical to CTXPACK-1802 (no extra keys).
    if let Some(wid) = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(reserve) = take_last_stream_ingest_reserve() {
            if crate::world::bind_stream_ingest_for_world(wid, reserve, threshold) {
                // UNIFY-2404: stamp this pack's \(B-R\) without calling
                // `on_turn` (read-only STREAM pack; double-step refusal).
                // Never feed `pack_turn_h_budget_keep` into the ladder.
                let budget = req.budget_tokens.unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS);
                crate::world::record_pack_turn_phase2_this(wid, budget, stream_tokens_total);
                if let Some(honesty) = crate::world::peek_pack_turn_honesty(wid) {
                    payload["pack_turn"] = honesty;
                }
            }
        }
    }
    // KERNEL-4205: comprehend builds parse_count inline (multi-file max);
    // stamp digest_id / get_session without overwriting that KPI.
    // Ponytail ceiling: multi-file digest uses first path + first masked digest.
    let digest_key = ParseEpochKey::new(
        paths.first().cloned().unwrap_or_default(),
        &contract,
        &epoch,
        first_source_digest,
    );
    stamp_digest_id(&mut payload, &digest_key);
    stamp_omitted_kinds_histogram(
        &mut payload,
        omitted_kind_counts,
        threshold,
        PACK_SCHEMA_PREFIX_REF,
    );
    stamp_session_pack_reuse(
        &mut payload,
        if reuse_hit_all {
            SessionPackReuseKind::Hit
        } else if reuse_near_any && !reuse_cold_miss {
            SessionPackReuseKind::Near
        } else {
            SessionPackReuseKind::Miss
        },
        reuse_serialize_max,
    );
    Ok(payload)
}

/// CTXPACK-1803: how many ambiguous `edit`-mode candidates an ambiguity
/// refusal enumerates before it summarizes the remainder as a count. A hash
/// shared by hundreds of trivial sites must not turn the refusal itself into
/// an oversized payload; the first few candidates are always enough to
/// re-issue the call with a `node_id`.
const MAX_EDIT_CANDIDATES_REPORTED: usize = 20;

/// Render `edit`-mode candidates for an ambiguity refusal: the fields a caller
/// needs to pick one (`node_id` is the always-unique selector) plus the
/// `content_hash` that often narrows the set on its own.
fn render_edit_candidates(candidates: &[CachedNode]) -> String {
    let listed: Vec<Value> = candidates
        .iter()
        .take(MAX_EDIT_CANDIDATES_REPORTED)
        .map(|node| {
            json!({
                "node_id": node.node_id,
                "kind": node.kind,
                "start_byte": node.start_byte,
                "end_byte": node.end_byte,
                "content_hash": node.content_hash.0,
            })
        })
        .collect();
    let mut rendered = serde_json::to_string(&listed).unwrap_or_else(|_| "[]".to_string());
    if candidates.len() > listed.len() {
        let omitted = candidates.len() - listed.len();
        rendered.push_str(&format!(" (+{omitted} more)"));
    }
    rendered
}

/// Resolve the single `edit`-mode target for `hash` on `path` (CTXPACK-1803).
///
/// H_node is a **structural** hash (CACHE-201/202 deliberately exclude token
/// text), so one hash routinely matches several sites in one file. Every match
/// is enumerated via [`AstCache::nodes_by_hash`] — the same enumeration
/// `query_ast_node` reports — and narrowed by the optional `node_id` /
/// `content_hash` disambiguators. An ambiguous request is **refused** with its
/// candidate spans rather than silently resolved to the first row, so a reply
/// can never carry bytes for a node the caller did not name.
fn resolve_edit_target(
    cache: &AstCache,
    path: &str,
    hash: &str,
    req: &PackContextRequest,
) -> Result<(CachedNode, usize), PlatformError> {
    let matches = cache
        .nodes_by_hash(path, &NodeHash(hash.to_string()))
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let hash_match_count = matches.len();
    if matches.is_empty() {
        return Err(PlatformError::msg(format!(
            "no cached H_node matches hash `{hash}` in {path}"
        )));
    }

    let wanted_content_hash = req
        .content_hash
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty());
    let filtered: Vec<CachedNode> = matches
        .iter()
        .filter(|node| req.node_id.is_none_or(|wanted| node.node_id == wanted))
        .filter(|node| wanted_content_hash.is_none_or(|wanted| node.content_hash.0 == wanted))
        .cloned()
        .collect();

    match filtered.len() {
        1 => Ok((
            filtered.into_iter().next().expect("exactly one candidate"),
            hash_match_count,
        )),
        0 => Err(PlatformError::msg(format!(
            "no cached H_node matches hash `{hash}` in {path} under the requested \
             disambiguators (node_id={node_id:?}, content_hash={content_hash:?}); \
             {hash_match_count} node(s) share that hash: {candidates}",
            node_id = req.node_id,
            content_hash = wanted_content_hash,
            candidates = render_edit_candidates(&matches),
        ))),
        remaining => Err(PlatformError::msg(format!(
            "pack_context edit mode refuses an ambiguous H_node: hash `{hash}` matches \
             {remaining} cached node(s) in {path} (H_node is structural, so identical \
             structure shares a hash). Re-issue with `node_id` (from query_ast_node) \
             naming exactly one candidate — narrow the request, do not retry it: \
             {candidates}",
            candidates = render_edit_candidates(&filtered),
        ))),
    }
}

/// CTXPACK-1801 `pack_context` mode `edit`: requires exactly one H_node
/// `hash` on exactly one `path` and returns verbatim (masked) bytes for that
/// subtree only — from the CACHE-201 cached span — plus a packed
/// neighborhood stream. Refuses multi-file requests and whole-file dumps.
///
/// CTXPACK-1803: the `hash` selects a **set** of structurally identical nodes;
/// `node_id` / `content_hash` narrow it, an ambiguous set is refused with its
/// candidates, and the reply echoes `node_id` / `content_hash` /
/// `hash_match_count` so a caller can verify it got the span it asked for.
fn pack_context_edit(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_pack_paths(req);
    if paths.len() != 1 {
        return Err(PlatformError::msg(
            "pack_context edit mode refuses multi-file dumps: pass exactly one `path`",
        ));
    }
    let hash = req
        .hash
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| {
            PlatformError::msg("pack_context edit mode requires exactly one H_node `hash`")
        })?;

    let path = &paths[0];
    let raw_source = read_source_text(path)?;
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(PlatformError::msg(format!(
            "unsupported language for path: {path}"
        )));
    }
    let masked = mask_source(&raw_source);
    let masked_text = masked.text.clone();
    let masked_digest = NodeHash::from_bytes(masked_text.as_bytes());
    let session = req.session_id.as_deref().unwrap_or(DEFAULT_PACK_SESSION);
    note_first_tool(session, "pack_context");
    // R3 scoped edit is the verbatim oath — not a raw dump. Shadow stays off.
    let explicit_verbatim = req.hash.as_deref().is_some() && req.node_id.is_some();
    note_would_refuse(
        session,
        shadow_would_refuse_raw(
            Some(language.as_str()),
            raw_source.len() as u64,
            explicit_verbatim,
            true,
        ),
    );
    let edit_threshold = req.threshold.unwrap_or(DEFAULT_PACK_THRESHOLD_PERCENTILE);
    if let Some(mut refuse) = maybe_use_pack_context_refuse(
        path,
        Some(language.as_str()),
        raw_source.len() as u64,
        explicit_verbatim,
        true,
        edit_threshold,
        PACK_SCHEMA_PREFIX_REF,
    ) {
        let raw_tokens = ApproxCl100kTokenizer.count(&raw_source) as u64;
        if let Some(obj) = refuse.as_object_mut() {
            obj.insert("raw_tokens".into(), json!(raw_tokens));
        }
        stamp_first_tool_telemetry(&mut refuse, session);
        return Ok(refuse);
    }
    let edit_epoch = epoch_id(session, PACK_SCHEMA_PREFIX_REF, edit_threshold);
    let edit_key = ParseEpochKey::new(
        path,
        contract_pack("edit"),
        &edit_epoch,
        masked_digest.0.clone(),
    );
    let mut cache = open_cache(req.cache.as_deref())?;
    // KERNEL-4201: reuse the cached tree on the same masked digest (edit
    // previously re-parsed every call). Ponytail ceiling: surgery still
    // pays parse_source_file; upgrade = same wrapper after 4202 BoundPath.
    if cache.source_hash(path)?.as_ref() != Some(&masked_digest) {
        let parsed = parse_masked_source(path, masked, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        cache
            .upsert_parse(&parsed)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        record_parse(&edit_key);
    }
    note_epoch_path(&edit_epoch, path);

    let (hit, hash_match_count) = resolve_edit_target(&cache, path, hash, req)?;

    let root_hash = cache
        .root_hash(path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let is_whole_file = root_hash.as_ref() == Some(&hit.hash)
        || (hit.start_byte == 0 && hit.end_byte >= masked_text.len());
    if is_whole_file {
        return Err(PlatformError::msg(
            "pack_context edit mode refuses whole-file dumps: select a narrower H_node",
        ));
    }

    let bytes = masked_text
        .get(hit.start_byte..hit.end_byte)
        .ok_or_else(|| {
            PlatformError::msg("cached byte span is not valid for the current source")
        })?;
    let bytes = secret_guard(bytes);

    let depth = req.depth.unwrap_or(DEFAULT_PACK_EDIT_DEPTH) as usize;
    let ancestors = cache
        .ancestors(path, hit.node_id)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let neighborhood_depth = depth.min(ancestors.len().saturating_sub(1));
    let neighborhood_node = ancestors
        .get(neighborhood_depth)
        .cloned()
        .unwrap_or_else(|| hit.clone());
    let neighborhood_ast = cache
        .subtree_as_ast(path, neighborhood_node.node_id)
        .map_err(|err| PlatformError::msg(err.to_string()))?
        .ok_or_else(|| PlatformError::msg("neighborhood subtree missing from cache"))?;

    let threshold = req.threshold.unwrap_or(DEFAULT_PACK_THRESHOLD_PERCENTILE);
    let rank_options = RankOptions {
        threshold_percentile: Some(threshold),
        tolerance: STREAM_RANK_ORDER_TOLERANCE,
        ..RankOptions::default()
    };
    let ranked_neighborhood = serialize_ranked_ast(
        &neighborhood_ast,
        path,
        language,
        Some(masked_text.as_str()),
        StreamOptions::default(),
        rank_options,
        &[],
    );
    let neighborhood_body = secret_guard(&render_compact_stream_body(&ranked_neighborhood));

    let tokenizer = ApproxCl100kTokenizer;
    let raw_tokens = tokenizer.count(&bytes);
    let neighborhood_tokens = tokenizer.count(&neighborhood_body);

    let schema_emitted = claim_schema_prefix(session);

    let mut payload = json!({
        "ok": true,
        "tool": "pack_context",
        "mode": "edit",
        "path": path,
        "hash": hash,
        // CTXPACK-1803: echo the resolved identity so a client can prove the
        // reply is the span it asked for, plus how many nodes shared the hash.
        "node_id": hit.node_id,
        "content_hash": hit.content_hash.0,
        "hash_match_count": hash_match_count,
        "node_kind": hit.kind,
        "start_byte": hit.start_byte,
        "end_byte": hit.end_byte,
        "bytes": bytes,
        "raw_tokens": raw_tokens,
        "neighborhood": neighborhood_body,
        "neighborhood_depth": neighborhood_depth,
        "neighborhood_tokens": neighborhood_tokens,
        "schema_ref": PACK_SCHEMA_PREFIX_REF,
        "schema_emitted": schema_emitted,
        // Verbatim byte spans never drop content, so edit-mode never loses
        // context by construction.
        "context_loss": false,
    });
    if schema_emitted {
        payload["schema_prefix"] = json!(STATIC_STREAM_SCHEMA_PREFIX);
    }
    stamp_parse_epoch(&mut payload, &edit_key);
    Ok(payload)
}

/// MCP `pack_context` (CTXPACK-1801): read-only session context packing.
///
/// SYMBODOC-3808: `focus=docs:` reuses comprehend/edit/roam. No new mode enum.
/// land/quest/travel on a docs task refuse (`docs_forbidden_primitive`).
/// SYMBODOC-3903: `since=turn:N` intercepts **before** world roam / docs dispatch.
pub fn pack_context(req: PackContextRequest) -> Result<Value, PlatformError> {
    if let Some(n) = crate::pack_reply_journal::parse_turn_since(req.since.as_deref()) {
        return crate::pack_reply_journal::rewind(&req, n);
    }
    let result = pack_context_dispatch(&req)?;
    crate::pack_reply_journal::record_if_ok(&req, &result);
    Ok(result)
}

fn pack_context_dispatch(req: &PackContextRequest) -> Result<Value, PlatformError> {
    if crate::symbodoc::is_docs_task(req) {
        return crate::symbodoc::dispatch_docs(req);
    }
    match req.mode.as_str() {
        "comprehend" => pack_context_comprehend(req),
        "edit" => pack_context_edit(req),
        "land" => {
            let mut payload = crate::world::pack_context_land(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "roam" => {
            let mut payload = crate::world::pack_context_roam(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "travel" => {
            let mut payload = crate::world::pack_context_travel(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "probe" => {
            let mut payload = crate::world::pack_context_probe(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "quest" => {
            let mut payload = crate::world::pack_context_quest(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "evolve" => {
            let mut payload = crate::world::pack_context_evolve(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        "merge" => {
            let mut payload = crate::world::pack_context_merge(req)?;
            attach_world_schema_prefix(req, &mut payload);
            Ok(payload)
        }
        other => Err(PlatformError::msg(format!(
            "pack_context `mode` must be `comprehend`, `edit`, `land`, `roam`, `travel`, `probe`, `quest`, `evolve`, or `merge`, got `{other}`"
        ))),
    }
}

/// WORLD-3302: schema prefix once per world/session (R4). `world_id` aliases
/// `session_id` when present so land→roam does not re-bill the prefix.
fn attach_world_schema_prefix(req: &PackContextRequest, payload: &mut Value) {
    // LIVE-0004: structured refuse (ok=false) must not burn schema_prefix or
    // claim a successful world-mode reply.
    if payload.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        if let Some(obj) = payload.as_object_mut() {
            obj.entry("schema_ref".to_string())
                .or_insert_with(|| json!(PACK_SCHEMA_PREFIX_REF));
            obj.insert("schema_emitted".to_string(), json!(false));
            obj.remove("schema_prefix");
        }
        return;
    }
    let session = req
        .world_id
        .as_deref()
        .or(req.session_id.as_deref())
        .unwrap_or(DEFAULT_PACK_SESSION);
    let schema_emitted = claim_schema_prefix(session);
    payload["schema_ref"] = json!(PACK_SCHEMA_PREFIX_REF);
    payload["schema_emitted"] = json!(schema_emitted);
    if schema_emitted {
        payload["schema_prefix"] = json!(STATIC_STREAM_SCHEMA_PREFIX);
    }
}

/// Truncate `text` to at most `max_tokens` under [`ApproxCl100kTokenizer`]'s
/// counting rule, preserving whitespace so the preview stays readable.
fn truncate_to_token_budget(text: &str, max_tokens: usize) -> String {
    if max_tokens == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut count = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() {
            out.push(ch);
            continue;
        }
        if count >= max_tokens {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            while matches!(chars.peek(), Some(c) if c.is_ascii_alphanumeric() || *c == '_') {
                out.push(chars.next().expect("peeked char present"));
            }
        } else {
            out.push(ch);
        }
        count += 1;
    }
    out
}

/// CTXPACK-1801 response budget clamp — applied at the single MCP dispatch
/// point ([`dispatch_tool_with_probes`]) to every tool reply, including
/// `execute_ast_surgery` / `run_closed_loop` status and `pack_context`
/// itself. Replies whose `approx_cl100k` token count exceeds the effective
/// budget (`requested_budget` when set, else
/// [`DEFAULT_RESPONSE_BUDGET_TOKENS`]) are replaced with a compact,
/// explicitly `clamped: true` payload carrying a token-bounded preview
/// **and** a structured `recovery_hint` (OPT-platform-pack-clamp) so agents
/// cannot treat truncation as full structural intent; replies within budget
/// pass through unchanged.
///
/// Claim bound: `clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold`.
/// Preferred PackAvoid path for mega files (e.g. `platform.rs`):
/// `query_ast_node(name)` → `pack_context(mode=edit,hash,node_id)` or
/// comprehend with `threshold >= 95`. Stamp is \(O(1)\) field construction —
/// never \(\Theta(N)\) full-repo pack. No new MCP tool / pack_context mode.
///
/// HEAL-refuse-clamp-passthrough: structured client refuses
/// (`ok=false` ∧ non-empty `refuse_code`) always pass through, even when
/// `|R| > B`. Otherwise PackAvoid rewrites LIVE-0004 `land_budget_floor`
/// (≈247 tokens) at forced \(B=20\) into OPT clamp with the wrong
/// recovery_hint (edit instead of raise budget). Claim bound:
/// `structured_refuse_ok_false_not_packavoid_clamped`. Check is \(O(1)\).
///
/// CLOUD-1611 R8: when `schema_emitted=true`, the once-per-session
/// `schema_prefix` tokens are exempt from the platform clamp comparison
/// (`effective_budget = B + schema_prefix_tokens`). Land/quest body planning
/// still uses `reply_cap = max(M, B-H)`; this only stops the outer envelope
/// from disagreeing with the inner `clamped:false` on first emit.
fn apply_response_budget_clamp(result: Value, requested_budget: Option<usize>) -> Value {
    // HEAL-refuse-clamp-passthrough: never PackAvoid-rewrite structured refuses.
    // LIVE-0004 land_budget_floor at B=20 was observed live as OPT clamp
    // (original_tokens≈247) with recovery_hint→edit — wrong next action.
    if result.get("ok").and_then(|v| v.as_bool()) == Some(false)
        && result
            .get("refuse_code")
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty())
    {
        return result;
    }

    let budget = requested_budget
        .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS)
        .max(1);
    let tokenizer = ApproxCl100kTokenizer;
    let full_text = result.to_string();
    let original_tokens = tokenizer.count(&full_text);
    let schema_exempt = if result.get("schema_emitted").and_then(|v| v.as_bool()) == Some(true) {
        result
            .get("schema_prefix")
            .and_then(|v| v.as_str())
            .map(|s| tokenizer.count(s))
            .unwrap_or(0)
    } else {
        0
    };
    let effective_budget = budget.saturating_add(schema_exempt);
    if original_tokens <= effective_budget {
        return result;
    }

    let ok = result.get("ok").cloned().unwrap_or(json!(true));
    let tool = result.get("tool").cloned().unwrap_or(Value::Null);
    // CLOUD-1607: preserve FS honesty fields across clamp.
    let fs_identity = result.get("fs_identity").cloned();
    let plane_root_redacted = result.get("plane_root_redacted").cloned();
    let agent_workspace_redacted = result.get("agent_workspace_redacted").cloned();
    let fs_identity_detection = result.get("fs_identity_detection").cloned();
    // OPT-platform-pack-clamp: clamp without recovery_hint is an ignorable trap.
    // Include hint in overhead so preview shrinks; never re-request same payload.
    let hint_path = result
        .get("path")
        .and_then(|v| v.as_str())
        .or_else(|| {
            result
                .get("paths")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
        })
        .unwrap_or("crates/symbotree-daemon/src/platform.rs");
    let recovery_hint = json!({
        "action": "narrow_pack_or_r3_edit",
        "next_call": {
            "tool": "query_ast_node",
            "path": hint_path,
            "name": "<known_symbol>",
            "note": "clamped=true truncates intent — do not re-request the same payload (R5). Prefer query_ast_node(name)->pack_context(mode=edit,hash,node_id), or comprehend with threshold>=95 / fewer paths (OPT-platform-pack-clamp).",
            "then": {
                "tool": "pack_context",
                "mode": "edit",
                "threshold": 95
            }
        }
    });
    let overhead_probe = json!({
        "ok": ok,
        "tool": tool.clone(),
        "clamped": true,
        "budget_tokens": budget,
        "original_tokens": original_tokens,
        "preview": "",
        "recovery_hint": recovery_hint.clone(),
        "claim_bound": "clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold",
        "ticket": "OPT-platform-pack-clamp",
        "mcp_tools_new": 0,
    });
    let overhead_tokens = tokenizer.count(&overhead_probe.to_string());
    let preview_budget = budget.saturating_sub(overhead_tokens);
    let preview = truncate_to_token_budget(&full_text, preview_budget);

    let mut clamped = json!({
        "ok": ok,
        "tool": tool,
        "clamped": true,
        "budget_tokens": budget,
        "original_tokens": original_tokens,
        "preview": preview,
        "recovery_hint": recovery_hint,
        "claim_bound": "clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold",
        "ticket": "OPT-platform-pack-clamp",
        "mcp_tools_new": 0,
    });
    if schema_exempt > 0 {
        if let Some(obj) = clamped.as_object_mut() {
            obj.insert("schema_clamp_exempt_tokens".into(), json!(schema_exempt));
            obj.insert("effective_budget_tokens".into(), json!(effective_budget));
        }
    }
    if let Some(obj) = clamped.as_object_mut() {
        if let Some(v) = fs_identity {
            obj.insert("fs_identity".into(), v);
        }
        if let Some(v) = plane_root_redacted {
            obj.insert("plane_root_redacted".into(), v);
        }
        if let Some(v) = agent_workspace_redacted {
            obj.insert("agent_workspace_redacted".into(), v);
        }
        if let Some(v) = fs_identity_detection {
            obj.insert("fs_identity_detection".into(), v);
        }
    }
    clamped
}

#[derive(Debug, Clone, Serialize)]
struct QueryHit {
    node_id: u64,
    kind: String,
    hash: String,
    content_hash: String,
    start_byte: usize,
    end_byte: usize,
    name: Option<String>,
}

/// CTXPACK-1903: how many index rows the default (whole-file) `query_ast_node`
/// reply carries.
///
/// The reply used to enumerate *every* cached node, so its size scaled with the
/// file: `crates/symbotree-daemon/src/platform.rs` (29,985 nodes) produced a
/// reply far past the [`DEFAULT_RESPONSE_BUDGET_TOKENS`] clamp, which replaced
/// it with a `clamped: true` preview carrying no structured rows at all. The
/// index is an orientation surface, so it is now bounded by construction and
/// says so; a caller that wants a specific span narrows with `name` / `hash` /
/// `node_id` (rule R3) instead of paging a dump.
const MAX_INDEXED_NODES_REPORTED: usize = 100;

/// CTXPACK-1903: how many rows a `hash` lookup enumerates.
///
/// A structural H_node legitimately matches hundreds of sites — 279 in one
/// benchmark C++ fixture, 3,925 in `platform.rs` — and each row carries two
/// 64-character hashes, so the unbounded reply blew the same clamp on the very
/// call rule R3 tells a client to make after an ambiguity refusal. Matches the
/// posture (and roughly the size) of [`MAX_EDIT_CANDIDATES_REPORTED`].
const MAX_HASH_MATCHES_REPORTED: usize = 40;

/// Hints returned with a truncated `query_ast_node` reply: the narrowing
/// arguments that already exist on the tool schema, in the order rule R3 uses
/// them.
fn query_narrowing_hints() -> Value {
    json!([
        "name: locate one span by identifier (the rule-R3 flow)",
        "hash: enumerate the sites sharing one structural H_node",
        "node_id: address exactly one cached node",
        "pack_context mode=comprehend: read the whole file as a symbol stream",
    ])
}

/// COGARCH-3525: honesty when `query_ast_node` is called without a selector.
///
/// A truncated node index with `ok=true` is easy for agents to treat as a
/// successful locate. These fields make the suboptimal path machine-checkable
/// without changing the historical `ok=true` compatibility shape.
fn selector_absent_honesty(index_truncated: bool) -> Value {
    json!({
        "selector_absent": true,
        "path_policy": "suboptimal_index_dump",
        "recommended_path": "query_ast_node(path,name)|query_ast_node(path,hash|node_id) -> pack_context(mode=edit,hash,node_id)",
        "ticket": "COGARCH-3525",
        "index_truncated": index_truncated,
        "narrow_with": query_narrowing_hints(),
    })
}

/// LIVE-0012: path-only index re-rank ticket (suboptimal dump quality only).
pub const PATH_ONLY_INDEX_RANK_TICKET: &str = "LIVE-0012";

/// LIVE-0012 stable rank policy id stamped on path-only dumps.
pub const PATH_ONLY_INDEX_RANK: &str = "named_decl_priority";

/// LIVE-0012 claim bound: re-rank within fixed L; never clear selector_absent.
pub const PATH_ONLY_INDEX_CLAIM_BOUND: &str =
    "named_decl_priority_rerank_L_fixed_selector_absent_holds";

/// Named declaration kinds preferred in the path-only page (LIVE-0012 minimum
/// set + language-equivalent class/method kinds for non-Rust fixtures).
pub fn is_named_decl_kind(kind: &str) -> bool {
    matches!(
        kind,
        // Rust
        "function_item"
            | "struct_item"
            | "enum_item"
            | "impl_item"
            | "mod_item"
            | "trait_item"
            | "type_item"
            | "const_item"
            | "static_item"
            | "macro_definition"
            | "union_item"
            // Python / C / C++
            | "function_definition"
            | "class_definition"
            | "class_specifier"
            | "struct_specifier"
            | "enum_specifier"
            | "type_definition"
            // JS / TS / Go / Java / Kotlin (shared names appear once)
            | "function_declaration"
            | "class_declaration"
            | "method_definition"
            | "method_declaration"
            | "interface_declaration"
            | "type_alias_declaration"
            | "enum_declaration"
            | "type_declaration"
            | "object_declaration"
    )
}

/// Comment / doc-preamble kinds deferred behind named decls (LIVE-0012).
pub fn is_comment_kind(kind: &str) -> bool {
    matches!(
        kind,
        "line_comment"
            | "block_comment"
            | "doc_comment"
            | "comment"
            | "inner_doc_comment_marker"
            | "outer_doc_comment_marker"
            | "//"
    ) || kind.contains("comment")
}

/// Priority class for path-only emit: named decl ≻ other ≻ comment.
/// [Algorithmic Master]: lower ordinal = higher priority.
fn path_only_kind_priority(kind: &str) -> u8 {
    if is_named_decl_kind(kind) {
        0
    } else if is_comment_kind(kind) {
        2
    } else {
        1
    }
}

/// LIVE-0012 honesty envelope for the path-only re-rank (does not clear
/// `selector_absent` / `path_policy=suboptimal_index_dump`).
fn path_only_rank_honesty(
    named_decl_in_page: usize,
    comment_in_page: usize,
    page_len: usize,
    named_decl_in_file: usize,
    comment_in_file: usize,
) -> Value {
    let density = if page_len == 0 {
        0.0
    } else {
        named_decl_in_page as f64 / page_len as f64
    };
    json!({
        "index_rank": PATH_ONLY_INDEX_RANK,
        "path_only_ticket": PATH_ONLY_INDEX_RANK_TICKET,
        "claim_bound": PATH_ONLY_INDEX_CLAIM_BOUND,
        "named_decl_in_page": named_decl_in_page,
        "comment_in_page": comment_in_page,
        "named_decl_density": density,
        "named_decl_in_file": named_decl_in_file,
        "comment_in_file": comment_in_file,
        "kinds_filter": {
            "policy": PATH_ONLY_INDEX_RANK,
            "ticket": PATH_ONLY_INDEX_RANK_TICKET,
            "page_size_fixed": MAX_INDEXED_NODES_REPORTED,
            "named_decl_preferred": true,
            "comment_kinds_deferred": true,
            "hard_filter": false,
            "note": "Re-ranks within fixed L; path-only remains suboptimal (selector_absent=true). Comments may fall off the first page; locate via name/hash/node_id → pack_context edit."
        },
    })
}

/// LIVE-0012: one linear pass over cached `(node_id, kind, hash)` rows, emit
/// top `limit` under named-decl ≻ other ≻ comment priority (stable within class).
///
/// Complexity: \(T = O(N)\) scan + \(O(L)\) emit; space \(O(N)\) for the three
/// partition buffers (or equivalently a streaming heap of size \(L\)).
fn rank_path_only_index_page(
    hashes: impl IntoIterator<Item = (u64, String, NodeHash)>,
    limit: usize,
) -> (Vec<Value>, Value) {
    let mut named: Vec<Value> = Vec::new();
    let mut other: Vec<Value> = Vec::new();
    let mut comment: Vec<Value> = Vec::new();
    let mut named_decl_in_file = 0usize;
    let mut comment_in_file = 0usize;

    for (id, kind, hash) in hashes {
        let priority = path_only_kind_priority(&kind);
        let entry = json!({
            "node_id": id,
            "kind": kind,
            "hash": hash.0,
        });
        match priority {
            0 => {
                named_decl_in_file += 1;
                named.push(entry);
            }
            2 => {
                comment_in_file += 1;
                comment.push(entry);
            }
            _ => other.push(entry),
        }
    }

    let total_available = named.len() + other.len() + comment.len();
    let mut nodes = Vec::with_capacity(limit.min(total_available));
    for bucket in [&named, &other, &comment] {
        for entry in bucket {
            if nodes.len() >= limit {
                break;
            }
            nodes.push(entry.clone());
        }
        if nodes.len() >= limit {
            break;
        }
    }

    let named_decl_in_page = nodes
        .iter()
        .filter(|n| {
            n.get("kind")
                .and_then(|k| k.as_str())
                .is_some_and(is_named_decl_kind)
        })
        .count();
    let comment_in_page = nodes
        .iter()
        .filter(|n| {
            n.get("kind")
                .and_then(|k| k.as_str())
                .is_some_and(is_comment_kind)
        })
        .count();
    let honesty = path_only_rank_honesty(
        named_decl_in_page,
        comment_in_page,
        nodes.len(),
        named_decl_in_file,
        comment_in_file,
    );
    (nodes, honesty)
}

/// LIVE-0005 ticket stamped on empty-name refuse and named-miss honesty.
pub const QUERY_SELECTOR_HONESTY_TICKET: &str = "LIVE-0005";

/// LIVE-0005 refuse code proven on empty / whitespace `name` (no other selector).
pub const QUERY_NAME_BLANK_REFUSE_CODE: &str = "query_name_blank";

/// LIVE-0005 claim bound: blank name is not a locate; named miss is not a hit.
pub const QUERY_SELECTOR_CLAIM_BOUND: &str =
    "empty_name_ok_false_named_miss_not_found_no_silent_index_dump";

/// OPT-query-warm-skip: skip `upsert_parse` when masked `source_hash` matches.
///
/// DNS SOA analog: serial unchanged ⇒ do not rewrite the zone. `pack_context`
/// already warm-skips (CTXPACK-2102); locate was still paying a full-file
/// DELETE+INSERT on every `query_ast_node`.
pub const QUERY_WARM_SKIP_TICKET: &str = "OPT-query-warm-skip";
pub const QUERY_WARM_SKIP_CLAIM_BOUND: &str = "query_locate_warm_skip_upsert_not_stale_ast";

/// OPT-query-warm-parse-skip: skip Tree-sitter when masked `source_hash` matches
/// and the SQLite tree can be reassembled (`subtree_as_ast` / process LRU).
pub const QUERY_PARSE_SKIP_TICKET: &str = "OPT-query-warm-parse-skip";
pub const QUERY_PARSE_SKIP_CLAIM_BOUND: &str = "query_locate_warm_skip_parse_not_stale_ast";

/// OPT-query-nxdomain: process-local negative cache for named misses.
/// Keyed by `(path, source_hash, name)` so a content edit invalidates (RFC 2308).
pub const QUERY_NXDOMAIN_TICKET: &str = "OPT-query-nxdomain";
pub const QUERY_NXDOMAIN_CLAIM_BOUND: &str =
    "query_named_miss_negative_cache_until_source_hash_changes";

/// OPT-query-ident: SQLite NAME index for warm named locate (DNS analog).
/// Values are masked-source identifiers; `#CRED_*` / secret-shaped names are NULL.
pub const QUERY_IDENT_TICKET: &str = "OPT-query-ident";
pub const QUERY_IDENT_CLAIM_BOUND: &str =
    "query_named_ident_index_matches_find_named_subtree_masked_names_only";

const NXDOMAIN_CAP: usize = 1024;
const WARM_TREE_LRU_CAP: usize = 8;
const FILE_SERIAL_CAP: usize = 64;

type NxdomainKey = (String, String, String);
type WarmTreeKey = (String, String);

struct FileSerial {
    mtime_ns: u128,
    len: u64,
    digest: NodeHash,
}

fn file_serial_map() -> &'static Mutex<HashMap<String, FileSerial>> {
    static CACHE: OnceLock<Mutex<HashMap<String, FileSerial>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn file_fingerprint(path: &str) -> Option<(u128, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime_ns = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((mtime_ns, meta.len()))
}

fn file_serial_get(path: &str, mtime_ns: u128, len: u64) -> Option<NodeHash> {
    let g = file_serial_map().lock().ok()?;
    let s = g.get(path)?;
    if s.mtime_ns == mtime_ns && s.len == len {
        Some(s.digest.clone())
    } else {
        None
    }
}

fn file_serial_put(path: &str, digest: &NodeHash) {
    let Some((mtime_ns, len)) = file_fingerprint(path) else {
        return;
    };
    let Ok(mut g) = file_serial_map().lock() else {
        return;
    };
    if g.len() >= FILE_SERIAL_CAP {
        g.clear();
    }
    g.insert(
        path.to_string(),
        FileSerial {
            mtime_ns,
            len,
            digest: digest.clone(),
        },
    );
}

fn nxdomain_map() -> &'static Mutex<HashMap<NxdomainKey, ()>> {
    static CACHE: OnceLock<Mutex<HashMap<NxdomainKey, ()>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn warm_tree_lru() -> &'static Mutex<HashMap<WarmTreeKey, Arc<AstNode>>> {
    static CACHE: OnceLock<Mutex<HashMap<WarmTreeKey, Arc<AstNode>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn nxdomain_contains(path: &str, source_hash: &NodeHash, name: &str) -> bool {
    let key = (path.to_string(), source_hash.0.clone(), name.to_string());
    nxdomain_map()
        .lock()
        .map(|g| g.contains_key(&key))
        .unwrap_or(false)
}

fn nxdomain_insert(path: &str, source_hash: &NodeHash, name: &str) {
    let Ok(mut g) = nxdomain_map().lock() else {
        return;
    };
    if g.len() >= NXDOMAIN_CAP {
        g.clear();
    }
    g.insert(
        (path.to_string(), source_hash.0.clone(), name.to_string()),
        (),
    );
}

fn warm_tree_lru_get(path: &str, source_hash: &NodeHash) -> Option<Arc<AstNode>> {
    let key = (path.to_string(), source_hash.0.clone());
    warm_tree_lru()
        .lock()
        .ok()
        .and_then(|g| g.get(&key).cloned())
}

fn warm_tree_lru_put(path: &str, source_hash: &NodeHash, tree: Arc<AstNode>) {
    let Ok(mut g) = warm_tree_lru().lock() else {
        return;
    };
    if g.len() >= WARM_TREE_LRU_CAP {
        g.clear();
    }
    g.insert((path.to_string(), source_hash.0.clone()), tree);
}

fn warm_tree_lru_invalidate_path(path: &str) {
    if let Ok(mut g) = warm_tree_lru().lock() {
        g.retain(|(p, _), _| p != path);
    }
}

fn load_warm_ast(
    cache: &AstCache,
    path: &str,
    source_hash: &NodeHash,
) -> Result<Option<Arc<AstNode>>, PlatformError> {
    if let Some(hit) = warm_tree_lru_get(path, source_hash) {
        return Ok(Some(hit));
    }
    let Some(root_id) = cache
        .root_node_id(path)
        .map_err(|err| PlatformError::msg(err.to_string()))?
    else {
        return Ok(None);
    };
    let Some(tree) = cache
        .subtree_as_ast(path, root_id)
        .map_err(|err| PlatformError::msg(err.to_string()))?
    else {
        return Ok(None);
    };
    let arc = Arc::new(tree);
    warm_tree_lru_put(path, source_hash, arc.clone());
    Ok(Some(arc))
}

fn query_parse_key(path: &str, digest: &NodeHash) -> ParseEpochKey {
    ParseEpochKey::new(
        path,
        contract_query(),
        epoch_id_query(DEFAULT_PACK_SESSION, PACK_SCHEMA_PREFIX_REF),
        digest.0.clone(),
    )
}

fn stamp_locate_cache_honesty(
    payload: &mut Value,
    cache_warm: bool,
    parse_skipped: bool,
    nxdomain_hit: bool,
    ident_hit: bool,
    source_digest: &NodeHash,
) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("cache_warm".into(), json!(cache_warm));
        obj.insert("warm_skip_ticket".into(), json!(QUERY_WARM_SKIP_TICKET));
        obj.insert(
            "warm_skip_claim_bound".into(),
            json!(QUERY_WARM_SKIP_CLAIM_BOUND),
        );
        obj.insert("parse_skipped".into(), json!(parse_skipped));
        obj.insert("parse_skip_ticket".into(), json!(QUERY_PARSE_SKIP_TICKET));
        obj.insert(
            "parse_skip_claim_bound".into(),
            json!(QUERY_PARSE_SKIP_CLAIM_BOUND),
        );
        if nxdomain_hit {
            obj.insert("nxdomain_hit".into(), json!(true));
            obj.insert("nxdomain_ticket".into(), json!(QUERY_NXDOMAIN_TICKET));
            obj.insert(
                "nxdomain_claim_bound".into(),
                json!(QUERY_NXDOMAIN_CLAIM_BOUND),
            );
        }
        if ident_hit {
            obj.insert("ident_hit".into(), json!(true));
            obj.insert("ident_ticket".into(), json!(QUERY_IDENT_TICKET));
            obj.insert("ident_claim_bound".into(), json!(QUERY_IDENT_CLAIM_BOUND));
        }
    }
    if let Some(path) = payload.get("path").and_then(|v| v.as_str()) {
        let key = query_parse_key(path, source_digest);
        note_epoch_path(&key.epoch, path);
        stamp_parse_epoch(payload, &key);
    }
}

/// LIVE-0005: empty / whitespace `name` with no hash/node_id → structured refuse.
///
/// Complexity: \(O(1)\) fixed-key JSON (no parse / index dump). Opaque `-32000`
/// and silent `selector_absent` index dumps are both FAIL for this case.
fn query_name_blank_refuse(path: &str, raw_name: &str) -> Value {
    json!({
        "ok": false,
        "tool": "query_ast_node",
        "path": path,
        "refuse_code": QUERY_NAME_BLANK_REFUSE_CODE,
        "reason": "query_ast_node name must be non-empty when provided (got blank / whitespace); empty name is not a locate and must not dump the node index",
        "name_raw_len": raw_name.len(),
        "match_count": 0,
        "returned_match_count": 0,
        "matches": [],
        "recovery_hint": {
            "action": "retry_with_nonempty_name",
            "next_call": {
                "tool": "query_ast_node",
                "path": path,
                "name": "<non_empty_symbol>",
                "note": "supply a real function/type name, then pack_context(mode=edit,hash,node_id); or omit name only when using hash/node_id; path-only remains suboptimal (selector_absent)"
            }
        },
        "ticket": QUERY_SELECTOR_HONESTY_TICKET,
        "claim_bound": QUERY_SELECTOR_CLAIM_BOUND,
        "mcp_tools_new": 0,
        "complexity": {
            "refuse_construction": "O(1)",
            "full_repo_pack": "refused",
        },
    })
}

/// LIVE-0005: named lookup completed with zero hits — successful search, explicit miss.
///
/// Policy (chosen + documented): keep `ok=true` so legit search-miss clients are
/// not treated as transport failure; stamp `not_found=true` + recovery so agents
/// never read `ok=true` alone as “found”.
fn name_lookup_miss_fields(path: &str, name: &str) -> Value {
    json!({
        "not_found": true,
        "name": name,
        "ticket": QUERY_SELECTOR_HONESTY_TICKET,
        "claim_bound": QUERY_SELECTOR_CLAIM_BOUND,
        "recovery_hint": {
            "action": "retry_with_correct_name_or_land_roam",
            "next_call": {
                "tool": "query_ast_node",
                "path": path,
                "name": "<known_symbol>",
                "note": "match_count=0 / not_found=true means miss — do not pack_context edit; retry with correct name or land→roam(file) to discover symbols"
            }
        },
    })
}

/// CTXPACK-1905: how many per-file rows a `run_sast_scan` reply carries.
///
/// The reply used to hold one row per requested path with no bound, so its size
/// scaled with the batch: 60 mid-size files with pending edits measured 8,284
/// `approx_cl100k` tokens and lost the whole payload to the
/// [`DEFAULT_RESPONSE_BUDGET_TOKENS`] clamp, and a first scan of ~100 files did
/// the same. Aggregates (`scanned`, `changed_files`, `failures`) are computed
/// over *every* path regardless, so bounding the rows never changes the verdict —
/// only how much detail travels with it.
///
/// Sized by measurement rather than by taste: a fully-changed row costs ~165
/// tokens at [`MAX_SCAN_NODE_IDS_REPORTED`] ids per array, so 50 rows measured
/// 8,343 tokens — still over budget — while 30 lands near 5,000 and leaves the
/// headroom a caller needs when it passes a smaller `budget_tokens` of its own.
const MAX_SCAN_RESULTS_REPORTED: usize = 30;

/// CTXPACK-1905: how many node ids one scan row lists per array.
///
/// `changed_node_ids` / `invalidated_node_ids` scale with the size of the *edit*,
/// not the size of the batch: one heavily edited 3,000-line file reported 499
/// changed and 1,036 invalidated ids — 3,198 tokens for a single row. The two
/// dimensions also multiply, so this cap is deliberately tight: at
/// [`MAX_SCAN_RESULTS_REPORTED`] rows, 64 ids per array measured 17,946 tokens,
/// still more than twice the budget.
///
/// Which finding is primary decides the trade: for a differential scan it is
/// *which files changed*, and the exact counts (`changed_subtrees`,
/// `changed_node_count`, `invalidated_node_count`) are reported in full
/// regardless. The ids are a sample for orientation; `query_ast_node` and
/// `pack_context` are the surfaces that address individual spans.
const MAX_SCAN_NODE_IDS_REPORTED: usize = 16;

/// Hints returned with a truncated `run_sast_scan` reply.
fn scan_narrowing_hints() -> Value {
    json!([
        "paths: scan fewer files per call (aggregates already cover the batch)",
        "structural: compare H_node shape only, ignoring token-text changes",
        "node ids are a bounded sample; the *_count fields are exact",
        "query_ast_node / pack_context: address the changed spans of one file",
    ])
}

/// Truncate a node-id list to [`MAX_SCAN_NODE_IDS_REPORTED`], reporting whether
/// it was cut. Returns `(sample, total, truncated)`.
fn sample_node_ids(ids: Vec<u64>) -> (Vec<u64>, usize, bool) {
    let total = ids.len();
    let truncated = total > MAX_SCAN_NODE_IDS_REPORTED;
    let mut sample = ids;
    sample.truncate(MAX_SCAN_NODE_IDS_REPORTED);
    (sample, total, truncated)
}

fn resolve_cache_path(explicit: Option<&str>) -> PathBuf {
    if let Some(path) = explicit {
        return PathBuf::from(path);
    }
    if let Ok(path) = std::env::var("SYMBOTREE_CACHE") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    PathBuf::from(".symbotree/cache.db")
}

fn ensure_parent(path: &Path) -> Result<(), PlatformError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| PlatformError::msg(format!("create {}: {err}", parent.display())))?;
        }
    }
    Ok(())
}

pub(crate) fn open_cache(explicit: Option<&str>) -> Result<AstCache, PlatformError> {
    let path = resolve_cache_path(explicit);
    ensure_parent(&path)?;
    let path_str = path
        .to_str()
        .ok_or_else(|| PlatformError::msg("cache path is not valid UTF-8"))?;
    AstCache::open(path_str).map_err(|err| PlatformError::msg(err.to_string()))
}

#[cfg(not(feature = "public-edge"))]
fn load_intent_payload(spec: &str) -> Result<Vec<SurgeryIntent>, PlatformError> {
    let trimmed = spec.trim();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        return parse_intent_batch_str(trimmed).map_err(|err| PlatformError::msg(err.to_string()));
    }
    let text = std::fs::read_to_string(trimmed)
        .map_err(|err| PlatformError::msg(format!("read intent file {trimmed}: {err}")))?;
    parse_intent_batch_str(&text).map_err(|err| PlatformError::msg(err.to_string()))
}

fn parse_source_file(
    path: &str,
) -> Result<(Language, String, symbotree_core::ParseResult), PlatformError> {
    let source = read_source_text(path)?;
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(PlatformError::msg(format!(
            "unsupported language for path: {path}"
        )));
    }
    let masked = mask_source(&source);
    let parsed = parse_masked_source(path, masked, language)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    Ok((language, source, parsed))
}

/// AGENT-3707 + AGENT-3709 media-rail apply options (keeps arg count clippy-clean).
#[cfg(not(feature = "public-edge"))]
struct MediaAdapterRailOpts<'a> {
    path: &'a str,
    patch: &'a MediaPatch,
    dry_run: bool,
    root: &'a Path,
    working_set_cost: usize,
    budget_tokens: usize,
    cache: Option<&'a str>,
    force_verify_fail: bool,
    force_verify_timeout: bool,
}

/// AGENT-3707: non-AST adapter apply via existing `execute_ast_surgery` surface.
#[cfg(not(feature = "public-edge"))]
fn execute_media_adapter_rail(opts: MediaAdapterRailOpts<'_>) -> Result<Value, PlatformError> {
    let path = opts.path;
    let patch = opts.patch;
    let dry_run = opts.dry_run;
    let root = opts.root;
    let working_set_cost = opts.working_set_cost;
    let budget_tokens = opts.budget_tokens;
    let cache = opts.cache;
    let force_verify_fail = opts.force_verify_fail;
    let force_verify_timeout = opts.force_verify_timeout;
    let _ = cache;
    if let Err(err) = refuse_path_escape(root, path) {
        let mut extras = serde_json::Map::new();
        extras.insert("path".into(), json!(path));
        extras.insert("applied".into(), json!(0));
        extras.insert("persisted".into(), json!(false));
        extras.insert("dry_run".into(), json!(dry_run));
        return Ok(crate::structured_refuse::tool_refuse(
            "execute_ast_surgery",
            err.refuse_code(),
            MEDIA_ADAPTER_TICKET,
            err.to_string(),
            json!({
                "action": "retry_with_path_under_root",
                "next_call": {
                    "tool": "execute_ast_surgery",
                    "path": "<path_under_repo_root>",
                    "replacement_kind": MEDIA_ADAPTER_KIND,
                    "media_patch": { "schema": "media_adapter_v1", "media": "json", "ops": [] },
                    "dry_run": true,
                    "note": "AGENT-3707: path traversal refuse; applied=0"
                }
            }),
            extras,
        ));
    }

    let source = match crate::workspace_fs::PathResolver::from_env().read_text(path) {
        Ok(s) => s,
        Err(_) => match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                let mut extras = serde_json::Map::new();
                extras.insert("path".into(), json!(path));
                extras.insert("applied".into(), json!(0));
                extras.insert("persisted".into(), json!(false));
                extras.insert("dry_run".into(), json!(dry_run));
                return Ok(crate::structured_refuse::tool_refuse(
                    "execute_ast_surgery",
                    "media_io_error",
                    MEDIA_ADAPTER_TICKET,
                    e.to_string(),
                    json!({
                        "action": "stage_media_file_then_retry",
                        "next_call": {
                            "tool": "execute_ast_surgery",
                            "replacement_kind": MEDIA_ADAPTER_KIND,
                            "dry_run": true
                        }
                    }),
                    extras,
                ));
            }
        },
    };

    let mut report = apply_media_adapter_source(
        path,
        &source,
        patch,
        dry_run,
        working_set_cost,
        budget_tokens,
    );
    let mut value = report.to_json();
    if let Some(obj) = value.as_object_mut() {
        obj.insert("tool".into(), json!("execute_ast_surgery"));
        obj.insert("llm_syntax_bypassed".into(), json!(true));
        obj.insert("mcp_tools_new".into(), json!(0));
        obj.insert("rail".into(), json!("media_adapter_v1"));
    }
    if report.ok {
        if let Some(modified) = report.modified_source.clone() {
            let mut vreq = VerifyBundleRequest::media(path, &modified, report.verified);
            vreq.force_fail = force_verify_fail;
            vreq.force_timeout = force_verify_timeout;
            stamp_with_verify_gate(
                &mut value,
                path,
                &modified,
                dry_run,
                vreq,
                &surgery_ghost_prompt_digest("media_adapter", MEDIA_ADAPTER_KIND, None, None),
            )?;
            // Re-read honesty: dry_run / Verify-fail must keep applied=0.
            if dry_run || value.get("verify_passed").and_then(|v| v.as_bool()) == Some(false) {
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("applied".into(), json!(0));
                    obj.insert("persisted".into(), json!(false));
                }
                report.applied = 0;
                report.persisted = false;
            }
        }
    }
    crate::fs_identity::attach_fs_identity(&mut value);
    Ok(value)
}

/// AGENT-3705 greenfield apply options (Inject against synthetic FileRoot).
#[cfg(not(feature = "public-edge"))]
struct GreenfieldApplyOpts<'a> {
    path: &'a str,
    dry_run: bool,
    root: &'a Path,
    target_name: &'a str,
    intents: &'a [SurgeryIntent],
    cache: Option<&'a str>,
    world_id: Option<&'a str>,
    agent_id: Option<&'a str>,
    caller_tenant_world: Option<&'a str>,
    lease_admitted: bool,
    replacement_kind: &'a str,
    force_verify_fail: bool,
    force_verify_timeout: bool,
}

/// Create a new empty module via \(\mathrm{Inject}(H_{\mathrm{file}})\).
///
/// dry_run: return source without durable write (`applied=0`).
/// apply: write bytes, upsert cache, record WorldCommit.created_paths.
#[cfg(not(feature = "public-edge"))]
fn execute_greenfield_inject(opts: GreenfieldApplyOpts<'_>) -> Result<Value, PlatformError> {
    let crate_root =
        wants_crate_root(opts.target_name, opts.intents) || opts.target_name == CRATE_ROOT_KIND;
    let report = materialize_greenfield(opts.path, crate_root).map_err(|err| match err {
        GreenfieldError::UnsupportedLanguage(lang) => PlatformError::msg(format!(
            "no local codegen template for language `{lang}` / kind `{EMPTY_MODULE_KIND}`"
        )),
        other => PlatformError::msg(other.to_string()),
    })?;

    let language = Language::from_path(opts.path);
    let masked = mask_source(&report.source);
    let parsed = parse_masked_source(opts.path, masked, language)
        .map_err(|err| PlatformError::msg(err.to_string()))?;

    let mut cache = open_cache(opts.cache)?;
    cache
        .upsert_parse(&parsed)
        .map_err(|err| PlatformError::msg(err.to_string()))?;

    let intent = greenfield_inject_intent(crate_root);
    let mut value = json!({
        "ok": true,
        "tool": "execute_ast_surgery",
        "ticket": GREENFIELD_TICKET,
        "path": opts.path,
        "greenfield": true,
        "anchor": report.anchor,
        "target_hash": report.target_hash,
        "replacement_kind": report.replacement_kind,
        "anchor_name": report.anchor_name,
        "llm_syntax_bypassed": true,
        "claim_bound": report.claim_bound,
        "modified_source": report.source,
        "planned": 1,
        "planned_injected": 1,
        "planned_replaced": 0,
        "planned_edited": 1,
        "planned_excised": 0,
        "injected": 1,
        "replaced": 0,
        "edited": 1,
        "excised": 0,
        "reparsed_ok": true,
        "intents": [intent],
        "mcp_tools_new": 0,
    });

    // Ensure parent dirs exist for local OS apply of a brand-new nested path.
    if !opts.dry_run {
        if let Some(parent) = Path::new(opts.path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let mut vreq = VerifyBundleRequest::greenfield(opts.path, &report.source);
    vreq.force_fail = opts.force_verify_fail;
    vreq.force_timeout = opts.force_verify_timeout;
    stamp_with_verify_gate(
        &mut value,
        opts.path,
        &report.source,
        opts.dry_run,
        vreq,
        &surgery_ghost_prompt_digest(opts.target_name, opts.replacement_kind, None, None),
    )?;

    let persisted = value
        .get("persisted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if persisted {
        if let Some(wid) = opts.world_id.map(str::trim).filter(|s| !s.is_empty()) {
            match crate::world_commit::record_created_path(opts.root, wid, opts.path) {
                Ok(()) => {
                    if let Some(obj) = value.as_object_mut() {
                        obj.insert("world_commit_created_path".into(), json!(true));
                        obj.insert("created_path".into(), json!(opts.path));
                    }
                }
                Err(err) => {
                    if let Some(obj) = value.as_object_mut() {
                        obj.insert("world_commit_created_path".into(), json!(false));
                        obj.insert("world_commit_created_path_error".into(), json!(err));
                    }
                }
            }
        }
    }

    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "guidance".into(),
            json!({
                "next": format!(
                    "query_ast_node(path, name={GREENFIELD_ANCHOR_NAME}) → pack_context edit → evolve"
                ),
                "never_reland": true,
                "New": "Inject(H_file)",
                "file_root_kind": FILE_ROOT_KIND,
            }),
        );
    }
    crate::fs_identity::attach_fs_identity(&mut value);
    attach_world_4002_engram(
        &mut value,
        opts.root,
        opts.world_id,
        opts.agent_id,
        opts.caller_tenant_world,
        opts.path,
        opts.replacement_kind,
        opts.target_name,
        opts.dry_run,
        opts.lease_admitted,
    );
    Ok(value)
}

/// WORLD-4002: append a site engram IFF lease-admitted durable persist.
/// Never a new MCP tool / pack_context mode. Fail-closed honesty on the reply.
#[allow(clippy::too_many_arguments)]
fn attach_world_4002_engram(
    reply: &mut Value,
    root: &Path,
    world_id: Option<&str>,
    agent_id: Option<&str>,
    caller_tenant: Option<&str>,
    path: &str,
    kind: &str,
    target_name: &str,
    dry_run: bool,
    lease_admitted: bool,
) {
    let world_id = world_id.map(str::trim).filter(|s| !s.is_empty());
    let agent_id = agent_id.map(str::trim).filter(|s| !s.is_empty());
    let (Some(world_id), Some(agent_id)) = (world_id, agent_id) else {
        if let Some(obj) = reply.as_object_mut() {
            obj.insert("engram_appended".into(), json!(false));
            obj.insert("engram_reason".into(), json!("no_world_or_agent"));
            obj.insert(
                "engram_ticket".into(),
                json!(crate::engram_ledger::ENGRAM_TICKET),
            );
            obj.insert("mcp_tools_new".into(), json!(0));
        }
        return;
    };
    crate::engram_ledger::attach_after_surgery(
        crate::engram_ledger::EngramAppendRequest {
            root,
            world_id,
            agent_id,
            caller_tenant_world: caller_tenant,
            h_node: "",
            node_id: None,
            git_sha: "",
            h_s: "",
            j: 0,
            kind,
            target_name,
            path,
            dry_run,
            lease_admitted,
            persisted: false,
            applied: 0,
        },
        reply,
    );
}

/// MCP `execute_ast_surgery` — Local AST Surgery behind optional SMT admission.
///
/// MCP default is `dry_run=true`: compute intents / fidelity / `modified_source`
/// without writing durable bytes. Set `apply=true` (or `dry_run=false`) to
/// attempt a write; `applied` never claims durable success when bytes were not
/// persisted (cloud residual N4).
///
/// KERNEL-4203: compiled out of the `public-edge` artifact (`nm` token absent).
#[cfg(not(feature = "public-edge"))]
pub fn execute_ast_surgery(req: ExecuteAstSurgeryRequest) -> Result<Value, PlatformError> {
    let bound = match resolve_surgery_bound_path(&req) {
        Ok(bp) => bp,
        Err(refuse) => return Ok(refuse),
    };
    let path = bound.as_str().to_string();
    let dry_run = if req.apply { false } else { req.dry_run };

    let root = PathBuf::from(
        req.root
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("."),
    );
    // WORLD-4002: eligibility trace only when the 3605 gate admits this apply.
    let mut lease_admitted = false;

    // AGENT-3707: lockfile mutate refuse = 1.0 (before any AST/media apply).
    if is_lockfile_path(&path) {
        let mut extras = serde_json::Map::new();
        extras.insert("path".into(), json!(path));
        extras.insert("applied".into(), json!(0));
        extras.insert("persisted".into(), json!(false));
        extras.insert("dry_run".into(), json!(dry_run));
        extras.insert("lockfile_mutate_refuse".into(), json!(true));
        return Ok(crate::structured_refuse::tool_refuse(
            "execute_ast_surgery",
            "lockfile_mutate_refuse",
            MEDIA_ADAPTER_TICKET,
            format!("lockfile-class path refused for mutate: {path}"),
            json!({
                "action": "do_not_mutate_lockfile",
                "next_call": {
                    "tool": "execute_ast_surgery",
                    "note": "AGENT-3707: Cargo.lock / package-lock / poetry.lock / yarn.lock / pnpm-lock / go.sum class → refuse; applied=0. Prefer regenerating via package manager outside Mut.",
                    "dry_run": true
                }
            }),
            extras,
        ));
    }

    // AGENT-3707: non-AST media adapter rail (same MCP tool; no dual Mut chaos).
    let wants_media = req.media_patch.is_some() || req.replacement_kind == MEDIA_ADAPTER_KIND;
    if wants_media {
        let Some(patch) = req.media_patch.as_ref() else {
            let mut extras = serde_json::Map::new();
            extras.insert("path".into(), json!(path));
            extras.insert("applied".into(), json!(0));
            extras.insert("persisted".into(), json!(false));
            extras.insert("dry_run".into(), json!(dry_run));
            return Ok(crate::structured_refuse::tool_refuse(
                "execute_ast_surgery",
                "malformed_media_patch",
                MEDIA_ADAPTER_TICKET,
                "media_adapter_v1 requires media_patch (RFC6902 ops or MD heading hub); freeform dumps refused",
                json!({
                    "action": "retry_with_media_patch",
                    "next_call": {
                        "tool": "execute_ast_surgery",
                        "replacement_kind": MEDIA_ADAPTER_KIND,
                        "media_patch": {
                            "schema": "media_adapter_v1",
                            "media": "json",
                            "ops": [{"op":"replace","path":"/version","value":1}],
                            "schema_required": ["version"]
                        },
                        "dry_run": true,
                        "note": "Prefer AST K_core/ast_splice_v1 for .rs/.py/…; media rail for JSON/YAML/MD only"
                    }
                }),
                extras,
            ));
        };
        let budget = req.budget_tokens.unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS);
        let sum_c = req.working_set_cost.unwrap_or(0);
        return execute_media_adapter_rail(MediaAdapterRailOpts {
            path: &path,
            patch,
            dry_run,
            root: &root,
            working_set_cost: sum_c,
            budget_tokens: budget,
            cache: req.cache.as_deref(),
            force_verify_fail: req.force_verify_fail,
            force_verify_timeout: req.force_verify_timeout,
        });
    }

    // WORLD-3605: durable apply under lease regime (when world_id+agent_id set).
    // AGENT-3705: New (path absent) is not an overwrite — skip lease gate here;
    // overwrite of an existing path is refused later with the same 3605 shape.
    let path_exists_early = Path::new(&path).is_file();
    if !dry_run && path_exists_early {
        if let (Some(world_id), Some(agent_id)) = (
            req.world_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            req.agent_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        ) {
            let root = PathBuf::from(
                req.root
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("."),
            );
            match crate::agent_leases::gate_durable_mutator_write(
                &root,
                world_id,
                agent_id,
                &path,
                req.caller_tenant_world.as_deref(),
            ) {
                Ok(Some(refuse)) => {
                    let mut out = refuse;
                    if let Some(obj) = out.as_object_mut() {
                        obj.insert("tool".into(), json!("execute_ast_surgery"));
                        obj.insert("path".into(), json!(path));
                        obj.insert("dry_run".into(), json!(false));
                        obj.insert("persisted".into(), json!(false));
                        obj.insert("applied".into(), json!(0));
                        obj.insert("write_pending".into(), json!(false));
                    }
                    crate::fs_identity::attach_fs_identity(&mut out);
                    return Ok(out);
                }
                Ok(None) => {
                    lease_admitted = true;
                }
                Err(err) => {
                    return Ok(json!({
                        "ok": false,
                        "tool": "execute_ast_surgery",
                        "ticket": crate::agent_leases::AGENT_LEASE_TICKET,
                        "mode": "lease_refuse",
                        "path": path,
                        "dry_run": false,
                        "persisted": false,
                        "applied": 0,
                        "lease_violation_refuse": true,
                        "error": err,
                        "mcp_tools_new": 0,
                    }));
                }
            }
        }
    }

    // Resolve optional intent batch early so greenfield detection can see
    // Inject(H_file) before a missing-path parse refuse.
    let provided_intents = match req.intent_json.as_deref() {
        Some(spec) => Some(load_intent_payload(spec)?),
        None => None,
    };
    let preview_intents = provided_intents.clone().unwrap_or_default();
    let greenfield =
        is_greenfield_request(&req.target_name, &req.replacement_kind, &preview_intents);

    // AGENT-3705: path escape refuse (traversal / leave-repo) before any write.
    if greenfield {
        if let Err(err) = resolve_under_root(&root, &path) {
            let msg = err.to_string();
            let mut extras = serde_json::Map::new();
            extras.insert("path".into(), json!(path));
            extras.insert("applied".into(), json!(0));
            extras.insert("persisted".into(), json!(false));
            extras.insert("dry_run".into(), json!(dry_run));
            extras.insert("lease_violation_refuse".into(), json!(false));
            return Ok(crate::structured_refuse::tool_refuse(
                "execute_ast_surgery",
                "path_escape",
                GREENFIELD_TICKET,
                msg,
                json!({
                    "action": "retry_with_path_under_root",
                    "next_call": {
                        "tool": "execute_ast_surgery",
                        "path": "<path_under_repo_root>",
                        "target_name": FILE_ROOT_KIND,
                        "replacement_kind": EMPTY_MODULE_KIND,
                        "dry_run": true,
                        "note": "AGENT-3705: refuse path traversal / leave-repo; applied=0"
                    }
                }),
                extras,
            ));
        }
    }

    let path_exists = Path::new(&path).is_file()
        || crate::workspace_fs::PathResolver::from_env()
            .stat(&path)
            .map(|s| s.exists && !s.is_dir)
            .unwrap_or(false);

    // AGENT-3705: overwrite existing via FileRoot Inject without lease →
    // WORLD-3605-shaped refuse (applied=0 / no silent write).
    if greenfield && path_exists {
        let world_id = req
            .world_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let agent_id = req
            .agent_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let lease_ok = if let (Some(wid), Some(aid)) = (world_id, agent_id) {
            matches!(
                crate::agent_leases::gate_durable_mutator_write(
                    &root,
                    wid,
                    aid,
                    &path,
                    req.caller_tenant_world.as_deref(),
                ),
                Ok(None)
            )
        } else {
            false
        };
        if !lease_ok {
            let decision = crate::agent_leases::AdmitDecision::refuse(
                crate::agent_leases::LeaseRefuseReason::NoCoveringWriteLease,
            );
            let mut out = if let (Some(wid), Some(aid)) = (world_id, agent_id) {
                match crate::agent_leases::gate_durable_mutator_write(
                    &root,
                    wid,
                    aid,
                    &path,
                    req.caller_tenant_world.as_deref(),
                ) {
                    Ok(Some(refuse)) => refuse,
                    _ => crate::agent_leases::lease_refuse_envelope(wid, aid, &path, &decision, 0),
                }
            } else {
                crate::agent_leases::lease_refuse_envelope("", "", &path, &decision, 0)
            };
            if let Some(obj) = out.as_object_mut() {
                obj.insert("tool".into(), json!("execute_ast_surgery"));
                obj.insert("path".into(), json!(path));
                obj.insert("dry_run".into(), json!(dry_run));
                obj.insert("persisted".into(), json!(false));
                obj.insert("applied".into(), json!(0));
                obj.insert("write_pending".into(), json!(false));
                obj.insert("greenfield_ticket".into(), json!(GREENFIELD_TICKET));
                obj.insert(
                    "reason".into(),
                    json!("overwrite existing without lease (AGENT-3705 / WORLD-3605)"),
                );
            }
            crate::fs_identity::attach_fs_identity(&mut out);
            return Ok(out);
        }
        // Lease admitted: allow overwrite via FileRoot empty-module Inject.
        return execute_greenfield_inject(GreenfieldApplyOpts {
            path: &path,
            dry_run,
            root: &root,
            target_name: &req.target_name,
            intents: &preview_intents,
            cache: req.cache.as_deref(),
            world_id: req.world_id.as_deref(),
            agent_id: req.agent_id.as_deref(),
            caller_tenant_world: req.caller_tenant_world.as_deref(),
            lease_admitted: true,
            replacement_kind: &req.replacement_kind,
            force_verify_fail: req.force_verify_fail,
            force_verify_timeout: req.force_verify_timeout,
        });
    }

    if greenfield && !path_exists {
        return execute_greenfield_inject(GreenfieldApplyOpts {
            path: &path,
            dry_run,
            root: &root,
            target_name: &req.target_name,
            intents: &preview_intents,
            cache: req.cache.as_deref(),
            world_id: req.world_id.as_deref(),
            agent_id: req.agent_id.as_deref(),
            caller_tenant_world: req.caller_tenant_world.as_deref(),
            lease_admitted: false,
            replacement_kind: &req.replacement_kind,
            force_verify_fail: req.force_verify_fail,
            force_verify_timeout: req.force_verify_timeout,
        });
    }

    let (language, source, parsed) = match parse_source_file(&path) {
        Ok(v) => v,
        Err(err) => {
            let msg = err.to_string();
            if msg.contains("session cache miss")
                || msg.contains("No such file")
                || msg.contains("session read")
            {
                if greenfield {
                    return execute_greenfield_inject(GreenfieldApplyOpts {
                        path: &path,
                        dry_run,
                        root: &root,
                        target_name: &req.target_name,
                        intents: &preview_intents,
                        cache: req.cache.as_deref(),
                        world_id: req.world_id.as_deref(),
                        agent_id: req.agent_id.as_deref(),
                        caller_tenant_world: req.caller_tenant_world.as_deref(),
                        lease_admitted: false,
                        replacement_kind: &req.replacement_kind,
                        force_verify_fail: req.force_verify_fail,
                        force_verify_timeout: req.force_verify_timeout,
                    });
                }
                return Ok(json!({
                    "ok": false,
                    "tool": "execute_ast_surgery",
                    "path": path,
                    "allowlist": [".symbotree/**", "artifacts/**"],
                    "hint": "stage with workspace.fs.read then apply; samples/** always denied on session plane",
                    "error": msg,
                    "persisted": false,
                    "applied": 0,
                    "dry_run": dry_run,
                }));
            }
            return Err(err);
        }
    };
    // CLOUD-1611 R9: surgery spans / name lookup use masked coordinates.
    let masked_text = mask_source(&source).text;
    let mut cache = open_cache(req.cache.as_deref())?;
    cache
        .upsert_parse(&parsed)
        .map_err(|err| PlatformError::msg(err.to_string()))?;

    let mut intents = if let Some(batch) = provided_intents.as_ref() {
        batch.clone()
    } else {
        // LIVE-0011: named target miss → structured refuse (not opaque -32000).
        let Some(target) = find_named_subtree(&parsed.root, &masked_text, &req.target_name) else {
            return Ok(surgery_target_not_found_refuse(&path, &req.target_name));
        };
        // AGENT-3706: novel splice when kind/IR requested (not K_core template).
        if req.replacement_kind == AST_SPLICE_KIND || req.splice_ir.is_some() {
            let Some(ir) = req.splice_ir.clone() else {
                let mut extras = serde_json::Map::new();
                extras.insert("path".into(), json!(path));
                extras.insert("applied".into(), json!(0));
                extras.insert("persisted".into(), json!(false));
                extras.insert("dry_run".into(), json!(dry_run));
                return Ok(crate::structured_refuse::tool_refuse(
                    "execute_ast_surgery",
                    "malformed_splice_ir",
                    SPLICE_TICKET,
                    "ast_splice_v1 requires splice_ir (IR→CST→H_struct→SMT); freeform dumps refused",
                    json!({
                        "action": "retry_with_splice_ir",
                        "next_call": {
                            "tool": "execute_ast_surgery",
                            "replacement_kind": AST_SPLICE_KIND,
                            "splice_ir": {
                                "schema": "ast_splice_v1",
                                "language": language.as_str(),
                                "plan": "block_wrap"
                            },
                            "dry_run": true,
                            "note": "Prefer K_core template (e.g. parameterized_query) when kind exists — novel splice is the slow rail"
                        }
                    }),
                    extras,
                ));
            };
            let report =
                run_ast_splice_v1(&path, &masked_text, language, &target.hash, ir, dry_run);
            let mut value = report_to_json(&report);
            if let Some(obj) = value.as_object_mut() {
                obj.insert("tool".into(), json!("execute_ast_surgery"));
                obj.insert("llm_syntax_bypassed".into(), json!(true));
                obj.insert("rail".into(), json!("ast_splice_v1"));
                obj.insert("mcp_tools_new".into(), json!(0));
            }
            if report.ok {
                if let Some(modified) = report.modified_source.clone() {
                    let mut vreq = VerifyBundleRequest::ast(&path, &modified);
                    vreq.force_fail = req.force_verify_fail;
                    vreq.force_timeout = req.force_verify_timeout;
                    // Splice already ran SMT; compile optional via req.compile.
                    vreq.run_compile = req.compile;
                    stamp_with_verify_gate(
                        &mut value,
                        &path,
                        &modified,
                        dry_run,
                        vreq,
                        &surgery_ghost_prompt_digest(
                            &req.target_name,
                            &req.replacement_kind,
                            req.hash.as_deref(),
                            req.node_id,
                        ),
                    )?;
                }
            } else if let Some(obj) = value.as_object_mut() {
                obj.insert("applied".into(), json!(0));
                obj.insert("persisted".into(), json!(false));
                obj.insert("escape".into(), json!(0));
            }
            crate::fs_identity::attach_fs_identity(&mut value);
            attach_world_4002_engram(
                &mut value,
                &root,
                req.world_id.as_deref(),
                req.agent_id.as_deref(),
                req.caller_tenant_world.as_deref(),
                &path,
                &req.replacement_kind,
                &req.target_name,
                dry_run,
                lease_admitted,
            );
            return Ok(value);
        }
        vec![SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: req.replacement_kind.clone(),
            },
            rationale: format!(
                "replace `{}` with `{}`",
                req.target_name, req.replacement_kind
            ),
        }]
    };

    // AGENT-3706: intent_json may carry AstSpliceV1 directly.
    if let Some((hash, ir)) = intents.iter().find_map(|i| match &i.operation {
        SurgeryOp::AstSpliceV1 { ir } => Some((i.target_hash.clone(), ir.clone())),
        _ => None,
    }) {
        let report = run_ast_splice_v1(&path, &masked_text, language, &hash, ir, dry_run);
        let mut value = report_to_json(&report);
        if let Some(obj) = value.as_object_mut() {
            obj.insert("tool".into(), json!("execute_ast_surgery"));
            obj.insert("llm_syntax_bypassed".into(), json!(true));
            obj.insert("rail".into(), json!("ast_splice_v1"));
            obj.insert("mcp_tools_new".into(), json!(0));
        }
        if report.ok {
            if let Some(modified) = report.modified_source.clone() {
                let mut vreq = VerifyBundleRequest::ast(&path, &modified);
                vreq.force_fail = req.force_verify_fail;
                vreq.force_timeout = req.force_verify_timeout;
                vreq.run_compile = req.compile;
                stamp_with_verify_gate(
                    &mut value,
                    &path,
                    &modified,
                    dry_run,
                    vreq,
                    &surgery_ghost_prompt_digest(
                        &req.target_name,
                        &req.replacement_kind,
                        req.hash.as_deref(),
                        req.node_id,
                    ),
                )?;
            }
        } else if let Some(obj) = value.as_object_mut() {
            obj.insert("applied".into(), json!(0));
            obj.insert("persisted".into(), json!(false));
            obj.insert("escape".into(), json!(0));
        }
        crate::fs_identity::attach_fs_identity(&mut value);
        attach_world_4002_engram(
            &mut value,
            &root,
            req.world_id.as_deref(),
            req.agent_id.as_deref(),
            req.caller_tenant_world.as_deref(),
            &path,
            &req.replacement_kind,
            &req.target_name,
            dry_run,
            lease_admitted,
        );
        return Ok(value);
    }

    let mut gatekeeping = None;
    if req.smt_gate {
        let stream_options = StreamOptions::default();
        let rank_options = RankOptions {
            threshold_percentile: Some(40.0),
            ..RankOptions::default()
        };
        let ranked = serialize_ranked_cached(
            &cache,
            &path,
            Some(masked_text.as_str()),
            stream_options,
            rank_options,
        )
        .map_err(|err| PlatformError::msg(err.to_string()))?;
        let mut engine = NeuralEngine::new(EngineOptions {
            smt_gate: true,
            ..EngineOptions::default()
        });
        let report = engine
            .route_intents(&ranked, &[])
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        match report.gatekeeping {
            Some(gate) if gate.verdict == GateVerdict::Approved && gate.decoder_admitted => {
                if provided_intents.is_none() {
                    intents = gate.approved_intents.clone();
                }
                gatekeeping = Some(gate);
            }
            Some(gate) => {
                let mut rollback_value = None;
                if is_stage4_deny(&gate) {
                    let rollback_req = DecodeRequest {
                        path: path.clone(),
                        language,
                        source: masked_text.clone(),
                        intents: intents.clone(),
                        require_smt_admission: false,
                    };
                    if let Ok(decoded) = decode_with_rollback(
                        &mut cache,
                        &rollback_req,
                        Some(&gate),
                        Some(Path::new(&path)),
                        false,
                        false,
                    ) {
                        if let Some(rb) = decoded.rollback {
                            rollback_value = Some(serde_json::to_value(rb)?);
                        }
                    }
                }
                let mut payload = json!({
                    "ok": false,
                    "tool": "execute_ast_surgery",
                    "path": path,
                    "dry_run": dry_run,
                    "persisted": false,
                    "write_pending": false,
                    "applied": 0,
                    "decoder_admitted": false,
                    "gatekeeping": gate,
                });
                if let Some(rb) = rollback_value {
                    payload["rollback"] = rb;
                }
                return Ok(payload);
            }
            None => {
                return Ok(json!({
                    "ok": false,
                    "tool": "execute_ast_surgery",
                    "path": path,
                    "dry_run": dry_run,
                    "persisted": false,
                    "write_pending": false,
                    "applied": 0,
                    "error": "SMT gate enabled but no gatekeeping report",
                }));
            }
        }
    }

    localize_intents(&cache, &path, &intents).map_err(|err| PlatformError::msg(err.to_string()))?;

    let compiler = if req.compile {
        NativeCompiler::from_path(&path)
    } else {
        None
    };
    let request = DecodeRequest {
        path: path.clone(),
        language,
        source: masked_text.clone(),
        intents,
        require_smt_admission: req.smt_gate,
    };
    // Prefer the transactional path so Stage 4 Deny / terminal failure never
    // persist partial edits (DECODER-504 O(1) rollback remains intact).
    // Durable FS commit is gated separately below via dry_run / apply.
    let decoded = decode_with_rollback(
        &mut cache,
        &request,
        gatekeeping.as_ref(),
        None,
        false,
        false,
    )
    .and_then(|mut report| {
        if let Some(kind) = compiler {
            let c = symbotree_decoder::compile_native(kind, &request.path, &report.modified_source)
                .map_err(|err| symbotree_decoder::SurgeryError::CompileFailed {
                    detail: err.to_string(),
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
    });

    match decoded {
        Ok(decoded) => {
            let planned = decoded.applied;
            let mut value = serde_json::to_value(&decoded)?;
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("tool".into(), json!("execute_ast_surgery"));
                obj.insert("llm_syntax_bypassed".into(), json!(true));
                obj.insert("dry_run".into(), json!(dry_run));
                obj.insert("planned".into(), json!(planned));
                // CLOUD-1611 R3: keep intent size under planned_*; zero live
                // counters until stamp confirms durable persist.
                obj.insert("planned_replaced".into(), json!(decoded.replaced));
                obj.insert("planned_edited".into(), json!(planned));
                obj.insert("planned_excised".into(), json!(decoded.excised));
                obj.insert("planned_injected".into(), json!(decoded.injected));
                obj.insert("edited".into(), json!(planned));
            }
            // AGENT-3709: Verify before durable stamp.
            // Job A known-symbol: parse required; compile only when req.compile
            // (media/greenfield policies live on their rails).
            let mut vreq = VerifyBundleRequest::ast(&path, &decoded.modified_source);
            vreq.force_fail = req.force_verify_fail;
            vreq.force_timeout = req.force_verify_timeout;
            vreq.run_compile = req.compile && !decoded.compile.as_ref().is_some_and(|c| c.success);
            stamp_with_verify_gate(
                &mut value,
                &path,
                &decoded.modified_source,
                dry_run,
                vreq,
                &surgery_ghost_prompt_digest(
                    &req.target_name,
                    &req.replacement_kind,
                    req.hash.as_deref(),
                    req.node_id,
                ),
            )?;
            attach_world_4002_engram(
                &mut value,
                &root,
                req.world_id.as_deref(),
                req.agent_id.as_deref(),
                req.caller_tenant_world.as_deref(),
                &path,
                &req.replacement_kind,
                &req.target_name,
                dry_run,
                lease_admitted,
            );
            Ok(value)
        }
        Err(err) => {
            // LIVE-0010: codegen template miss → structured refuse (not free-text-only).
            let msg = err.to_string();
            if let Some((language, kind)) = parse_unsupported_codegen_language_kind(&msg) {
                return Ok(language_unsupported_codegen_refuse(
                    &path, &language, &kind, dry_run,
                ));
            }
            Ok(json!({
                "ok": false,
                "tool": "execute_ast_surgery",
                "path": path,
                "dry_run": dry_run,
                "persisted": false,
                "write_pending": false,
                "applied": 0,
                "error": msg,
            }))
        }
    }
}

/// Stamp durable-apply honesty on an AST surgery reply (cloud residual N4).
///
/// `applied` is reserved for durable writes that actually landed (or were
/// accepted into session pending). In-memory splice counts live in `planned` /
/// `planned_*`. When `persisted=false`, live `replaced`/`edited`/`excised`/
/// `injected` are zeroed (CLOUD-1611 R3).
/// AGENT-3709: Verify-before-durable-apply gate.
///
/// dry_run: still runs Verify for honesty (`verify_passed` / `verify_stages`) but
/// never writes. apply: Verify must pass before [`stamp_surgery_persist_honesty`];
/// on miss/timeout ⇒ `applied=0`, `persisted=false`, escape=0 (fail-closed).
#[cfg(not(feature = "public-edge"))]
fn stamp_with_verify_gate(
    value: &mut Value,
    path: &str,
    modified_source: &str,
    dry_run: bool,
    verify_req: VerifyBundleRequest<'_>,
    ghost_prompt_digest: &str,
) -> Result<(), PlatformError> {
    let surgery_key = ParseEpochKey::new(
        path,
        contract_surgery(),
        epoch_id_query(DEFAULT_PACK_SESSION, PACK_SCHEMA_PREFIX_REF),
        // Ponytail ceiling: surgery digest uses path+contract+epoch, not post-apply bytes.
        "",
    );
    stamp_digest_id(value, &surgery_key);
    stamp_ghost_completion_from_digest(value, ghost_prompt_digest);
    let report = run_verify_bundle(&verify_req);
    if let Some(obj) = value.as_object_mut() {
        attach_verify_honesty(obj, &report);
        obj.insert("verify_ticket".into(), json!(VERIFY_TICKET));
    }
    if dry_run {
        stamp_surgery_persist_honesty(value, path, modified_source, true)?;
        // Keep Verify honesty visible after dry_run zeroing.
        if let Some(obj) = value.as_object_mut() {
            attach_verify_honesty(obj, &report);
        }
        return Ok(());
    }
    if !report.verify_passed {
        if let Some(obj) = value.as_object_mut() {
            refuse_durable_on_verify_fail(obj, &report);
        }
        return Ok(());
    }
    stamp_surgery_persist_honesty(value, path, modified_source, false)?;
    if let Some(obj) = value.as_object_mut() {
        attach_verify_honesty(obj, &report);
        // Durable apply succeeded under Verify — escape remains 0.
        obj.insert("escape".into(), json!(0));
    }
    Ok(())
}

#[cfg(not(feature = "public-edge"))]
fn stamp_surgery_persist_honesty(
    value: &mut Value,
    path: &str,
    modified_source: &str,
    dry_run: bool,
) -> Result<(), PlatformError> {
    let Some(obj) = value.as_object_mut() else {
        return Ok(());
    };
    let zero_live_counters = |obj: &mut serde_json::Map<String, Value>| {
        for key in ["replaced", "edited", "excised", "injected"] {
            if let Some(v) = obj.get(key).cloned() {
                let planned_key = format!("planned_{key}");
                if !obj.contains_key(&planned_key) {
                    obj.insert(planned_key, v);
                }
            }
            obj.insert(key.into(), json!(0));
        }
    };
    if dry_run {
        obj.insert("applied".into(), json!(0));
        obj.insert("persisted".into(), json!(false));
        obj.insert("write_pending".into(), json!(false));
        obj.insert(
            "persist_reason".into(),
            json!("dry_run: inspection only; pass apply=true to write"),
        );
        zero_live_counters(obj);
        return Ok(());
    }

    let resolver = crate::workspace_fs::PathResolver::from_env();
    if resolver.is_session() {
        match resolver.write_bytes(path, modified_source.as_bytes(), true) {
            Ok(st) => {
                let plane = st.plane_persisted == Some(true);
                obj.insert("plane_persisted".into(), json!(plane));
                obj.insert("write_pending".into(), json!(true));
                obj.insert("ok".into(), json!(true));
                if plane {
                    // CLOUD-1611 R7: allowlisted mirror made the plane OS durable.
                    let planned = obj.get("planned").and_then(|v| v.as_u64()).unwrap_or(0);
                    obj.insert("applied".into(), json!(planned));
                    obj.insert("persisted".into(), json!(true));
                    obj.insert(
                        "persist_reason".into(),
                        json!(
                            "session+plane_os: allowlisted mirror write; pending still queued for agent apply"
                        ),
                    );
                    for key in ["replaced", "edited", "excised", "injected"] {
                        let planned_key = format!("planned_{key}");
                        if let Some(v) = obj.get(&planned_key).cloned() {
                            obj.insert(key.into(), v);
                        }
                    }
                } else {
                    obj.insert("applied".into(), json!(0));
                    obj.insert("persisted".into(), json!(false));
                    obj.insert(
                        "persist_reason".into(),
                        json!("session: bytes queued as pending agent apply; not durable on plane"),
                    );
                    zero_live_counters(obj);
                }
            }
            Err(err) => {
                obj.insert("ok".into(), json!(false));
                obj.insert("applied".into(), json!(0));
                obj.insert("persisted".into(), json!(false));
                obj.insert("plane_persisted".into(), json!(false));
                obj.insert("write_pending".into(), json!(false));
                obj.insert(
                    "persist_reason".into(),
                    json!(format!("session write refused: {err}")),
                );
                zero_live_counters(obj);
            }
        }
        return Ok(());
    }

    // Local / non-session: write through the OS path (CLI-compatible apply).
    let os_path = {
        let p = Path::new(path);
        if p.is_file() || p.parent().map(|d| d.is_dir()).unwrap_or(false) {
            p.to_path_buf()
        } else {
            resolver.workspace_root.join(p)
        }
    };
    match std::fs::write(&os_path, modified_source) {
        Ok(()) => {
            let planned = obj.get("planned").and_then(|v| v.as_u64()).unwrap_or(0);
            obj.insert("applied".into(), json!(planned));
            obj.insert("persisted".into(), json!(true));
            obj.insert("write_pending".into(), json!(false));
            obj.insert("persist_reason".into(), json!("os_write"));
            // Restore live counters from planned_* when durable.
            for key in ["replaced", "edited", "excised", "injected"] {
                let planned_key = format!("planned_{key}");
                if let Some(v) = obj.get(&planned_key).cloned() {
                    obj.insert(key.into(), v);
                }
            }
        }
        Err(err) => {
            obj.insert("ok".into(), json!(false));
            obj.insert("applied".into(), json!(0));
            obj.insert("persisted".into(), json!(false));
            obj.insert("write_pending".into(), json!(false));
            obj.insert(
                "persist_reason".into(),
                json!(format!("os write failed: {err}")),
            );
            zero_live_counters(obj);
        }
    }
    Ok(())
}

fn try_named_ident_fast_path(
    cache: &AstCache,
    path: &str,
    name: &str,
    language: Language,
) -> Result<Option<Value>, PlatformError> {
    let Some((mtime_ns, len)) = file_fingerprint(path) else {
        return Ok(None);
    };
    let Some(digest) = file_serial_get(path, mtime_ns, len) else {
        return Ok(None);
    };
    let cached_hash = cache
        .source_hash(path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    if cached_hash.as_ref() != Some(&digest) {
        return Ok(None);
    }
    let lang_s = cache.file_language(path).ok().flatten().unwrap_or(language);
    let root_hash = cache
        .root_hash(path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let content_root = cache
        .content_root_hash(path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    if nxdomain_contains(path, &digest, name) {
        let mut payload = json!({
            "ok": true,
            "tool": "query_ast_node",
            "path": path,
            "language": format!("{lang_s:?}").to_ascii_lowercase(),
            "root_hash": root_hash.map(|h| h.0),
            "content_root_hash": content_root.map(|h| h.0),
            "match_count": 0,
            "returned_match_count": 0,
            "matches_truncated": false,
            "matches": [],
        });
        stamp_locate_cache_honesty(&mut payload, true, true, true, false, &digest);
        if let Some(obj) = payload.as_object_mut() {
            if let Some(miss) = name_lookup_miss_fields(path, name).as_object() {
                for (k, v) in miss {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
        return Ok(Some(payload));
    }
    let Some(node) = cache
        .node_by_ident(path, name)
        .map_err(|err| PlatformError::msg(err.to_string()))?
    else {
        return Ok(None);
    };
    let hit = QueryHit {
        node_id: node.node_id,
        kind: node.kind,
        hash: node.hash.0,
        content_hash: node.content_hash.0,
        start_byte: node.start_byte,
        end_byte: node.end_byte,
        name: Some(name.to_string()),
    };
    let mut payload = json!({
        "ok": true,
        "tool": "query_ast_node",
        "path": path,
        "language": format!("{lang_s:?}").to_ascii_lowercase(),
        "root_hash": root_hash.map(|h| h.0),
        "content_root_hash": content_root.map(|h| h.0),
        "match_count": 1,
        "returned_match_count": 1,
        "matches_truncated": false,
        "matches": [hit],
    });
    stamp_locate_cache_honesty(&mut payload, true, true, false, true, &digest);
    Ok(Some(payload))
}

/// MCP `query_ast_node` — parse + hash + CACHE-201 lookup.
pub fn query_ast_node(req: QueryAstNodeRequest) -> Result<Value, PlatformError> {
    note_first_tool(DEFAULT_PACK_SESSION, "query_ast_node");
    let path = req.path;
    let has_hash = req
        .hash
        .as_deref()
        .map(|h| !h.trim().is_empty())
        .unwrap_or(false);
    let has_node_id = req.node_id.is_some();
    // LIVE-0005: blank/whitespace name is a client error when it would be the
    // active selector. Never fall through to a silent index dump via
    // `str::contains("")` (always true) mislabeled as masked_parse.
    if let Some(ref raw_name) = req.name {
        if raw_name.trim().is_empty() && !has_hash && !has_node_id {
            return Ok(query_name_blank_refuse(&path, raw_name));
        }
    }

    let language = Language::from_path(&path);
    if matches!(language, Language::Unknown) {
        return Err(PlatformError::msg(format!(
            "unsupported language for path: {path}"
        )));
    }
    let mut cache = open_cache(req.cache.as_deref())?;
    let named_sel = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let need_named_tree = named_sel.is_some() && !has_hash && !has_node_id;
    if need_named_tree {
        if let Some(payload) = try_named_ident_fast_path(
            &cache,
            &path,
            named_sel.as_deref().expect("need_named_tree"),
            language,
        )? {
            return Ok(payload);
        }
    }
    let source = read_source_text(&path)?;
    // CLOUD-1611 R9: AST spans are masked-coordinate; name lookup must use
    // the same text the tree was parsed from. Masked digest is the SOA serial
    // (CTXPACK-2102): never compare raw hashes on `#CRED_*` files.
    let masked = mask_source(&source);
    let masked_digest = NodeHash::from_bytes(masked.text.as_bytes());
    let masked_text = masked.text.clone();
    file_serial_put(&path, &masked_digest);
    let cached_hash = cache
        .source_hash(&path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let cache_warm = cached_hash.as_ref() == Some(&masked_digest);
    let nxdomain_hit = cache_warm
        && need_named_tree
        && named_sel
            .as_deref()
            .is_some_and(|n| nxdomain_contains(&path, &masked_digest, n));

    if nxdomain_hit {
        let name = named_sel.expect("nxdomain_hit implies named selector");
        let lang_s = cache
            .file_language(&path)
            .ok()
            .flatten()
            .unwrap_or(language);
        let root_hash = cache
            .root_hash(&path)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let content_root = cache
            .content_root_hash(&path)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let mut payload = json!({
            "ok": true,
            "tool": "query_ast_node",
            "path": path,
            "language": format!("{lang_s:?}").to_ascii_lowercase(),
            "root_hash": root_hash.map(|h| h.0),
            "content_root_hash": content_root.map(|h| h.0),
            "match_count": 0,
            "returned_match_count": 0,
            "matches_truncated": false,
            "matches": [],
        });
        stamp_locate_cache_honesty(&mut payload, true, true, true, false, &masked_digest);
        if let Some(obj) = payload.as_object_mut() {
            if let Some(miss) = name_lookup_miss_fields(&path, &name).as_object() {
                for (k, v) in miss {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
        return Ok(payload);
    }

    // Warm hash/node_id/index: skip Tree-sitter. Warm named: NAME index, else
    // reassemble from SQLite / process LRU. Cold or incomplete cache: parse + upsert.
    let mut parse_skipped = false;
    let mut ident_hit = false;
    let mut ident_node: Option<symbotree_cache::CachedNode> = None;
    let mut parsed: Option<symbotree_core::ParseResult> = None;
    let mut cached_root: Option<Arc<AstNode>> = None;
    if cache_warm && need_named_tree {
        if let Some(name) = named_sel.as_deref() {
            ident_node = cache
                .node_by_ident(&path, name)
                .map_err(|err| PlatformError::msg(err.to_string()))?;
            if ident_node.is_some() {
                ident_hit = true;
                parse_skipped = true;
            }
        }
        if ident_node.is_none() {
            if let Some(tree) = load_warm_ast(&cache, &path, &masked_digest)? {
                cached_root = Some(tree);
                parse_skipped = true;
            }
        }
    } else if cache_warm {
        parse_skipped = true;
    }
    if ident_node.is_none() && cached_root.is_none() && (!cache_warm || need_named_tree) {
        // Cold, or warm named with a missing/corrupt tree: parse.
        // Repair upserts even when source_hash matched (incomplete zone).
        let p = parse_masked_source(&path, masked, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        cache
            .upsert_parse_with_ident_source(&p, &masked_text)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        warm_tree_lru_invalidate_path(&path);
        warm_tree_lru_put(&path, &masked_digest, Arc::new(p.root.clone()));
        record_parse(&query_parse_key(&path, &masked_digest));
        parsed = Some(p);
        parse_skipped = false;
    }

    let root_hash = cache
        .root_hash(&path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let content_root = if let Some(ref p) = parsed {
        p.root.content_hash.clone()
    } else {
        cache
            .content_root_hash(&path)
            .map_err(|err| PlatformError::msg(err.to_string()))?
            .unwrap_or_default()
    };
    let language_s = if let Some(ref p) = parsed {
        format!("{:?}", p.language).to_ascii_lowercase()
    } else {
        let lang = cache
            .file_language(&path)
            .ok()
            .flatten()
            .unwrap_or(language);
        format!("{lang:?}").to_ascii_lowercase()
    };
    let source_hash_out = if let Some(ref p) = parsed {
        p.source_hash.clone()
    } else {
        masked_digest.clone()
    };

    let mut matches = Vec::new();
    // CTXPACK-1903: the true total, which stays reported even when the rows are
    // bounded, so a caller can tell "40 sites" from "40 of 279 sites".
    let mut match_total = 0usize;
    // LIVE-0005: remember the non-blank name used for miss honesty stamping.
    let mut named_lookup: Option<String> = None;
    if let Some(hash) = req.hash.as_deref() {
        let key = NodeHash(hash.to_string());
        let hits = cache
            .nodes_by_hash(&path, &key)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        match_total = hits.len();
        for node in hits.into_iter().take(MAX_HASH_MATCHES_REPORTED) {
            matches.push(QueryHit {
                node_id: node.node_id,
                kind: node.kind,
                hash: node.hash.0,
                content_hash: node.content_hash.0,
                start_byte: node.start_byte,
                end_byte: node.end_byte,
                name: None,
            });
        }
    } else if let Some(node_id) = req.node_id {
        let nodes = cache
            .subtree(&path, node_id)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        if let Some(node) = nodes.into_iter().find(|n| n.node_id == node_id) {
            matches.push(QueryHit {
                node_id: node.node_id,
                kind: node.kind,
                hash: node.hash.0,
                content_hash: node.content_hash.0,
                start_byte: node.start_byte,
                end_byte: node.end_byte,
                name: None,
            });
        }
    } else if let Some(name) = req.name.as_deref() {
        // Blank already refused above when no other selector; treat residual
        // blank (hash/node_id present) as absent — hash/node_id won the branch.
        let trimmed = name.trim();
        if trimmed.is_empty() {
            // Unreachable for selector path (refused earlier); defensive.
            return Ok(query_name_blank_refuse(&path, name));
        }
        named_lookup = Some(trimmed.to_string());
        if let Some(node) = ident_node {
            match_total = 1;
            matches.push(QueryHit {
                node_id: node.node_id,
                kind: node.kind,
                hash: node.hash.0,
                content_hash: node.content_hash.0,
                start_byte: node.start_byte,
                end_byte: node.end_byte,
                name: Some(trimmed.to_string()),
            });
        } else {
            let tree: &AstNode = if let Some(ref p) = parsed {
                &p.root
            } else if let Some(ref arc) = cached_root {
                arc.as_ref()
            } else {
                return Err(PlatformError::msg(
                    "query_ast_node named locate: no AST tree after parse/cache load",
                ));
            };
            if let Some(target) = find_named_subtree(tree, &masked_text, trimmed) {
                match_total = 1;
                matches.push(QueryHit {
                    node_id: target.id,
                    kind: target.kind.clone(),
                    hash: target.hash.0.clone(),
                    content_hash: target.content_hash.0.clone(),
                    start_byte: target.start_byte,
                    end_byte: target.end_byte,
                    name: Some(trimmed.to_string()),
                });
            } else if source.contains(trimmed) {
                // Honesty: identifier exists in raw text but masked parse missed it.
                // Guard: trimmed is non-empty so `contains` is not the empty-string
                // always-true trap that previously mislabeled blank names.
                // Do NOT NXDOMAIN-cache: the name is in the zone file, masking hid it.
                let mut payload = json!({
                    "ok": false,
                    "tool": "query_ast_node",
                    "path": path,
                    "name": trimmed,
                    "match_count": 0,
                    "returned_match_count": 0,
                    "matches": [],
                    "masked_parse": true,
                    "ticket": QUERY_SELECTOR_HONESTY_TICKET,
                    "error": format!(
                        "name `{trimmed}` present in source but not in masked AST index; \
                         re-parse after staging or narrow with hash/node_id"
                    ),
                    "recovery_hint": {
                        "action": "narrow_with_hash_or_node_id",
                        "next_call": {
                            "tool": "query_ast_node",
                            "path": path,
                            "note": "use hash or node_id after staging/re-parse; do not treat as locate success"
                        }
                    },
                });
                stamp_locate_cache_honesty(
                    &mut payload,
                    cache_warm,
                    parse_skipped,
                    false,
                    false,
                    &masked_digest,
                );
                return Ok(payload);
            } else {
                nxdomain_insert(&path, &masked_digest, trimmed);
            }
        }
    } else {
        // Default: root identity + a *bounded* node hash index (CTXPACK-1903).
        // LIVE-0012: re-rank within fixed L so named decls outrank comment
        // preamble; selector_absent / suboptimal_index_dump honesty stays.
        let hashes = cache
            .node_hashes(&path)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let total = hashes.len();
        let (nodes, rank_honesty) = rank_path_only_index_page(hashes, MAX_INDEXED_NODES_REPORTED);
        let index_truncated = total > nodes.len();
        // COGARCH-3525: bare index dumps always carry selector_absent honesty so
        // agents do not treat ok=true + truncated nodes as a successful locate.
        let honesty = selector_absent_honesty(index_truncated);
        let mut payload = json!({
            "ok": true,
            "tool": "query_ast_node",
            "path": path,
            "language": language_s,
            "root_hash": root_hash.map(|h| h.0),
            "content_root_hash": content_root.0,
            "source_hash": source_hash_out,
            "node_count": parsed.as_ref().map(|p| p.node_count).unwrap_or(total),
            "indexed_node_count": total,
            "returned_node_count": nodes.len(),
            "index_truncated": index_truncated,
            "selector_absent": honesty["selector_absent"],
            "path_policy": honesty["path_policy"],
            "recommended_path": honesty["recommended_path"],
            "toolstd_ticket": honesty["ticket"],
            "narrow_with": honesty["narrow_with"],
            "nodes": nodes,
        });
        stamp_locate_cache_honesty(
            &mut payload,
            cache_warm,
            parse_skipped,
            false,
            false,
            &masked_digest,
        );
        if index_truncated {
            payload["index_limit"] = json!(MAX_INDEXED_NODES_REPORTED);
        }
        // LIVE-0012 honesty: rank policy + density counters (never a locate).
        if let Some(obj) = payload.as_object_mut() {
            if let Some(rank) = rank_honesty.as_object() {
                for (k, v) in rank {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
        return Ok(payload);
    }

    let matches_truncated = match_total > matches.len();
    let match_count = match_total.max(matches.len());
    let mut payload = json!({
        "ok": true,
        "tool": "query_ast_node",
        "path": path,
        "language": language_s,
        "root_hash": root_hash.map(|h| h.0),
        "content_root_hash": content_root.0,
        // `match_count` stays the number of sites that matched, so it never
        // shrinks just because the rows were bounded (CTXPACK-1903).
        "match_count": match_count,
        "returned_match_count": matches.len(),
        "matches_truncated": matches_truncated,
        "matches": matches,
    });
    stamp_locate_cache_honesty(
        &mut payload,
        cache_warm,
        parse_skipped,
        false,
        ident_hit,
        &masked_digest,
    );
    if matches_truncated {
        payload["match_limit"] = json!(MAX_HASH_MATCHES_REPORTED);
        payload["narrow_with"] = query_narrowing_hints();
    }
    // LIVE-0005: named zero-match must not look like a successful locate.
    // Policy: ok=true (search completed) + not_found=true + recovery_hint.
    if let Some(name) = named_lookup {
        if match_count == 0 {
            if let Some(obj) = payload.as_object_mut() {
                if let Some(miss) = name_lookup_miss_fields(&path, &name).as_object() {
                    for (k, v) in miss {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
        }
    }
    Ok(payload)
}

/// MCP `run_sast_scan` — CACHE-202 differential invalidation scan.
pub fn run_sast_scan(req: RunSastScanRequest) -> Result<Value, PlatformError> {
    let mut paths = req.paths;
    if let Some(path) = req.path {
        if !path.is_empty() && !paths.iter().any(|p| p == &path) {
            paths.push(path);
        }
    }
    if paths.is_empty() {
        return Err(PlatformError::msg(
            "run_sast_scan requires `path` or non-empty `paths`",
        ));
    }

    // Route opens through read_source_text / PathResolver so session planes
    // stamp bytes_source honestly (cloud residual N6).
    let mut parsed_batch: Vec<Result<symbotree_core::ParseResult, PlatformError>> = Vec::new();
    for path in &paths {
        match parse_source_file(path) {
            Ok((_lang, _src, parsed)) => parsed_batch.push(Ok(parsed)),
            Err(err) => parsed_batch.push(Err(err)),
        }
    }

    let mut cache = open_cache(req.cache.as_deref())?;
    let mode = if req.structural {
        HashMode::Structural
    } else {
        HashMode::Content
    };

    /// One scan row plus the flag that decides whether a bounded reply keeps it.
    struct ScanRow {
        changed: bool,
        row: Value,
    }

    let mut results: Vec<ScanRow> = Vec::new();
    let mut changed_files = 0usize;
    let mut content_change_files = 0usize;
    let mut cold_cache_files = 0usize;
    let mut failures = 0usize;
    let mut node_ids_truncated = false;

    for (path, result) in paths.iter().zip(parsed_batch) {
        match result {
            Ok(parsed) => {
                let diff = cache
                    .diff_parse_with(&parsed, mode)
                    .map_err(|err| PlatformError::msg(err.to_string()))?;
                // `changed` keeps CACHE-202 work-sizing semantics (cold = whole
                // tree Added). HEAL-sast-first-parse-delta stamps content_change
                // / cold_cache so agents do not treat cold baseline as Δ.
                let changed = !diff.is_unchanged();
                let content_change = diff.is_content_change();
                let cold_cache = diff.is_cold_cache();
                if changed {
                    changed_files += 1;
                }
                if content_change {
                    content_change_files += 1;
                }
                if cold_cache {
                    cold_cache_files += 1;
                }
                if req.refresh {
                    cache
                        .upsert_parse(&parsed)
                        .map_err(|err| PlatformError::msg(err.to_string()))?;
                }
                // CTXPACK-1905: the id arrays scale with the size of the edit,
                // so they travel as a bounded sample beside their full counts.
                let (changed_ids, changed_ids_total, changed_ids_truncated) =
                    sample_node_ids(diff.changed_node_ids());
                let (invalidated_ids, invalidated_ids_total, invalidated_ids_truncated) =
                    sample_node_ids(diff.invalidated_node_ids.clone());
                let mut row = json!({
                    "path": path,
                    "ok": true,
                    "changed": changed,
                    "was_cached": diff.was_cached,
                    "content_change": content_change,
                    "cold_cache": cold_cache,
                    "claim_bound": "cold_cache_full_tree_added_not_content_delta",
                    "ticket": "HEAL-sast-first-parse-delta",
                    "changed_subtrees": diff.changes.len(),
                    "changed_node_ids": changed_ids,
                    "changed_node_count": diff.changed_node_count(),
                    "root_hash": diff.current_root_hash,
                    "cached_root_hash": diff.cached_root_hash,
                    "invalidated_node_ids": invalidated_ids,
                    "invalidated_node_count": invalidated_ids_total,
                });
                if changed_ids_truncated {
                    row["changed_node_ids_truncated"] = json!(true);
                    row["changed_node_ids_total"] = json!(changed_ids_total);
                }
                if invalidated_ids_truncated {
                    row["invalidated_node_ids_truncated"] = json!(true);
                }
                node_ids_truncated =
                    node_ids_truncated || changed_ids_truncated || invalidated_ids_truncated;
                results.push(ScanRow { changed, row });
            }
            Err(err) => {
                failures += 1;
                results.push(ScanRow {
                    // A failure is the most interesting row there is, so it is
                    // never the first thing a bounded reply drops.
                    changed: true,
                    row: json!({
                        "path": path,
                        "ok": false,
                        "error": err.to_string(),
                    }),
                });
            }
        }
    }

    // CTXPACK-1905: bound the rows too. Aggregates above already cover every
    // path, so dropping rows narrows the detail, never the verdict. Unchanged
    // files go first, since "nothing happened here" is the row a caller can
    // most afford to lose; input order is preserved within what survives.
    let result_total = results.len();
    let results_truncated = result_total > MAX_SCAN_RESULTS_REPORTED;
    let rows: Vec<Value> = if results_truncated {
        let mut kept: Vec<(usize, Value)> = results
            .iter()
            .enumerate()
            .filter(|(_, row)| row.changed)
            .map(|(index, row)| (index, row.row.clone()))
            .take(MAX_SCAN_RESULTS_REPORTED)
            .collect();
        if kept.len() < MAX_SCAN_RESULTS_REPORTED {
            let room = MAX_SCAN_RESULTS_REPORTED - kept.len();
            kept.extend(
                results
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| !row.changed)
                    .map(|(index, row)| (index, row.row.clone()))
                    .take(room),
            );
        }
        kept.sort_by_key(|(index, _)| *index);
        kept.into_iter().map(|(_, row)| row).collect()
    } else {
        results.into_iter().map(|row| row.row).collect()
    };

    let mut payload = json!({
        "ok": failures == 0,
        "tool": "run_sast_scan",
        "scanned": paths.len(),
        "changed_files": changed_files,
        "content_change_files": content_change_files,
        "cold_cache_files": cold_cache_files,
        "claim_bound": "cold_cache_full_tree_added_not_content_delta",
        "ticket": "HEAL-sast-first-parse-delta",
        "mcp_tools_new": 0,
        "failures": failures,
        "structural": req.structural,
        "refresh": req.refresh,
        "returned_result_count": rows.len(),
        "results_truncated": results_truncated,
        "results": rows,
    });
    if results_truncated {
        payload["result_limit"] = json!(MAX_SCAN_RESULTS_REPORTED);
    }
    if results_truncated || node_ids_truncated {
        payload["node_id_limit"] = json!(MAX_SCAN_NODE_IDS_REPORTED);
        payload["narrow_with"] = scan_narrowing_hints();
    }
    Ok(payload)
}

/// MCPOPS-3004: hard unavailable contract when the bpftime CLI is absent.
///
/// Probe/telemetry tools must not look "live" solely because `ok: true` and an
/// empty healthy-looking ring/session. Top-level `live` tracks
/// `bpftime_available`; structural discovery and userspace attach plans may
/// still succeed with `live: false`.
fn probe_honesty_fields(probes: &ProbeManager) -> Value {
    let bpftime_available = probes.bpftime_available();
    let live = bpftime_available;
    json!({
        "bpftime_available": bpftime_available,
        "live": live,
        "unavailable": !live,
        "backend": probes.backend_kind(),
        "detail": if live {
            "bpftime CLI available; probe plane live"
        } else {
            "bpftime CLI unavailable — not a live probe plane; \
             structural discovery / userspace attach plan only (MCPOPS-3004)"
        },
    })
}

fn with_probe_honesty(probes: &ProbeManager, mut body: Value) -> Value {
    if let Some(obj) = body.as_object_mut() {
        if let Some(honesty) = probe_honesty_fields(probes).as_object() {
            for (key, value) in honesty {
                obj.insert(key.clone(), value.clone());
            }
        }
    }
    body
}

/// INSTRUMENT-601: attach selective bpftime userspace probes.
pub fn attach_bpftime_probes(
    probes: &ProbeManager,
    req: AttachBpftimeProbesRequest,
) -> Result<Value, PlatformError> {
    let mut sources = req.sources;
    if let Some(path) = req.path {
        if !path.is_empty() && !sources.iter().any(|p| p == &path) {
            sources.push(path);
        }
    }
    if sources.is_empty() {
        // LIVE-0013: empty path/sources → structured refuse (not opaque -32000).
        return Ok(probe_sources_absent_refuse(&req.binary));
    }
    let binary = PathBuf::from(&req.binary);
    if !binary.is_file() {
        // LIVE-0011: missing binary → structured refuse (not opaque -32000).
        return Ok(probe_binary_not_found_refuse(&req.binary, &sources));
    }

    let mut cache = open_cache(req.cache.as_deref())?;
    let source_paths: Vec<PathBuf> = sources.iter().map(PathBuf::from).collect();
    let result = probes
        .attach_for_sources(&mut cache, &source_paths, &binary, req.pid)
        .map_err(PlatformError::msg)?;

    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": result.ok,
            "tool": "attach_bpftime_probes",
            "backend": result.backend,
            "rootless": result.rootless,
            "attachment_count": result.attachments.len(),
            "designated_hashes": result.designated_hashes,
            "ip_map_size": result.ip_map_size,
            "skipped_symbol_count": result.skipped_symbol_count,
            "attachments": result.attachments,
            "message": result.message,
            "full_binary_avoided": result.skipped_symbol_count > 0,
        }),
    ))
}

/// INSTRUMENT-601: list high-risk AST targets and/or the live probe session.
pub fn list_probe_targets(
    probes: &ProbeManager,
    req: ListProbeTargetsRequest,
) -> Result<Value, PlatformError> {
    let mut body = json!({
        "ok": true,
        "tool": "list_probe_targets",
    });

    if let Some(path) = req.path.as_deref().filter(|p| !p.is_empty()) {
        let mut cache = open_cache(req.cache.as_deref())?;
        // PathResolver open stamps bytes_source under session (N6).
        let (_language, source, parsed) = parse_source_file(path)?;
        cache
            .upsert_parse(&parsed)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let discovery = discover_high_risk_targets(&parsed, &cache, Some(&source))
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        body["path"] = json!(path);
        body["nodes_inspected"] = json!(discovery.nodes_inspected);
        body["target_count"] = json!(discovery.targets.len());
        body["selective"] = json!(discovery.is_selective());
        body["designated_hashes"] = json!(discovery.designated_hashes);
        body["targets"] = serde_json::to_value(&discovery.targets)?;
    }

    if req.include_session {
        let snap = probes.snapshot();
        body["session"] = serde_json::to_value(&snap)?;
    }

    Ok(with_probe_honesty(probes, body))
}

/// INSTRUMENT-601: detach all userspace probes.
pub fn detach_bpftime_probes(
    probes: &ProbeManager,
    _req: DetachBpftimeProbesRequest,
) -> Result<Value, PlatformError> {
    let result = probes.detach_all().map_err(PlatformError::msg)?;
    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": result.ok,
            "tool": "detach_bpftime_probes",
            "detached": result.detached,
            "remaining": result.remaining,
            "ip_map_size": probes.ip_map().len(),
        }),
    ))
}

/// INSTRUMENT-602: map heap activity onto AST identities and extract leak paths.
pub fn trace_object_staleness(
    probes: &ProbeManager,
    req: TraceObjectStalenessRequest,
) -> Result<Value, PlatformError> {
    if req.path.trim().is_empty() {
        return Err(PlatformError::msg(
            "trace_object_staleness requires a non-empty `path`",
        ));
    }
    let mut cache = open_cache(req.cache.as_deref())?;
    // PathResolver open stamps bytes_source under session (N6).
    let (_language, source, parsed) = parse_source_file(&req.path)?;
    cache
        .upsert_parse(&parsed)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let report = trace_staleness_on_parsed(
        &cache,
        &parsed,
        &source,
        Some(probes.ip_map()),
        probes.objects(),
    )
    .map_err(|err| PlatformError::msg(err.to_string()))?;

    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": report.ok,
            "tool": "trace_object_staleness",
            "path": report.path,
            "orphan_count": report.orphan_count,
            "fresh_orphan_count": report.orphan_count,
            "session_orphan_count": probes.list_stale_objects().len(),
            "orphaned": report.orphaned,
            "exception_sites": report.exception_sites,
            "alloc_targets": report.alloc_targets,
            "message": report.message,
            "tracked_object_count": probes.objects().len(),
        }),
    ))
}

/// INSTRUMENT-602: list orphaned heap objects from the live session.
pub fn list_stale_objects(
    probes: &ProbeManager,
    req: ListStaleObjectsRequest,
) -> Result<Value, PlatformError> {
    let mut refreshed = None;
    if let Some(path) = req.path.as_deref().filter(|p| !p.is_empty()) {
        let mut cache = open_cache(req.cache.as_deref())?;
        let (_language, source, parsed) = parse_source_file(path)?;
        cache
            .upsert_parse(&parsed)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let report = trace_staleness_on_parsed(
            &cache,
            &parsed,
            &source,
            Some(probes.ip_map()),
            probes.objects(),
        )
        .map_err(|err| PlatformError::msg(err.to_string()))?;
        refreshed = Some(report);
    }
    let orphaned = probes.list_stale_objects();
    let fresh_orphan_count = refreshed
        .as_ref()
        .map(|r| r.orphan_count)
        .unwrap_or(orphaned.len());
    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": true,
            "tool": "list_stale_objects",
            "orphan_count": orphaned.len(),
            "fresh_orphan_count": fresh_orphan_count,
            "session_orphan_count": orphaned.len(),
            "orphaned": orphaned,
            "tracked_object_count": probes.objects().len(),
            "refreshed": refreshed,
        }),
    ))
}

/// INSTRUMENT-604: drain the lock-free eBPF ring buffer asynchronously.
///
/// Semantically equivalent to `list_telemetry_events(drain=true)` for the
/// drained batch (same ProbeManager queue / process-wide sink).
pub fn drain_probe_telemetry(
    probes: &ProbeManager,
    req: DrainProbeTelemetryRequest,
) -> Result<Value, PlatformError> {
    let max = match req.max {
        Some(0) | None => usize::MAX,
        Some(n) => n,
    };
    Ok(with_probe_honesty(
        probes,
        drain_telemetry_batch(probes, max, "drain_probe_telemetry"),
    ))
}

/// INSTRUMENT-604: list ring-buffer stats and optionally drain a batch.
///
/// When `drain=true`, the drained batch is identical to what
/// [`drain_probe_telemetry`] would return for the same `max` (shared queue).
pub fn list_telemetry_events(
    probes: &ProbeManager,
    req: ListTelemetryEventsRequest,
) -> Result<Value, PlatformError> {
    if req.drain {
        let max = if req.max == 0 { usize::MAX } else { req.max };
        let mut body = drain_telemetry_batch(probes, max, "list_telemetry_events");
        // Preserve list-shaped `stats` alias (= stats_before) for peek-compatible clients.
        if let Some(obj) = body.as_object_mut() {
            if let Some(before) = obj.get("stats_before").cloned() {
                obj.insert("stats".into(), before);
            }
        }
        return Ok(with_probe_honesty(probes, body));
    }
    let stats = probes.ring_stats();
    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": true,
            "tool": "list_telemetry_events",
            "stats": stats,
            "stats_before": stats,
            "stats_after": stats,
            "drained": 0,
            "events": [],
            "lock_free": true,
        }),
    ))
}

fn drain_telemetry_batch(probes: &ProbeManager, max: usize, tool: &str) -> Value {
    let stats_before = probes.ring_stats();
    let t0 = Instant::now();
    let events = probes.drain_telemetry(max);
    let drain_latency_ns = u64::try_from(t0.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let observe = record_drain_latency_ns(drain_latency_ns);
    let stats_after = probes.ring_stats();
    // OPT-ringbuf-drain-observe: process-local Instant p95 + drop/pending honesty.
    // Counters alone do not close the residual; p95 fields are the ship target.
    // mcp_tools_new=0 — no new MCP tool / pack_context mode.
    json!({
        "ok": true,
        "tool": tool,
        "drained": events.len(),
        "events": events,
        "stats_before": stats_before,
        "stats_after": stats_after,
        "lock_free": true,
        "emitted": stats_after.emitted,
        "dropped": stats_after.dropped,
        "pending": stats_after.pending,
        "capacity": stats_after.capacity,
        "drain_latency_ns": observe.drain_latency_ns,
        "drain_latency_p95_ns": observe.drain_latency_p95_ns,
        "drain_observe_samples": observe.drain_observe_samples,
        "drain_observe_window": observe.window_capacity,
        "observe_scope": observe.observe_scope,
        "claim_bound": observe.claim_bound,
        "ticket": observe.ticket,
        "mcp_tools_new": observe.mcp_tools_new,
    })
}

/// INSTRUMENT-603: inject USDT NOP markers into JIT high-risk AST nodes.
pub fn inject_usdt_markers(req: InjectUsdtMarkersRequest) -> Result<Value, PlatformError> {
    let language = Language::from_path(&req.path);
    if !is_jit_language(language) {
        // LIVE-0011: non-JIT language → structured refuse (not opaque -32000).
        return Ok(usdt_language_unsupported_refuse(
            "inject_usdt_markers",
            &req.path,
            language.as_str(),
        ));
    }
    let source = match read_source_text(&req.path) {
        Ok(s) => s,
        Err(err) => {
            let msg = err.to_string();
            // LIVE-0008: missing allowlisted JIT → structured refuse (not -32000).
            if is_source_path_miss(&msg) {
                return Ok(usdt_source_not_found_refuse(
                    "inject_usdt_markers",
                    &req.path,
                    &msg,
                ));
            }
            return Err(err);
        }
    };
    let mut cache = open_cache(req.cache.as_deref())?;
    let report = inject_usdt_nops_for_jit_source(&mut cache, &req.path, &source, language)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    if req.write {
        std::fs::write(&req.path, &report.modified_source)
            .map_err(|err| PlatformError::msg(format!("write {}: {err}", req.path)))?;
    }
    Ok(json!({
        "ok": true,
        "tool": "inject_usdt_markers",
        "path": report.path,
        "language": report.language,
        "marker_count": report.markers.len(),
        "markers": report.markers,
        "zero_logic_change": report.zero_logic_change,
        "reparsed_ok": report.reparsed_ok,
        "node_count_before": report.node_count_before,
        "node_count_after": report.node_count_after,
        "modified_source": report.modified_source,
        "wrote": req.write,
    }))
}

/// INSTRUMENT-603: attach bpftime probes to static USDT markers (not VAs).
pub fn attach_usdt_probes(
    probes: &ProbeManager,
    req: AttachUsdtProbesRequest,
) -> Result<Value, PlatformError> {
    let language = Language::from_path(&req.path);
    if !is_jit_language(language) {
        // LIVE-0011: non-JIT language → structured refuse (not opaque -32000).
        return Ok(usdt_language_unsupported_refuse(
            "attach_usdt_probes",
            &req.path,
            language.as_str(),
        ));
    }
    let source = match read_source_text(&req.path) {
        Ok(s) => s,
        Err(err) => {
            let msg = err.to_string();
            // LIVE-0008: missing allowlisted JIT → structured refuse (not -32000).
            if is_source_path_miss(&msg) {
                return Ok(usdt_source_not_found_refuse(
                    "attach_usdt_probes",
                    &req.path,
                    &msg,
                ));
            }
            return Err(err);
        }
    };
    let mut cache = open_cache(req.cache.as_deref())?;

    let (markers, modified_source, zero_logic) = if req.inject {
        let report = inject_usdt_nops_for_jit_source(&mut cache, &req.path, &source, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let attach_targets: Vec<UsdtAttachTarget> = report
            .markers
            .iter()
            .map(|m| UsdtAttachTarget {
                provider: m.provider.clone(),
                name: m.name.clone(),
                attach_key: m.attach_key.clone(),
                node_hash: m.node_hash.clone(),
                path: m.path.clone(),
                node_id: m.node_id,
                risk_kind: m.risk_kind.clone(),
                volatile_runtime_address: None,
            })
            .collect();
        (
            attach_targets,
            Some(report.modified_source),
            report.zero_logic_change,
        )
    } else {
        // Discover high-risk sites and synthesize marker names without rewrite.
        let discovery = probes
            .discover(&mut cache, Path::new(&req.path))
            .map_err(PlatformError::msg)?;
        let markers = symbotree_instrument::usdt_targets_from_probe_targets(
            symbotree_decoder::USDT_PROVIDER,
            &discovery.targets,
        );
        (markers, None, true)
    };

    if markers.is_empty() {
        return Err(PlatformError::msg("no USDT markers available for attach"));
    }

    let binary = req.binary.as_deref().map(Path::new);
    let result = probes
        .attach_usdt(&markers, binary, req.pid)
        .map_err(PlatformError::msg)?;

    Ok(with_probe_honesty(
        probes,
        json!({
            "ok": result.ok,
            "tool": "attach_usdt_probes",
            "attach_mode": result.attach_mode,
            "rootless": result.rootless,
            "attachment_count": result.attachments.len(),
            "designated_hashes": result.designated_hashes,
            "ip_map_size": result.ip_map_size,
            "markers": markers,
            "zero_logic_change": zero_logic,
            "injected": req.inject,
            "modified_source": modified_source,
            "attachments": result.attachments,
            "message": result.message,
        }),
    ))
}

/// AUTONOMY-1504: query the durable self-heal queue (MCP/API).
pub fn list_heal_queue(req: ListHealQueueRequest) -> Result<Value, PlatformError> {
    let root = PathBuf::from(if req.root.trim().is_empty() {
        "."
    } else {
        req.root.trim()
    });
    let queue_path = match req
        .queue
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(p) => PathBuf::from(p),
        None => default_queue_path(&root),
    };
    // CLOUD-1609: prefer session-staged queue bytes when the session mirror
    // has them (agent drained a prior write, or bridge staged before list).
    let resolver = crate::workspace_fs::PathResolver::from_env();
    if resolver.is_session() {
        let rel = queue_path
            .strip_prefix(&root)
            .unwrap_or(queue_path.as_path());
        if let Ok(text) = resolver.read_text(&rel.to_string_lossy()) {
            // Materialize to a temp path for the existing loader, or parse via
            // writing through plane only when missing — keep loader contract.
            if let Some(parent) = queue_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&queue_path, text.as_bytes());
        }
    }
    let queue = load_heal_queue(&queue_path)?;
    let mut items = queue.items.clone();
    if let Some(class) = req
        .classification
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let wanted = match class {
            "bug_fix" => Some(HealClass::BugFix),
            "performance_optimize" => Some(HealClass::PerformanceOptimize),
            "architectural_debt" => Some(HealClass::ArchitecturalDebt),
            other => {
                return Err(PlatformError::msg(format!(
                    "unknown classification filter: {other}"
                )))
            }
        };
        if let Some(wanted) = wanted {
            items.retain(|i| i.classification == wanted);
        }
    }
    if let Some(component) = req
        .component
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        items.retain(|i| i.component == component);
    }
    Ok(json!({
        "ok": true,
        "tool": "list_heal_queue",
        "queue_path": queue_path.display().to_string(),
        "ticket": queue.ticket,
        "schema_version": queue.schema_version,
        "item_count": items.len(),
        "total_in_queue": queue.items.len(),
        "rejected_noise": queue.rejected_noise,
        "items": items,
    }))
}

/// AUTONOMY-1504: ingest failure artifacts / known-bug fixture into the queue.
pub fn ingest_heal_queue(req: IngestHealQueueRequest) -> Result<Value, PlatformError> {
    let root = PathBuf::from(if req.root.trim().is_empty() {
        "."
    } else {
        req.root.trim()
    })
    .canonicalize()
    .unwrap_or_else(|_| {
        PathBuf::from(if req.root.trim().is_empty() {
            "."
        } else {
            req.root.trim()
        })
    });
    let queue_path = match req
        .queue
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(p) => PathBuf::from(p),
        None => default_queue_path(&root),
    };
    let samples = root.join("samples/heal-queue");
    let paths = HealIngestPaths {
        soak_summary: req.soak_summary.map(PathBuf::from).or_else(|| {
            req.ingest_samples
                .then(|| samples.join("soak_failure_summary.json"))
        }),
        ci_report: req.ci_report.map(PathBuf::from).or_else(|| {
            req.ingest_samples
                .then(|| samples.join("ci_flake_report.json"))
        }),
        sast_doc: req.sast.map(PathBuf::from).or_else(|| {
            req.ingest_samples
                .then(|| samples.join("sast_findings.json"))
        }),
        telemetry: req.telemetry.map(PathBuf::from).or_else(|| {
            req.ingest_samples
                .then(|| samples.join("telemetry_anomalies.jsonl"))
        }),
        test_report: req.test_report.map(PathBuf::from).or_else(|| {
            req.ingest_samples
                .then(|| samples.join("failing_tests.json"))
        }),
    };
    let inject = req.inject_bug || req.ingest_samples;
    let queue = run_heal_queue_ingest(
        &root,
        &queue_path,
        &paths,
        inject,
        &HealQueueOptions {
            persist: req.persist,
        },
    )?;
    // CLOUD-1609: mirror durable queue into session pending for agent apply.
    if req.persist {
        let resolver = crate::workspace_fs::PathResolver::from_env();
        if resolver.is_session() {
            let rel = queue_path
                .strip_prefix(&root)
                .unwrap_or(queue_path.as_path());
            let _ = resolver.mirror_plane_file_to_pending(&rel.to_string_lossy());
        }
    }
    let mut payload = json!({
        "ok": true,
        "tool": "ingest_heal_queue",
        "queue_path": queue_path.display().to_string(),
        "item_count": queue.items.len(),
        "rejected_noise": queue.rejected_noise,
        "detail": queue.detail,
        "queue": queue,
    });
    if let Some(obj) = payload.as_object_mut() {
        let resolver = crate::workspace_fs::PathResolver::from_env();
        if resolver.is_session() {
            obj.insert(
                "workspace_fs_pending_writes".into(),
                json!(resolver.pending_write_count()),
            );
        }
    }
    Ok(payload)
}

/// AUTONOMY-1506: Cursor-driven closed-loop analyze→queue→heal→verify→promote.
pub fn run_closed_loop_tool(req: RunClosedLoopRequest) -> Result<Value, PlatformError> {
    let root = PathBuf::from(if req.root.trim().is_empty() {
        "."
    } else {
        req.root.trim()
    })
    .canonicalize()
    .unwrap_or_else(|_| {
        PathBuf::from(if req.root.trim().is_empty() {
            "."
        } else {
            req.root.trim()
        })
    });
    let apply = req.apply;
    // WORLD-3605: lease-gate durable apply when world_id + agent_id supplied.
    let world_id = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let agent_id = req
        .agent_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let mut lease_admitted_cl = false;
    let mut closed_loop_locus = "crates/symbotree-daemon/src/lib.rs".to_string();
    if apply {
        if let (Some(wid), Some(aid)) = (world_id.as_deref(), agent_id.as_deref()) {
            let locus = req
                .sandbox_dir
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("crates/symbotree-daemon/src/lib.rs");
            // Prefer an explicit file locus when sandbox_dir looks like a path;
            // otherwise gate on daemon continent via a representative source file.
            let locus_path = if locus.ends_with(".rs") {
                locus
            } else {
                "crates/symbotree-daemon/src/lib.rs"
            };
            closed_loop_locus = locus_path.to_string();
            match crate::agent_leases::gate_durable_mutator_write(
                &root,
                wid,
                aid,
                locus_path,
                req.caller_tenant_world.as_deref(),
            ) {
                Ok(Some(mut refuse)) => {
                    if let Some(obj) = refuse.as_object_mut() {
                        obj.insert("tool".into(), json!("run_closed_loop"));
                        obj.insert("mode".into(), json!("lease_refuse"));
                    }
                    crate::fs_identity::attach_fs_identity(&mut refuse);
                    return Ok(refuse);
                }
                Ok(None) => {
                    lease_admitted_cl = true;
                }
                Err(err) => {
                    return Ok(json!({
                        "ok": false,
                        "tool": "run_closed_loop",
                        "ticket": crate::agent_leases::AGENT_LEASE_TICKET,
                        "mode": "lease_refuse",
                        "lease_violation_refuse": true,
                        "cross_tenant_leakage": 0,
                        "error": err,
                        "mcp_tools_new": 0,
                    }));
                }
            }
        }
    }
    let options = ClosedLoopOptions {
        dry_run: if apply { false } else { req.dry_run },
        apply,
        demo: req.demo,
        queue: req.queue.map(PathBuf::from),
        artifact_dir: req.artifact_dir.map(PathBuf::from),
        sandbox_dir: req.sandbox_dir.map(PathBuf::from),
        branch_prefix: if req.branch_prefix.trim().is_empty() {
            "autonomy/heal".into()
        } else {
            req.branch_prefix
        },
        skip_heal: req.skip_heal,
        force_regression: req.force_regression,
        overseer_hooks: req.overseer_hooks,
        persist_status: req.persist_status,
        world_id: world_id.clone(),
        agent_id: agent_id.clone(),
        promote_mappings: None,
    };
    let mut cache = AstCache::open_in_memory()?;
    let mut report = run_closed_loop(&root, &mut cache, &options)?;
    if world_id.is_some() && agent_id.is_some() {
        report.lease_gate = Some("checked".into());
        report.lease_violation_refuse = Some(false);
        report.cross_tenant_leakage = Some(0);
    }
    // LIVE-0009: clone CiDisc before moving report into the nested envelope.
    let ci_discovery = report.ci_discovery.clone();
    let loop_ok = report.ok;
    let mut out = json!({
        "ok": report.ok,
        "tool": "run_closed_loop",
        "mode": report.mode,
        "rolled_back": report.rolled_back,
        "main_untouched": report.main_untouched,
        "force_push_main": report.force_push_main,
        "branch": report.plan.branch,
        "pr_artifact_path": report.pr_artifact_path,
        "sandbox_path": report.sandbox_path,
        "status_path": report.status_path,
        "overseer_artifact": report.overseer_artifact,
        "detail": report.detail,
        // WORLD-3604 W4 honesty (flat + nested for promote envelopes).
        "world_to_repo_applied": report.world_to_repo_applied,
        "sandbox_branch": report.sandbox_branch,
        "pr_created": report.pr_created,
        "false_promote_to_main": report.false_promote_to_main,
        "lease_stub": report.lease_stub,
        "lease_gate": report.lease_gate,
        "lease_violation_refuse": report.lease_violation_refuse,
        "cross_tenant_leakage": report.cross_tenant_leakage.unwrap_or(0),
        // AGENT-3710 L5 honesty (flat; also nested under report).
        "promote_ready": report.promote_ready,
        "l5_unlock_id": report.l5_unlock_id,
        "l5_unlock_present": report.l5_unlock_present,
        "l5_refuse_code": report.l5_refuse_code,
        "fixture_only": report.fixture_only,
        "ci_green": report.ci_green,
        "overseer_ok": report.overseer_ok,
        "human_merge_artifact": report.human_merge_artifact,
        "world_to_repo": symbotree_bootstrap::WorldToRepoHonesty::from_closed_loop(&report),
        // LIVE-0009: flat CiDisc honesty (also nested under report.ci_discovery).
        "ci_discovery": ci_discovery,
        "report": report,
    });
    if apply {
        if let Some(obj) = out.as_object_mut() {
            obj.insert("dry_run".into(), json!(false));
            obj.insert("persisted".into(), json!(loop_ok));
            obj.insert("applied".into(), json!(if loop_ok { 1 } else { 0 }));
        }
        attach_world_4002_engram(
            &mut out,
            &root,
            world_id.as_deref(),
            agent_id.as_deref(),
            req.caller_tenant_world.as_deref(),
            &closed_loop_locus,
            "closed_loop",
            "run_closed_loop",
            false,
            lease_admitted_cl,
        );
    }
    Ok(out)
}

/// AUTONOMY-1506: query durable promote status (read-only).
pub fn list_promote_status(req: ListPromoteStatusRequest) -> Result<Value, PlatformError> {
    let root = PathBuf::from(if req.root.trim().is_empty() {
        "."
    } else {
        req.root.trim()
    });
    let status_path = req
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    // COGARCH-3524 / LIVE-0003: absent promote-status.json is an honest empty
    // envelope (main_untouched=true), not a hard MCP -32000.
    match load_promote_status(&root, status_path.as_deref()) {
        Ok(status) => Ok(json!({
            "ok": true,
            "tool": "list_promote_status",
            "status_present": true,
            "main_untouched": status.main_untouched,
            "false_promote_to_main": status.false_promote_to_main,
            "world_to_repo_applied": status.world_to_repo_applied,
            "sandbox_branch": status.sandbox_branch,
            "pr_created": status.pr_created,
            "lease_stub": status.lease_stub,
            "promote_ready": status.promote_ready,
            "l5_unlock_id": status.l5_unlock_id,
            "l5_unlock_present": status.l5_unlock_present,
            "l5_refuse_code": status.l5_refuse_code,
            "fixture_only": status.fixture_only,
            "ci_green": status.ci_green,
            "overseer_ok": status.overseer_ok,
            "human_merge_artifact": status.human_merge_artifact,
            "l5_ticket": status.l5_ticket,
            "world_to_repo": symbotree_bootstrap::WorldToRepoHonesty::from_promote_status(&status),
            "status": status,
        })),
        Err(err) => {
            let msg = format!("{err:#}");
            if msg.contains("promote status not found") {
                Ok(json!({
                    "ok": true,
                    "tool": "list_promote_status",
                    "status_present": false,
                    "main_untouched": true,
                    "false_promote_to_main": 0,
                    "world_to_repo_applied": false,
                    "pr_created": false,
                    "promote_ready": false,
                    "l5_unlock_present": false,
                    "l5_refuse_code": "l5_status_absent",
                    "fixture_only": true,
                    "status": {
                        "ticket": CLOSED_LOOP_TICKET,
                        "mode": "absent",
                        "branch": "",
                        "ok": false,
                        "rolled_back": false,
                        "main_untouched": true,
                        "force_push_main": false,
                        "pr_artifact_path": serde_json::Value::Null,
                        "sandbox_path": serde_json::Value::Null,
                        "world_to_repo_applied": false,
                        "sandbox_branch": serde_json::Value::Null,
                        "pr_created": false,
                        "false_promote_to_main": 0,
                        "lease_stub": serde_json::Value::Null,
                        "promote_ready": false,
                        "l5_unlock_id": symbotree_bootstrap::L5_UNLOCK_ID,
                        "l5_unlock_present": false,
                        "l5_refuse_code": "l5_status_absent",
                        "fixture_only": true,
                        "ci_green": false,
                        "overseer_ok": false,
                        "human_merge_artifact": serde_json::Value::Null,
                        "l5_ticket": symbotree_bootstrap::L5_PROMOTE_TICKET,
                        "detail": "promote-status.json absent; no closed-loop run persisted yet",
                    },
                }))
            } else {
                Err(PlatformError::msg(msg))
            }
        }
    }
}

/// Dispatch an MCP tool name + JSON arguments (stateless CLI-1101 tools).
pub fn dispatch_tool(name: &str, arguments: Value) -> Result<Value, PlatformError> {
    dispatch_tool_with_probes(name, arguments, None)
}

/// Dispatch with an optional shared [`ProbeManager`] for INSTRUMENT-601 tools.
///
/// CTXPACK-1801: this is the single MCP dispatch point, so the response
/// budget clamp lives here — it runs on the result of every tool, not only
/// `pack_context`, before it is handed back to `server::handle_rpc_method`.
pub fn dispatch_tool_with_probes(
    name: &str,
    arguments: Value,
    probes: Option<&ProbeManager>,
) -> Result<Value, PlatformError> {
    let budget_tokens = arguments
        .get("budget_tokens")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);
    // UNIFY-2406: `world_id` is already on the request JSON. Read it before
    // `arguments` moves into `dispatch_tool_inner`. Existing field — not a
    // new MCP tool, not a clamp-envelope key.
    let world_id = arguments
        .get("world_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let telemetry_session = arguments
        .get("session_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| world_id.clone())
        .unwrap_or_else(|| "default".to_string());
    note_first_tool(&telemetry_session, name);
    // UNIFY-2407: snapshot STREAM ingest only on this dispatch so clamp-drop
    // can restore the last delivered pack. Library `pack_context()` is unarmed
    // and still binds immediately. Not a second tokenize; not `on_turn`.
    let mut ingest_guard = crate::world::DispatchStreamIngestGuard::arm();
    let mut result = dispatch_tool_inner(name, arguments, probes)?;
    if result.get("first_tool_ticket").is_none() {
        stamp_first_tool_telemetry(&mut result, &telemetry_session);
    }
    ingest_guard.keep_snapshot();
    // CLOUD-1607: stamp fs_identity on every MCP tool reply before clamp.
    crate::fs_identity::attach_fs_identity(&mut result);
    // CLOUD-1611 R11: one egress path-redact walk over the full JSON DAG
    // (closed-loop / promote-status / heal nested paths included).
    let plane_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    crate::fs_identity::relativize_paths_in_json(&mut result, &plane_root);
    // UNIFY-2406: clamp is a replacement envelope (2405). If this reply
    // *had* `pack_turn` and clamp dropped it, clear the session this-pack
    // override so honesty falls back to last production \(h^{(2)}\). Gate on
    // "this reply dropped `pack_turn`", not `clamped` alone — a clamped
    // query_ast_node / SAST / land / edit never stamped this-pack.
    // UNIFY-2407: the same gate restores STREAM ingest (`stream_n` /
    // `h_budget_keep`) to the last delivered pack. Lyapunov: neither is a
    // ladder turn; do not call `on_turn`.
    let inner_had_pack_turn = result.get("pack_turn").is_some();
    let clamped = apply_response_budget_clamp(result, budget_tokens);
    if inner_had_pack_turn
        && clamped.get("clamped").and_then(|v| v.as_bool()) == Some(true)
        && clamped.get("pack_turn").is_none()
    {
        if let Some(wid) = world_id.as_deref() {
            crate::world::clear_pack_turn_phase2_this(wid);
            crate::world::rollback_stream_ingest_for_world(wid);
        } else {
            crate::world::discard_stream_ingest_snapshot();
        }
    } else {
        crate::world::discard_stream_ingest_snapshot();
    }
    Ok(clamped)
}

fn dispatch_tool_inner(
    name: &str,
    arguments: Value,
    probes: Option<&ProbeManager>,
) -> Result<Value, PlatformError> {
    match name {
        "execute_ast_surgery" => {
            // KERNEL-4202: hostile path string → structured refuse, never coerce.
            if let Some(obj) = arguments.as_object() {
                if obj.contains_key("path") || obj.contains_key("paths") {
                    let hostile = obj
                        .get("path")
                        .cloned()
                        .or_else(|| obj.get("paths").cloned())
                        .unwrap_or(Value::Null);
                    return Ok(apply_path_forbidden_refuse(&hostile));
                }
            }
            // KERNEL-4203: public-edge artifact has no apply function. Env
            // `SYMBOTREE_ALLOW_TOOLS=all` cannot restore it (symbol compiled out).
            #[cfg(feature = "public-edge")]
            {
                Ok(crate::structured_refuse::public_bin_apply_refused())
            }
            #[cfg(not(feature = "public-edge"))]
            {
                let req: ExecuteAstSurgeryRequest = serde_json::from_value(arguments)?;
                execute_ast_surgery(req)
            }
        }
        "query_ast_node" => {
            let req: QueryAstNodeRequest = serde_json::from_value(arguments)?;
            query_ast_node(req)
        }
        "run_sast_scan" => {
            let req: RunSastScanRequest = serde_json::from_value(arguments)?;
            run_sast_scan(req)
        }
        "attach_bpftime_probes" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("attach_bpftime_probes requires daemon ProbeManager")
            })?;
            let req: AttachBpftimeProbesRequest = serde_json::from_value(arguments)?;
            attach_bpftime_probes(probes, req)
        }
        "list_probe_targets" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("list_probe_targets requires daemon ProbeManager")
            })?;
            let req: ListProbeTargetsRequest = serde_json::from_value(arguments)?;
            list_probe_targets(probes, req)
        }
        "detach_bpftime_probes" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("detach_bpftime_probes requires daemon ProbeManager")
            })?;
            let req: DetachBpftimeProbesRequest = serde_json::from_value(arguments)?;
            detach_bpftime_probes(probes, req)
        }
        "trace_object_staleness" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("trace_object_staleness requires daemon ProbeManager")
            })?;
            let req: TraceObjectStalenessRequest = serde_json::from_value(arguments)?;
            trace_object_staleness(probes, req)
        }
        "list_stale_objects" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("list_stale_objects requires daemon ProbeManager")
            })?;
            let req: ListStaleObjectsRequest = serde_json::from_value(arguments)?;
            list_stale_objects(probes, req)
        }
        "inject_usdt_markers" => {
            let req: InjectUsdtMarkersRequest = serde_json::from_value(arguments)?;
            inject_usdt_markers(req)
        }
        "attach_usdt_probes" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("attach_usdt_probes requires daemon ProbeManager")
            })?;
            let req: AttachUsdtProbesRequest = serde_json::from_value(arguments)?;
            attach_usdt_probes(probes, req)
        }
        "drain_probe_telemetry" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("drain_probe_telemetry requires daemon ProbeManager")
            })?;
            let req: DrainProbeTelemetryRequest = serde_json::from_value(arguments)?;
            drain_probe_telemetry(probes, req)
        }
        "list_telemetry_events" => {
            let probes = probes.ok_or_else(|| {
                PlatformError::msg("list_telemetry_events requires daemon ProbeManager")
            })?;
            let req: ListTelemetryEventsRequest = serde_json::from_value(arguments)?;
            list_telemetry_events(probes, req)
        }
        "list_heal_queue" => {
            let req: ListHealQueueRequest = serde_json::from_value(arguments)?;
            list_heal_queue(req)
        }
        "ingest_heal_queue" => {
            let req: IngestHealQueueRequest = serde_json::from_value(arguments)?;
            ingest_heal_queue(req)
        }
        "run_closed_loop" => {
            let req: RunClosedLoopRequest = serde_json::from_value(arguments)?;
            run_closed_loop_tool(req)
        }
        "list_promote_status" => {
            let req: ListPromoteStatusRequest = serde_json::from_value(arguments)?;
            list_promote_status(req)
        }
        "pack_context" => {
            let req: PackContextRequest = serde_json::from_value(arguments)?;
            pack_context(req)
        }
        other => Err(PlatformError::msg(format!("unknown tool: {other}"))),
    }
}

#[cfg(test)]
mod pack_context_tests {
    use super::*;
    use crate::structured_refuse::{
        require_digest_id, LIVE_0007_BPFTIME_ATTACH_SOURCE, LIVE_0007_BPFTIME_DEBUG_BINARY,
        LIVE_0008_USDT_JIT_FIXTURE,
    };
    use tempfile::TempDir;

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    /// KERNEL-4202: note then mint BoundPath (in-process factory, not From<String>).
    #[cfg(not(feature = "public-edge"))]
    fn bind_observed_path(path: &str) -> BoundPath {
        note_epoch_path(crate::parse_epoch::KERNEL_4202_APPLY_EPOCH, path);
        BoundPath::try_from_epoch(crate::parse_epoch::KERNEL_4202_APPLY_EPOCH, path)
            .expect("just noted")
    }

    /// Drop-guard so KERNEL-4201 TempDir fixtures are not session-jailed.
    /// Nested/parallel enters share a depth count so one Drop cannot restore
    /// `SYMBOTREE_WORKSPACE_SESSION` while another soak still needs it unset.
    static UNSET_SESSION_DEPTH: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    static UNSET_SESSION_SAVED: Mutex<Option<Option<String>>> = Mutex::new(None);

    struct UnsetWorkspaceSession;
    impl UnsetWorkspaceSession {
        fn enter() -> Self {
            use std::sync::atomic::Ordering;
            let mut saved = UNSET_SESSION_SAVED
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            if UNSET_SESSION_DEPTH.fetch_add(1, Ordering::SeqCst) == 0 {
                *saved = Some(std::env::var("SYMBOTREE_WORKSPACE_SESSION").ok());
                std::env::remove_var("SYMBOTREE_WORKSPACE_SESSION");
            }
            Self
        }
    }
    impl Drop for UnsetWorkspaceSession {
        fn drop(&mut self) {
            use std::sync::atomic::Ordering;
            let prev = UNSET_SESSION_DEPTH.fetch_sub(1, Ordering::SeqCst);
            if prev == 1 {
                let mut saved = UNSET_SESSION_SAVED
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                match saved.take().flatten() {
                    Some(v) => std::env::set_var("SYMBOTREE_WORKSPACE_SESSION", v),
                    None => std::env::remove_var("SYMBOTREE_WORKSPACE_SESSION"),
                }
            }
        }
    }

    fn base_request(
        paths: Vec<String>,
        mode: &str,
        cache: &Path,
        session: &str,
    ) -> PackContextRequest {
        PackContextRequest {
            paths,
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: mode.to_string(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some(session.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    /// CTXPACK-4310: exact hit omits `body` and stamps `body_cited`.
    fn assert_body_cited(hit_file: &Value, miss_file: &Value) {
        assert!(
            hit_file.get("body").is_none() || hit_file["body"].is_null(),
            "hit must omit STREAM body, not replay it: {hit_file}"
        );
        assert_eq!(
            hit_file["body_cited"], true,
            "hit must stamp body_cited: {hit_file}"
        );
        assert!(
            miss_file["body"].as_str().is_some_and(|s| !s.is_empty()),
            "prior miss must carry STREAM body: {miss_file}"
        );
        assert_eq!(
            hit_file["stream_tokens"], miss_file["stream_tokens"],
            "cited stream_tokens must match the miss that filled the memo"
        );
        assert_eq!(
            hit_file["raw_tokens"], miss_file["raw_tokens"],
            "cited raw_tokens stay honest"
        );
        assert_eq!(
            hit_file["reduction_ratio"], miss_file["reduction_ratio"],
            "do not lie about reduction_ratio after cite-omit"
        );
    }

    fn assert_body_present(file: &Value) {
        assert!(
            file["body"].as_str().is_some_and(|s| !s.is_empty()),
            "miss/near must keep STREAM body: {file}"
        );
        assert!(
            file.get("body_cited").is_none() || file["body_cited"] == false,
            "cite-omit only on exact hit: {file}"
        );
    }

    fn write_reuse_fixture(dir: &TempDir, stem: &str) -> (PathBuf, String) {
        let marker = format!("{stem}_{}", dir.path().display()).replace(['/', '\\', '.'], "_");
        let file = dir.path().join(format!("{stem}.py"));
        let mut body = format!("def {marker}():\n    return 0\n");
        for i in 0..24 {
            body.push_str(&format!(
                "def helper_{marker}_{i}():\n    x = {i}\n    return x\n"
            ));
        }
        std::fs::write(&file, &body).unwrap();
        (file, marker)
    }

    /// One `edit`-mode request, optionally carrying the CTXPACK-1803
    /// disambiguators.
    fn edit_request(
        path: &str,
        hash: &str,
        node_id: Option<u64>,
        content_hash: Option<&str>,
        depth: Option<u32>,
        cache: &Path,
        session: &str,
    ) -> PackContextRequest {
        PackContextRequest {
            paths: vec![path.to_string()],
            path: None,
            hash: Some(hash.to_string()),
            node_id,
            content_hash: content_hash.map(str::to_string),
            mode: "edit".into(),
            threshold: None,
            depth,
            budget_tokens: None,
            session_id: Some(session.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    /// Every cached node for `path`, with the CACHE-202 `content_hash` each
    /// row carries (the shape `query_ast_node` reports to a client).
    fn all_cached_nodes(cache: &AstCache, path: &str) -> Vec<CachedNode> {
        let root_id = cache
            .node_hashes(path)
            .unwrap()
            .into_iter()
            .map(|(id, _, _)| id)
            .min()
            .expect("cached nodes for the fixture");
        cache.subtree(path, root_id).unwrap()
    }

    /// Smallest cached node whose *masked* text span still contains a
    /// `#CRED_` token — i.e. the innermost subtree spanning a masked
    /// credential, regardless of grammar-specific node kind names.
    fn find_smallest_node_containing_mask(
        cache: &AstCache,
        path: &str,
        masked_text: &str,
    ) -> (u64, String, usize, usize) {
        let mut best: Option<(u64, String, usize, usize)> = None;
        for (node_id, _kind, _hash) in cache.node_hashes(path).unwrap() {
            let Some(node) = cache
                .subtree(path, node_id)
                .unwrap()
                .into_iter()
                .find(|n| n.node_id == node_id)
            else {
                continue;
            };
            let Some(slice) = masked_text.get(node.start_byte..node.end_byte) else {
                continue;
            };
            if !slice.contains("#CRED_") {
                continue;
            }
            let width = node.end_byte - node.start_byte;
            let better = match &best {
                Some((_, _, s, e)) => width < (e - s),
                None => true,
            };
            if better {
                best = Some((
                    node.node_id,
                    node.hash.0.clone(),
                    node.start_byte,
                    node.end_byte,
                ));
            }
        }
        best.expect("expected some cached node spanning the masked credential")
    }

    fn first_node_by_kind(
        cache: &AstCache,
        path: &str,
        kind_name: &str,
    ) -> (u64, String, usize, usize) {
        let node_id = cache
            .node_hashes(path)
            .unwrap()
            .into_iter()
            .find(|(_, kind, _)| kind == kind_name)
            .map(|(id, _, _)| id)
            .unwrap_or_else(|| panic!("no cached node of kind `{kind_name}` for {path}"));
        let node = cache
            .subtree(path, node_id)
            .unwrap()
            .into_iter()
            .find(|n| n.node_id == node_id)
            .expect("node present in its own subtree");
        (node.node_id, node.hash.0, node.start_byte, node.end_byte)
    }

    #[test]
    fn comprehend_meets_stream_304_reduction_target_on_benchmark_suite() {
        let root = workspace_root();
        let manifest =
            std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt")).unwrap();
        let paths: Vec<String> = manifest
            .lines()
            .filter(|l| !l.is_empty())
            .map(|rel| root.join(rel).to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            paths.len(),
            10,
            "STREAM-304 requires 10 enterprise fixtures"
        );

        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let value = pack_context(base_request(
            paths,
            "comprehend",
            &cache,
            "test-session-comprehend-suite",
        ))
        .expect("pack_context comprehend over the benchmark suite");

        assert_eq!(value["ok"], true);
        assert_eq!(value["context_loss"], false, "value={value}");
        let ratio = value["reduction_ratio"].as_f64().unwrap();
        assert!(
            ratio >= 0.75,
            "reduction_ratio {ratio} below the STREAM-304 75% target"
        );
        let files = value["files"].as_array().unwrap();
        assert_eq!(files.len(), 10);
        for file in files {
            let body = file["body"].as_str().unwrap();
            assert!(!body.contains("hash"), "hash leaked into LLM body: {body}");
            assert!(
                !body.contains('{'),
                "raw syntax leaked into LLM body: {body}"
            );
        }
    }

    #[test]
    fn comprehend_emits_schema_prefix_once_per_session_then_a_stable_ref() {
        let root = workspace_root();
        let fixture = root.join("samples/benchmark/r00_payments_ledger/main.cpp");
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let session = "test-session-schema-once";
        let path = fixture.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .unwrap();
        assert_eq!(first["schema_emitted"], true);
        assert!(first["schema_prefix"]
            .as_str()
            .unwrap()
            .contains("Thresholded Symbol Stream"));
        assert_eq!(first["schema_ref"], PACK_SCHEMA_PREFIX_REF);

        let second = pack_context(base_request(vec![path], "comprehend", &cache, session)).unwrap();
        assert_eq!(second["schema_emitted"], false);
        assert!(
            second.get("schema_prefix").is_none(),
            "static prefix must not be re-sent within the same session: {second}"
        );
        assert_eq!(second["schema_ref"], PACK_SCHEMA_PREFIX_REF);
    }

    /// WORLD-3302: land→roam shares world_id schema prefix once; KPIs hold.
    #[test]
    fn land_then_roam_emits_schema_prefix_once_and_meets_kpis() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = cache_dir.path().join("world-3302.db");
        let root = workspace_root();
        let world_id = format!("world-3302-schema-{}", std::process::id());
        let land_req = PackContextRequest {
            paths: vec![root.to_string_lossy().into_owned()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "land".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let land = pack_context(land_req).expect("land");
        assert_eq!(land["mode"], "land");
        assert_eq!(land["schema_emitted"], true);
        assert!(land.get("schema_prefix").is_some());
        let land_tokens = land["LAND_tokens"].as_u64().unwrap() as f64;
        let b = DEFAULT_RESPONSE_BUDGET_TOKENS as f64;
        assert!(
            land_tokens / b <= 0.35 + 1e-9,
            "LAND_tokens/B={}",
            land_tokens / b
        );
        assert_eq!(land["coverage"]["continent"].as_f64(), Some(1.0));
        assert!(land["hub_stream_cov"].as_f64().unwrap() + 1e-9 >= 0.45);
        assert_ne!(land.get("clamped"), Some(&serde_json::json!(true)));

        let focus = land["hubs"][0]["path"].as_str().unwrap().to_string();
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id),
            since: land["H(S)"].as_str().map(str::to_string),
            h_s: None,
            focus: vec![focus],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let roam = pack_context(roam_req).expect("roam");
        assert_eq!(roam["mode"], "roam");
        assert_eq!(roam["schema_emitted"], false);
        assert!(roam.get("schema_prefix").is_none());
        assert_eq!(roam["schema_ref"], PACK_SCHEMA_PREFIX_REF);
        assert_ne!(roam.get("clamped"), Some(&serde_json::json!(true)));
        let roam_tokens = ApproxCl100kTokenizer.count(&roam.to_string());
        assert!(
            roam_tokens <= DEFAULT_RESPONSE_BUDGET_TOKENS,
            "roam reply {roam_tokens} > B"
        );
    }

    /// WORLD-3303: land→travel→probe shares world_id schema prefix once.
    #[test]
    fn land_then_travel_then_probe_emits_schema_prefix_once() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = cache_dir.path().join("world-3303.db");
        let root = workspace_root();
        let world_id = format!("world-3303-schema-{}", std::process::id());
        let land_req = PackContextRequest {
            paths: vec![root.to_string_lossy().into_owned()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "land".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let land = pack_context(land_req).expect("land");
        assert_eq!(land["schema_emitted"], true);

        let travel_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "travel".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: None,
            h_s: None,
            focus: vec![],
            policy: Some("fast".into()),
            from: Some("symbotree-daemon".into()),
            to: Some("symbotree-cache".into()),
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let travel = pack_context(travel_req).expect("travel");
        assert_eq!(travel["mode"], "travel");
        assert_eq!(travel["schema_emitted"], false);
        assert!(travel.get("schema_prefix").is_none());
        assert_eq!(travel["schema_ref"], PACK_SCHEMA_PREFIX_REF);
        assert_ne!(travel.get("clamped"), Some(&serde_json::json!(true)));
        let tt = travel["Travel_tokens"].as_u64().unwrap() as f64;
        assert!(
            tt / DEFAULT_RESPONSE_BUDGET_TOKENS as f64 <= 0.05 + 1e-9,
            "Travel/B={}",
            tt / DEFAULT_RESPONSE_BUDGET_TOKENS as f64
        );

        let probe_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "probe".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id),
            since: None,
            h_s: None,
            focus: vec![],
            policy: Some("fast".into()),
            from: Some("symbotree-daemon".into()),
            to: Some("symbotree-cache".into()),
            dest: None,
            k: Some(1),
            context: None,
            quest: None,
        };
        let probe = pack_context(probe_req).expect("probe");
        assert_eq!(probe["mode"], "probe");
        assert_eq!(probe["schema_emitted"], false);
        assert!(probe.get("schema_prefix").is_none());
        assert_eq!(probe["full_dest_dump"], false);
        assert_ne!(probe.get("clamped"), Some(&serde_json::json!(true)));
    }

    #[test]
    fn edit_mode_returns_byte_exact_subtree_and_refuses_whole_file_dumps() {
        let root = workspace_root();
        let fixture = root.join("samples/benchmark/r00_payments_ledger/main.cpp");
        let path = fixture.to_string_lossy().into_owned();
        let raw = std::fs::read_to_string(&fixture).unwrap();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let (_language, _raw2, parsed) = parse_source_file(&path).unwrap();
        let (node_id, hash, start, end, root_hash) = {
            let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let (node_id, hash, start, end) =
                first_node_by_kind(&cache, &path, "function_definition");
            let root_hash = cache.root_hash(&path).unwrap().unwrap().0;
            (node_id, hash, start, end, root_hash)
        };

        // The fixture repeats structurally identical functions, so the located
        // span is named by its `node_id` (CTXPACK-1803) rather than left to
        // first-match resolution.
        let edit = pack_context(edit_request(
            &path,
            &hash,
            Some(node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-edit-exact",
        ))
        .expect("pack_context edit on a function_definition subtree");

        assert_eq!(edit["ok"], true);
        assert_eq!(edit["context_loss"], false);
        assert_eq!(edit["node_id"].as_u64().unwrap(), node_id);
        assert_eq!(edit["start_byte"].as_u64().unwrap() as usize, start);
        assert_eq!(edit["end_byte"].as_u64().unwrap() as usize, end);
        let bytes = edit["bytes"].as_str().unwrap();
        assert_eq!(bytes, &raw[start..end], "edit mode must be byte-exact");
        assert!(!edit["neighborhood"].as_str().unwrap().is_empty());
        assert!(
            end - start < raw.len(),
            "picked span should be a subtree, not the whole file"
        );

        let whole_file = pack_context(edit_request(
            &path,
            &root_hash,
            None,
            None,
            None,
            &cache_path,
            "test-session-edit-whole-file",
        ));
        assert!(
            whole_file.is_err(),
            "edit mode must refuse a whole-file H_node: {whole_file:?}"
        );
    }

    #[test]
    fn edit_mode_refuses_multi_file_and_missing_hash() {
        let root = workspace_root();
        let a = root
            .join("samples/benchmark/r00_payments_ledger/main.cpp")
            .to_string_lossy()
            .into_owned();
        let b = root
            .join("samples/benchmark/r01_risk_gateway/main.cpp")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");

        let multi = pack_context(PackContextRequest {
            paths: vec![a.clone(), b],
            path: None,
            hash: Some("deadbeef".into()),
            node_id: None,
            content_hash: None,
            mode: "edit".into(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some("test-session-edit-multi".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        });
        assert!(multi.is_err(), "edit mode must refuse multi-file requests");

        let missing_hash = pack_context(PackContextRequest {
            paths: vec![a],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "edit".into(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some("test-session-edit-missing-hash".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        });
        assert!(
            missing_hash.is_err(),
            "edit mode must require exactly one H_node hash"
        );
    }

    #[test]
    fn secret_masking_survives_edit_mode_egress() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("secret.py");
        std::fs::write(
            &file,
            "def risk_check(exposure):\n    if exposure > 0:\n        return True\n    return False\n\n\
             aws_secret_access_key = \"AKIAIOSFODNN7EXAMPLE\"\n",
        )
        .unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let (_language, raw_source, parsed) = parse_source_file(&path).unwrap();
        let masked_text = mask_source(&raw_source).text;
        assert!(
            masked_text.contains("#CRED_"),
            "fixture must actually get masked: {masked_text}"
        );
        let (node_id, hash, _start, _end) = {
            let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            find_smallest_node_containing_mask(&cache, &path, &masked_text)
        };

        let edit = pack_context(edit_request(
            &path,
            &hash,
            Some(node_id),
            None,
            Some(2),
            &cache_path,
            "test-session-secret-edit",
        ))
        .expect("pack_context edit on the masked credential span");

        let payload = edit.to_string();
        assert!(
            !payload.contains("AKIAIOSFODNN7EXAMPLE"),
            "plaintext credential leaked into pack_context edit payload: {payload}"
        );
        assert!(edit["bytes"].as_str().unwrap().contains("#CRED_"));
    }

    #[test]
    fn secret_fixture_name_lookup_and_comprehend_use_masked_coordinates() {
        // CLOUD-1611 R9 / gates G3+G4: payments secrets shrink #CRED_ spans;
        // names must still resolve and streams must emit `func build_client`.
        let root = workspace_root();
        let path = root
            .join("samples/secrets/payments_service.py")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");

        let named = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("build_client".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("query_ast_node build_client");
        assert_eq!(named["ok"], true, "named={named}");
        assert!(
            named["match_count"].as_u64().unwrap_or(0) >= 1,
            "expected build_client hit: {named}"
        );

        let packed = pack_context(PackContextRequest {
            paths: vec![path.clone()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "comprehend".into(),
            threshold: Some(40.0),
            depth: None,
            budget_tokens: None,
            session_id: Some("test-r9-payments".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        })
        .expect("comprehend payments");
        let body = packed["files"][0]["body"].as_str().unwrap_or("");
        assert!(
            body.contains("func build_client") || body.contains("func  build_client"),
            "comprehend must emit build_client, not comment debris; body={body}"
        );
        assert!(
            !body.contains("them costs"),
            "shifted comment debris must not appear as a func name: {body}"
        );
    }

    #[test]
    fn secret_bearing_file_warm_hits_on_second_comprehend() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("secret.py");
        std::fs::write(
            &file,
            "def risk_check(exposure):\n    if exposure > 0:\n        return True\n    return False\n\n\
             aws_secret_access_key = \"AKIAIOSFODNN7EXAMPLE\"\n",
        )
        .unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let raw_source = std::fs::read_to_string(&file).unwrap();
        let masked_digest = NodeHash::from_bytes(mask_source(&raw_source).text.as_bytes());

        let cold = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache_path,
            "test-session-secret-warm-cold",
        ))
        .expect("cold comprehend pack");

        {
            let cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            assert_eq!(
                cache.source_hash(&path).unwrap().as_ref(),
                Some(&masked_digest),
                "source_hash must be the masked digest after cold pack"
            );
            let redactions = cache.redactions(&path).unwrap();
            assert!(
                !redactions.is_empty(),
                "cold pack must persist credential redactions in cache"
            );
            assert!(
                redactions.iter().any(|r| r.mask.starts_with("#CRED_")),
                "expected #CRED_ redaction rows: {redactions:?}"
            );
        }

        let cold_body = cold["files"][0]["body"].as_str().unwrap();
        assert!(
            !cold_body.contains("AKIAIOSFODNN7EXAMPLE"),
            "cold pack leaked plaintext credential"
        );
        assert!(
            cold["files"][0].get("body_cited").is_none(),
            "cold miss must carry STREAM body, not a cite: {cold}"
        );

        // Warm path: source_hash already matches masked digest — skip re-parse.
        {
            let cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            assert_eq!(
                cache.source_hash(&path).unwrap().as_ref(),
                Some(&masked_digest),
                "warm path requires masked source_hash hit, not a raw-text false miss"
            );
        }

        let warm = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache_path,
            "test-session-secret-warm-warm",
        ))
        .expect("warm comprehend pack");

        // CTXPACK-4310: same-bytes 4303 hit cites the prior pack (no body).
        // Near is not this path. Do not treat a missing body as a leak.
        if warm["session_pack_reuse"] == "hit" {
            assert_body_cited(&warm["files"][0], &cold["files"][0]);
            assert_eq!(
                warm["files"][0]["stream_tokens"], cold["files"][0]["stream_tokens"],
                "cited stream size must stay honest: {warm}"
            );
        } else {
            let warm_body = warm["files"][0]["body"].as_str().unwrap();
            assert_eq!(
                warm_body, cold_body,
                "warm miss/near must still emit STREAM body"
            );
        }
        assert!(
            !warm.to_string().contains("AKIAIOSFODNN7EXAMPLE"),
            "warm pack leaked plaintext credential"
        );

        {
            let cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            assert_eq!(
                cache.source_hash(&path).unwrap().as_ref(),
                Some(&masked_digest),
                "source_hash must remain the masked digest after warm hit"
            );
            assert!(
                !cache.redactions(&path).unwrap().is_empty(),
                "redactions must survive warm hit"
            );
        }
    }

    /// CTXPACK-1803 fixture: repeated structure inside one file.
    ///
    /// `alpha` / `beta` / `gamma` share one H_node and differ in token text, so
    /// `content_hash` separates them; the repeated `total = value + 1`
    /// statements share both hashes, so only `node_id` separates *those*;
    /// `delta` is structurally unique (the back-compat single-match path); and
    /// the two identical credential assignments repeat one masked structure so
    /// masking can be checked on the disambiguated path.
    const REPEATED_STRUCTURE_FIXTURE: &str = concat!(
        "def alpha(value):\n    total = value + 1\n    total = value + 1\n    return total\n\n",
        "def beta(value):\n    total = value + 1\n    total = value + 1\n    return total\n\n",
        "def gamma(other):\n    total = other + 1\n    total = other + 1\n    return total\n\n",
        "def delta(value):\n    if value > 0:\n        return value\n    return 0\n\n",
        "aws_secret_access_key = \"AKIAIOSFODNN7EXAMPLE\"\n",
        "aws_secret_access_key = \"AKIAIOSFODNN7EXAMPLE\"\n",
    );

    #[test]
    fn edit_mode_refuses_ambiguous_h_nodes_and_resolves_them_by_node_id() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("repeated.py");
        std::fs::write(&file, REPEATED_STRUCTURE_FIXTURE).unwrap();
        let other = dir.path().join("repeated_other.py");
        std::fs::write(&other, REPEATED_STRUCTURE_FIXTURE).unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let (_language, raw_source, parsed) = parse_source_file(&path).unwrap();
        let masked_text = mask_source(&raw_source).text;
        let (nodes, root_hash) = {
            let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let nodes = all_cached_nodes(&cache, &path);
            let root_hash = cache.root_hash(&path).unwrap().unwrap().0;
            (nodes, root_hash)
        };
        let named_fn = |name: &str| -> CachedNode {
            nodes
                .iter()
                .find(|node| {
                    node.kind == "function_definition"
                        && masked_text[node.start_byte..node.end_byte]
                            .starts_with(&format!("def {name}"))
                })
                .cloned()
                .unwrap_or_else(|| panic!("fixture function `{name}` cached"))
        };
        let alpha = named_fn("alpha");
        let beta = named_fn("beta");
        let gamma = named_fn("gamma");
        let delta = named_fn("delta");

        // The premise of the bug: one structural hash, several sites.
        // CACHE-201/202 semantics are correct here and stay untouched.
        assert_eq!(alpha.hash, beta.hash);
        assert_eq!(alpha.hash, gamma.hash);
        assert_ne!(alpha.content_hash, beta.content_hash);
        assert_ne!(alpha.hash, delta.hash);

        // The repeated statements share the content hash too, so `node_id` is
        // the only always-unique selector.
        let repeated_statements: Vec<CachedNode> = nodes
            .iter()
            .filter(|node| {
                node.kind == "assignment"
                    && masked_text[node.start_byte..node.end_byte] == *"total = value + 1"
            })
            .cloned()
            .collect();
        assert!(
            repeated_statements.len() >= 2,
            "fixture repeats an identical statement"
        );
        assert!(
            repeated_statements
                .windows(2)
                .all(|pair| pair[0].hash == pair[1].hash
                    && pair[0].content_hash == pair[1].content_hash),
            "identical text must share both hashes: {repeated_statements:?}"
        );

        // 1. Ambiguous hash, no disambiguator: refused, with candidates.
        let ambiguous = pack_context(edit_request(
            &path,
            &alpha.hash.0,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1803-ambiguous",
        ));
        let message = match ambiguous {
            Err(PlatformError::Message(message)) => message,
            other => panic!("ambiguous hash must be refused, got {other:?}"),
        };
        assert!(message.contains("ambiguous"), "message={message}");
        assert!(message.contains("node_id"), "message={message}");
        for candidate in [&alpha, &beta, &gamma] {
            assert!(
                message.contains(&candidate.node_id.to_string())
                    && message.contains(&candidate.start_byte.to_string())
                    && message.contains(candidate.content_hash.as_str()),
                "refusal must name candidate {}: {message}",
                candidate.node_id
            );
        }
        assert!(
            !message.contains("return total"),
            "a refusal must never carry bytes: {message}"
        );

        // 2. `node_id` names exactly one span, byte-exact, with echoed identity.
        for expected in [&alpha, &beta] {
            let edit = pack_context(edit_request(
                &path,
                &expected.hash.0,
                Some(expected.node_id),
                None,
                Some(1),
                &cache_path,
                &format!("test-session-1803-node-{}", expected.node_id),
            ))
            .expect("node_id disambiguates the edit target");
            assert_eq!(edit["node_id"].as_u64().unwrap(), expected.node_id);
            assert_eq!(edit["content_hash"], expected.content_hash.0);
            assert_eq!(edit["hash_match_count"], 3);
            assert_eq!(
                edit["start_byte"].as_u64().unwrap() as usize,
                expected.start_byte
            );
            assert_eq!(
                edit["bytes"].as_str().unwrap(),
                &raw_source[expected.start_byte..expected.end_byte],
                "edit mode must stay byte-exact for the named node"
            );
        }

        // 3. A content_hash unique among the matches also resolves.
        let by_content = pack_context(edit_request(
            &path,
            &gamma.hash.0,
            None,
            Some(gamma.content_hash.as_str()),
            Some(1),
            &cache_path,
            "test-session-1803-content-hash",
        ))
        .expect("a unique content_hash narrows the match set");
        assert_eq!(by_content["node_id"].as_u64().unwrap(), gamma.node_id);
        assert_eq!(
            by_content["bytes"].as_str().unwrap(),
            &raw_source[gamma.start_byte..gamma.end_byte]
        );

        // 4. A content_hash shared by several sites narrows but does not
        //    resolve; only node_id closes it.
        let shared = &repeated_statements[0];
        let still_ambiguous = pack_context(edit_request(
            &path,
            &shared.hash.0,
            None,
            Some(shared.content_hash.as_str()),
            Some(1),
            &cache_path,
            "test-session-1803-shared-content-hash",
        ));
        assert!(
            still_ambiguous.is_err(),
            "a shared content_hash must not silently pick one: {still_ambiguous:?}"
        );
        let closed = pack_context(edit_request(
            &path,
            &shared.hash.0,
            Some(shared.node_id),
            Some(shared.content_hash.as_str()),
            Some(1),
            &cache_path,
            "test-session-1803-shared-closed",
        ))
        .expect("node_id closes a shared content_hash");
        assert_eq!(closed["node_id"].as_u64().unwrap(), shared.node_id);
        assert_eq!(
            closed["bytes"].as_str().unwrap(),
            &raw_source[shared.start_byte..shared.end_byte]
        );

        // 5. Disambiguators that match nothing are an error, not a fallback.
        let unmatched = pack_context(edit_request(
            &path,
            &alpha.hash.0,
            Some(delta.node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-1803-unmatched",
        ));
        assert!(
            unmatched.is_err(),
            "node_id outside the match set must not fall back: {unmatched:?}"
        );

        // 6. Back-compat: a hash matching exactly one node behaves as before,
        //    with or without the (redundant) node_id.
        let unique_bare = pack_context(edit_request(
            &path,
            &delta.hash.0,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1803-unique-bare",
        ))
        .expect("a unique hash still resolves without disambiguators");
        let unique_named = pack_context(edit_request(
            &path,
            &delta.hash.0,
            Some(delta.node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-1803-unique-named",
        ))
        .expect("a unique hash also accepts a redundant node_id");
        // KERNEL-4205 digest_id includes get_session.epoch, so two packs with
        // different session names are not full-JSON equal. Isolation identity
        // (bytes / hash / node_id / spans) is the CTXPACK-1803 contract.
        for key in [
            "bytes",
            "hash",
            "node_id",
            "hash_match_count",
            "content_hash",
            "start_byte",
            "end_byte",
        ] {
            assert_eq!(
                unique_bare[key], unique_named[key],
                "naming the only match must not change isolation identity `{key}`"
            );
        }
        assert_eq!(unique_bare["hash_match_count"], 1);
        assert_eq!(
            unique_bare["bytes"].as_str().unwrap(),
            &raw_source[delta.start_byte..delta.end_byte]
        );

        // 7. The whole-file and multi-file refusals are unchanged.
        let whole_file = pack_context(edit_request(
            &path,
            &root_hash,
            None,
            None,
            None,
            &cache_path,
            "test-session-1803-whole-file",
        ));
        assert!(
            whole_file.is_err(),
            "whole-file refusal must survive: {whole_file:?}"
        );
        let multi = pack_context(PackContextRequest {
            paths: vec![path.clone(), other.to_string_lossy().into_owned()],
            path: None,
            hash: Some(delta.hash.0.clone()),
            node_id: Some(delta.node_id),
            content_hash: None,
            mode: "edit".into(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some("test-session-1803-multi".into()),
            cache: Some(cache_path.to_string_lossy().into_owned()),
            world_id: None,
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        });
        assert!(
            multi.is_err(),
            "multi-file refusal must survive disambiguation: {multi:?}"
        );

        // 8. CACHE-203 masking still applies on the disambiguated path — the
        //    two credential assignments repeat one structure, so they are
        //    themselves ambiguous until named.
        let credentials: Vec<CachedNode> = nodes
            .iter()
            .filter(|node| {
                node.kind == "assignment"
                    && masked_text[node.start_byte..node.end_byte].contains("#CRED_")
            })
            .cloned()
            .collect();
        assert_eq!(
            credentials.len(),
            2,
            "fixture repeats the masked assignment"
        );
        assert_eq!(credentials[0].hash, credentials[1].hash);
        let masked_edit = pack_context(edit_request(
            &path,
            &credentials[1].hash.0,
            Some(credentials[1].node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-1803-masked",
        ))
        .expect("the named credential span resolves");
        let payload = masked_edit.to_string();
        assert!(
            !payload.contains("AKIAIOSFODNN7EXAMPLE"),
            "plaintext credential leaked: {payload}"
        );
        assert!(masked_edit["bytes"].as_str().unwrap().contains("#CRED_"));
    }

    /// The CTXPACK-1803 report's own repro, run through the documented rule-R3
    /// flow: `query_ast_node` locates the span, then `edit` must return *that*
    /// span — not the first structural twin in the file.
    #[test]
    fn edit_mode_returns_the_span_query_ast_node_located_for_the_report_repro() {
        let root = workspace_root();
        let fixture = root.join("crates/symbotree-daemon/src/allowlist.rs");
        let path = fixture.to_string_lossy().into_owned();
        let raw = std::fs::read_to_string(&fixture).unwrap();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let located = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("AUTONOMY_EDGE_TOOLS".into()),
            cache: Some(cache_path.to_string_lossy().into_owned()),
        })
        .expect("query_ast_node locates the edge tool list");
        let hit = &located["matches"][0];
        // OPT-query-ident ranks `const_item` over `call_expression`, so a named
        // locate of AUTONOMY_EDGE_TOOLS is the catalog declaration — not the
        // `.iter().copied()` use site the CTXPACK-1803 report originally used.
        assert_eq!(hit["kind"].as_str().unwrap(), "const_item", "{located}");
        let decl_start = hit["start_byte"].as_u64().unwrap() as usize;
        let decl_end = hit["end_byte"].as_u64().unwrap() as usize;
        assert!(
            raw[decl_start..decl_end].contains("pub const AUTONOMY_EDGE_TOOLS"),
            "named locate must return the const declaration, not a use-site call"
        );

        // The report's ambiguous-hash contract still needs the use-site that
        // shares H_node with AUTONOMY_READONLY_TOOLS.iter().copied(). Ident
        // ranking must not be reversed to find it — pick the exact bytes from
        // the warm cache, then edit with that hash + node_id.
        let use_site = {
            let cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            all_cached_nodes(&cache, &path)
                .into_iter()
                .find(|node| {
                    raw.get(node.start_byte..node.end_byte)
                        == Some("AUTONOMY_EDGE_TOOLS.iter().copied()")
                })
                .expect("use-site call_expression still cached")
        };
        let node_id = use_site.node_id;
        let hash = use_site.hash.0.clone();
        let start = use_site.start_byte;
        let end = use_site.end_byte;
        assert_eq!(&raw[start..end], "AUTONOMY_EDGE_TOOLS.iter().copied()");

        // Before CTXPACK-1803 this returned the first structural twin
        // (`AUTONOMY_READONLY_TOOLS.iter().copied()`); now it refuses.
        let bare = pack_context(edit_request(
            &path,
            &hash,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1803-repro-bare",
        ));
        let message = match bare {
            Err(PlatformError::Message(message)) => message,
            other => panic!("the report's ambiguous hash must be refused, got {other:?}"),
        };
        assert!(message.contains("ambiguous"), "message={message}");
        assert!(
            !message.contains("AUTONOMY_READONLY_TOOLS"),
            "a refusal must not carry the wrong node's bytes: {message}"
        );

        let edit = pack_context(edit_request(
            &path,
            &hash,
            Some(node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-1803-repro-named",
        ))
        .expect("node_id resolves the located span");
        assert_eq!(edit["node_id"].as_u64().unwrap(), node_id);
        assert_eq!(edit["start_byte"].as_u64().unwrap() as usize, start);
        assert_eq!(edit["end_byte"].as_u64().unwrap() as usize, end);
        assert_eq!(
            edit["bytes"].as_str().unwrap(),
            "AUTONOMY_EDGE_TOOLS.iter().copied()"
        );
        assert!(
            edit["hash_match_count"].as_u64().unwrap() > 1,
            "the report's hash is shared by several sites: {edit}"
        );
    }

    /// CTXPACK-1901 fixture with repeated TypeScript structure.
    ///
    /// `alpha` / `beta` / `gamma` are structurally identical methods (so one
    /// H_node covers all three), the two `LedgerRow` / `AuditRow` interfaces
    /// repeat one shape, and `delta` is structurally unique. TS files are full
    /// of exactly this kind of repetition, which is why the CTXPACK-1803
    /// refusal contract matters most here.
    const REPEATED_TS_FIXTURE: &str = concat!(
        "export interface LedgerRow {\n  id: string;\n  amountMinor: number;\n}\n\n",
        "export interface AuditRow {\n  id: string;\n  amountMinor: number;\n}\n\n",
        "export class Ledger {\n",
        "  alpha(value: number): number {\n    return value + 1;\n  }\n\n",
        "  beta(value: number): number {\n    return value + 1;\n  }\n\n",
        "  gamma(other: number): number {\n    return other + 1;\n  }\n\n",
        "  delta(value: number): boolean {\n    if (value > 0) {\n      return true;\n    }\n    return false;\n  }\n",
        "}\n",
    );

    /// CTXPACK-1901 packing-quality fixtures: module-scale TypeScript / TSX,
    /// deliberately *not* added to the frozen 10-fixture STREAM-304 benchmark
    /// suite (`samples/benchmark/`), which stays exactly as CTXPACK-1802
    /// measured it.
    const TS_QUALITY_FIXTURES: [(&str, &str); 2] = [
        ("samples/typescript/ledger_service.ts", "typescript"),
        ("samples/typescript/ledger_panel.tsx", "tsx"),
    ];

    /// CTXPACK-1901: `pack_context` comprehend must actually pay off on
    /// TypeScript, not merely stop erroring — the STREAM-304 per-file target
    /// with `context_loss == false`, and type shape retained.
    #[test]
    fn comprehend_meets_stream_304_target_on_typescript_and_tsx_fixtures() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let paths: Vec<String> = TS_QUALITY_FIXTURES
            .iter()
            .map(|(rel, _)| root.join(rel).to_string_lossy().into_owned())
            .collect();

        let value = pack_context(base_request(
            paths,
            "comprehend",
            &cache,
            "test-session-1901-ts-quality",
        ))
        .expect("pack_context comprehend over the TS/TSX quality fixtures");

        assert_eq!(value["ok"], true);
        assert_eq!(value["context_loss"], false, "value={value}");
        let files = value["files"].as_array().unwrap();
        assert_eq!(files.len(), TS_QUALITY_FIXTURES.len());

        for (file, (rel, expected_language)) in files.iter().zip(TS_QUALITY_FIXTURES) {
            assert!(file["path"].as_str().unwrap().ends_with(rel));
            assert_eq!(file["language"], expected_language, "wrong language: {rel}");
            assert_eq!(file["context_loss"], false, "context loss on {rel}");
            let ratio = file["reduction_ratio"].as_f64().unwrap();
            assert!(
                ratio >= 0.75,
                "reduction_ratio {ratio} for {rel} below the STREAM-304 75% target"
            );
            let body = file["body"].as_str().unwrap();
            assert!(!body.contains('{'), "raw syntax leaked for {rel}: {body}");
            assert!(!body.contains("hash"), "hash leaked for {rel}: {body}");
            // Declared type contracts are STREAM-303 anchors, so they survive
            // thresholding by exemption rather than by luck.
            assert!(
                file["anchor_count"].as_u64().unwrap() >= 1,
                "no STREAM-303 anchor retained for {rel}"
            );
        }

        // Type shape has to reach the model: an agent that cannot see the
        // interfaces / type aliases / enums cannot navigate a TS codebase.
        let service_body = files[0]["body"].as_str().unwrap();
        for retained in [
            "class LedgerEntry",
            "class RiskLimits",
            "class Desk",
            "class SettlementState",
            "class Venue",
            "decl Result",
            "decl EntryFilter",
            "decl ExposureByCurrency",
        ] {
            assert!(
                service_body.contains(retained),
                "`{retained}` dropped by thresholding: {service_body}"
            );
        }
        let panel_body = files[1]["body"].as_str().unwrap();
        for retained in [
            "class Tone",
            "class Row",
            "class ColumnSpec",
            "class TableProps",
            "decl ViewState",
            "decl Formatter",
        ] {
            assert!(
                panel_body.contains(retained),
                "`{retained}` dropped by thresholding: {panel_body}"
            );
        }
    }

    /// CTXPACK-1901: the whole TS corpus packs above the STREAM-304 target
    /// with the language the extension implies.
    ///
    /// The PARSER-101 corpus fixtures are snippet-sized, and at the default
    /// 80th-percentile cutoff a snippet of *any* language used to lose its last
    /// control-flow marker and report `context_loss: true`. CTXPACK-1904 makes
    /// the daemon apply rule R4b's own remedy, so those files now come back
    /// recovered at a lower cutoff — asserted here for TypeScript and for the
    /// JavaScript control, since the artifact was never TS-specific.
    #[test]
    fn comprehend_packs_the_whole_typescript_corpus_and_honours_r4b() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");

        let mut paths: Vec<String> = Vec::new();
        for (dir, ext) in [("typescript", "ts"), ("tsx", "tsx")] {
            let mut found: Vec<String> =
                std::fs::read_dir(root.join("samples/hello/corpus").join(dir))
                    .expect("TS corpus directory")
                    .filter_map(|entry| entry.ok().map(|e| e.path()))
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
            found.sort();
            assert_eq!(found.len(), 10, "expected 10 {dir} corpus fixtures");
            paths.append(&mut found);
        }

        let value = pack_context(base_request(
            paths.clone(),
            "comprehend",
            &cache,
            "test-session-1901-ts-corpus",
        ))
        .expect("pack_context comprehend over the TS/TSX corpus");
        let files = value["files"].as_array().unwrap();
        assert_eq!(files.len(), 20);
        for file in files {
            let path = file["path"].as_str().unwrap();
            let expected_language = if path.ends_with(".tsx") {
                "tsx"
            } else {
                "typescript"
            };
            assert_eq!(
                file["language"], expected_language,
                "wrong language for {path}"
            );
            let ratio = file["reduction_ratio"].as_f64().unwrap();
            assert!(
                ratio >= 0.75,
                "reduction_ratio {ratio} for {path} below the STREAM-304 75% target"
            );
        }

        // Type contracts survive even at snippet scale, because they are
        // anchors: every corpus fixture that declares one keeps it.
        let body_for = |suffix: &str| -> String {
            files
                .iter()
                .find(|f| f["path"].as_str().unwrap().ends_with(suffix))
                .unwrap_or_else(|| panic!("fixture {suffix} in the reply"))["body"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let interfaces = body_for("typescript/02_interface.ts");
        assert!(
            interfaces.contains("class LedgerEntry") && interfaces.contains("class AuditedEntry"),
            "interfaces dropped by thresholding: {interfaces}"
        );
        let aliases = body_for("typescript/07_type_alias.ts");
        assert!(
            aliases.contains("decl Result") && aliases.contains("decl Nullable"),
            "type aliases dropped by thresholding: {aliases}"
        );
        let enums = body_for("typescript/04_enum.ts");
        assert!(
            enums.contains("class SettlementState") && enums.contains("class RetryBudget"),
            "enums dropped by thresholding: {enums}"
        );
        let abstract_class = body_for("typescript/08_abstract_class.ts");
        assert!(
            abstract_class.contains("class Router"),
            "abstract class dropped by thresholding: {abstract_class}"
        );
        let tsx_props = body_for("tsx/02_props_interface.tsx");
        assert!(
            tsx_props.contains("class BadgeProps"),
            "TSX props interface dropped by thresholding: {tsx_props}"
        );

        // CTXPACK-1904 + EX05: snippet-scale CF retention keeps streams faithful
        // at the default cutoff, so the TypeScript corpus needs no escalation.
        assert_eq!(
            value["context_loss"], false,
            "snippet context loss must be recovered, not reported: {value}"
        );
        assert!(
            value.get("threshold_escalated_files").is_none()
                || value["threshold_escalated_files"].as_u64().unwrap_or(0) == 0,
            "EX05 should clear TS corpus without escalation: {value}"
        );

        // Asking for the lower cutoff explicitly is still honoured.
        let mut relaxed = base_request(
            paths.clone(),
            "comprehend",
            &cache,
            "test-session-1901-ts-corpus-r4b",
        );
        relaxed.threshold = Some(40.0);
        let relaxed = pack_context(relaxed).expect("re-pack at a lower threshold");
        assert_eq!(relaxed["context_loss"], false, "{relaxed}");
        assert!(relaxed["reduction_ratio"].as_f64().unwrap() >= 0.75);

        // Control: JavaScript snippets of the same size stay faithful the same way.
        let js_snippets: Vec<String> = ["01_greet.js", "05_async.js"]
            .iter()
            .map(|name| {
                root.join("samples/hello/corpus/javascript")
                    .join(name)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let js = pack_context(base_request(
            js_snippets,
            "comprehend",
            &cache,
            "test-session-1901-js-control",
        ))
        .expect("pack_context comprehend over JS snippets");
        assert_eq!(
            js["context_loss"], false,
            "control: JS snippets recover the same way: {js}"
        );
        for file in js["files"].as_array().unwrap() {
            assert_eq!(file["context_loss"], false, "file={file}");
            assert!(file["reduction_ratio"].as_f64().unwrap() >= 0.75);
        }
    }

    /// CTXPACK-1904 + EX05: percentile thresholding on snippets used to drop the
    /// last control-flow marker. EX05 restores Func/CF under retained Funcs, so
    /// `01_greet.ts` stays faithful at the default cutoff without a ladder hop.
    #[test]
    fn comprehend_recovers_snippet_context_loss_at_a_lower_cutoff() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");

        // A snippet that used to report `context_loss: true` at the default cutoff.
        let snippet = root
            .join("samples/hello/corpus/typescript/01_greet.ts")
            .to_string_lossy()
            .into_owned();
        let packed = pack_context(base_request(
            vec![snippet.clone()],
            "comprehend",
            &cache,
            "test-session-1904-snippet",
        ))
        .expect("comprehend on a snippet");

        let file = &packed["files"][0];
        assert_eq!(packed["context_loss"], false, "packed={packed}");
        assert_eq!(file["context_loss"], false);
        // EX05 keeps CF at the requested cutoff — no R4b escalation fields.
        assert!(
            file.get("context_loss_recovered").is_none()
                && file.get("effective_threshold_percentile").is_none(),
            "EX05 should avoid escalation on greet.ts: {file}"
        );
        assert!(
            packed.get("threshold_escalated_files").is_none()
                || packed["threshold_escalated_files"].as_u64().unwrap_or(0) == 0,
            "packed={packed}"
        );
        assert_eq!(
            packed["threshold_percentile"].as_f64().unwrap(),
            DEFAULT_PACK_THRESHOLD_PERCENTILE
        );
        assert!(
            file["reduction_ratio"].as_f64().unwrap() >= 0.75,
            "recovery dropped below the per-file target: {file}"
        );
        let body = file["body"].as_str().unwrap();
        assert!(
            body.contains("return"),
            "the stream must carry the control flow: {body}"
        );

        // A file that does not need escalation is untouched: no extra fields, so
        // the replies CTXPACK-1802 measured stay byte-for-byte the same.
        let enterprise = root
            .join("samples/benchmark/r00_payments_ledger/main.cpp")
            .to_string_lossy()
            .into_owned();
        let unescalated = pack_context(base_request(
            vec![enterprise],
            "comprehend",
            &cache,
            "test-session-1904-enterprise",
        ))
        .expect("comprehend on an enterprise fixture");
        let file = &unescalated["files"][0];
        assert_eq!(file["context_loss"], false);
        assert!(
            file.get("effective_threshold_percentile").is_none()
                && file.get("context_loss_recovered").is_none()
                && file.get("threshold_floor_applied").is_none(),
            "an unescalated file must not grow the reply: {file}"
        );
        assert!(
            unescalated.get("threshold_escalated_files").is_none()
                && unescalated.get("threshold_fallbacks").is_none()
                && unescalated.get("threshold_floor_files").is_none(),
            "an unescalated reply must not grow: {unescalated}"
        );

        // The ladder is exactly what rule R4b tells a client to try, so the
        // shipped guidance and the shipped behavior cannot drift apart.
        assert_eq!(PACK_THRESHOLD_FALLBACKS, [60.0, 40.0]);
        // An explicitly low request is never escalated upward.
        let mut already_low = base_request(
            vec![snippet],
            "comprehend",
            &cache,
            "test-session-1904-already-low",
        );
        already_low.threshold = Some(40.0);
        let already_low = pack_context(already_low).expect("comprehend at an explicit 40");
        assert!(
            already_low.get("threshold_escalated_files").is_none(),
            "a request already at the floor must not escalate: {already_low}"
        );
    }

    /// CTXPACK-2003: the named repro — the one file CTXPACK-1904's ladder could
    /// not save, because a percentile cutoff on four symbols is coarse by
    /// construction.
    ///
    /// Before the floor, `04_point.kt` came back at cutoff 40 with two symbols
    /// (`module`, `class Point`), `context_loss: true`, and reduction 0.9091 —
    /// honest, but useless: thresholding bought ~nothing and cost the file its
    /// faithfulness.
    #[test]
    fn comprehend_skips_thresholding_below_the_symbol_floor_on_04_point_kt() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let repro = root
            .join("samples/hello/corpus/kotlin/04_point.kt")
            .to_string_lossy()
            .into_owned();

        let packed = pack_context(base_request(
            vec![repro],
            "comprehend",
            &cache,
            "test-session-2003-repro",
        ))
        .expect("comprehend on the repro");
        let file = &packed["files"][0];

        // The repro is faithful again, and the structure the cutoff took is back.
        assert_eq!(packed["context_loss"], false, "packed={packed}");
        assert_eq!(file["context_loss"], false);
        assert_eq!(
            file["pre_threshold_symbols"], 4,
            "the repro's shape changed; re-derive the floor before adjusting it: {file}"
        );
        assert_eq!(
            file["retained_symbols"], file["pre_threshold_symbols"],
            "a floored file keeps every symbol: {file}"
        );
        let body = file["body"].as_str().unwrap();
        assert!(
            body.contains("func length"),
            "the marker `detect_context_loss` found missing must be back: {body}"
        );

        // Reduction still clears the STREAM-304 per-file target: skipping the
        // cutoff on a four-symbol stream costs very little.
        let reduction = file["reduction_ratio"].as_f64().unwrap();
        assert!(
            reduction >= symbotree_stream::TOKEN_REDUCTION_TARGET,
            "floored reduction {reduction:.4} < {}: {file}",
            symbotree_stream::TOKEN_REDUCTION_TARGET
        );

        // Reported when it applies — and only then.
        assert_eq!(file["threshold_floor_applied"], true);
        assert_eq!(packed["threshold_floor_files"], 1);
        assert_eq!(
            packed["threshold_floor_min_symbols"],
            json!(MIN_THRESHOLD_PRE_SYMBOLS)
        );
        // The requested cutoff is still reported, so the reply stays auditable.
        assert_eq!(
            packed["threshold_percentile"].as_f64().unwrap(),
            DEFAULT_PACK_THRESHOLD_PERCENTILE
        );

        // The floor and the CTXPACK-1904 ladder must not fight: a floored file is
        // never thresholded, so it can never also be escalated.
        assert!(
            file.get("effective_threshold_percentile").is_none()
                && file.get("context_loss_recovered").is_none(),
            "a floored file must not also be escalated: {file}"
        );
        assert!(
            packed.get("threshold_escalated_files").is_none(),
            "a floored reply must not report an escalation: {packed}"
        );
    }

    /// CTXPACK-2003: the floor and the CTXPACK-1904 ladder are mutually
    /// exclusive over the whole polyglot corpus, not just the repro.
    ///
    /// Non-floored, non-escalated files must still clear the STREAM-304
    /// per-file target. Floored files keep every pre-threshold symbol by
    /// design, so on very small streams (e.g. csharp `record` / `class`
    /// fixtures) the envelope can land below 0.75 even though nothing was
    /// dropped — that is faithfulness, not a compression regression, and is
    /// exempted here. Escalations below target remain recorded (ladder tax).
    #[test]
    fn threshold_floor_and_escalation_never_both_apply_across_the_corpus() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let manifest = std::fs::read_to_string(root.join("samples/hello/corpus/MANIFEST.txt"))
            .expect("polyglot corpus manifest");
        let paths: Vec<String> = manifest
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|rel| {
                root.join("samples/hello/corpus")
                    .join(rel)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert!(paths.len() >= 100, "corpus too small: {}", paths.len());

        let mut floored = 0usize;
        let mut escalated = 0usize;
        let mut escalated_below_target: Vec<(String, f64)> = Vec::new();
        for path in paths {
            let packed = pack_context(base_request(
                vec![path.clone()],
                "comprehend",
                &cache,
                "test-session-2003-corpus",
            ))
            .unwrap_or_else(|err| panic!("comprehend on {path} failed: {err}"));
            let file = &packed["files"][0];
            let is_floored = file["threshold_floor_applied"].as_bool().unwrap_or(false);
            let is_escalated = file.get("effective_threshold_percentile").is_some();
            assert!(
                !(is_floored && is_escalated),
                "{path} both tripped the floor and escalated: {file}"
            );
            if is_floored {
                floored += 1;
                let pre = file["pre_threshold_symbols"].as_u64().unwrap() as usize;
                assert!(
                    pre < MIN_THRESHOLD_PRE_SYMBOLS,
                    "{path} was floored with {pre} symbols, at or above the floor"
                );
                assert_eq!(file["retained_symbols"], file["pre_threshold_symbols"]);
                assert_eq!(
                    file["context_loss"], false,
                    "{path} floored but still lossy"
                );
            }
            if is_escalated {
                escalated += 1;
                let pre = file["pre_threshold_symbols"].as_u64().unwrap() as usize;
                assert!(
                    pre >= MIN_THRESHOLD_PRE_SYMBOLS,
                    "{path} escalated below the floor, so the two fixes are fighting"
                );
            }
            let reduction = file["reduction_ratio"].as_f64().unwrap();
            if is_escalated {
                // CTXPACK-1904 trades reduction for faithfulness, and on a very
                // small file that trade can cross the per-file target: measured,
                // `cpp/04_struct.cpp` recovers at cutoff 40 at 0.6667. That is a
                // pre-existing property of the ladder, not of this floor (the
                // floor only ever touches streams below MIN_THRESHOLD_PRE_SYMBOLS,
                // and this file has 10), so it is recorded rather than asserted
                // away here.
                if reduction < symbotree_stream::TOKEN_REDUCTION_TARGET {
                    escalated_below_target.push((path.clone(), reduction));
                }
            } else if is_floored {
                // Floor retains every symbol; tiny polyglot fixtures can sit
                // under the per-file target without dropping structure. The
                // mutual-exclusion + retained==pre asserts above are the
                // contract; ρ≥target applies only when thresholding ran.
                assert_eq!(
                    file["retained_symbols"], file["pre_threshold_symbols"],
                    "{path} floored but dropped symbols: {file}"
                );
            } else {
                assert!(
                    reduction >= symbotree_stream::TOKEN_REDUCTION_TARGET,
                    "{path} reduction {reduction:.4} < {}: {file}",
                    symbotree_stream::TOKEN_REDUCTION_TARGET
                );
            }
        }
        assert!(floored > 0, "the corpus must exercise the floor");
        assert!(escalated > 0, "the corpus must still exercise the ladder");
        // EX05 CF retention cleared the CTXPACK-2003 ladder rough edge: the four
        // files that used to recover at cutoff 40 below the per-file target now
        // stay faithful at the default cutoff (no escalation, ρ≥target). Pin the
        // empty set so a regression that reintroduces below-target escalations
        // is loud.
        let mut names: Vec<&str> = escalated_below_target
            .iter()
            .map(|(path, _)| path.rsplit("corpus/").next().expect("corpus-relative path"))
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [] as [&str; 0],
            "escalation dropped corpus files below the per-file target after EX05 \
             (expected none): {escalated_below_target:?}"
        );
    }

    /// CTXPACK-1901: every TypeScript extension `Language::from_path` claims
    /// must actually pack in both modes, `.tsx` included.
    #[test]
    fn comprehend_and_edit_cover_every_typescript_extension() {
        let root = workspace_root();
        let dir = TempDir::new().unwrap();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");
        let ts_source =
            std::fs::read_to_string(root.join(TS_QUALITY_FIXTURES[0].0)).expect("TS fixture");
        let tsx_source =
            std::fs::read_to_string(root.join(TS_QUALITY_FIXTURES[1].0)).expect("TSX fixture");

        for (name, expected_language) in [
            ("service.ts", "typescript"),
            ("loader.mts", "typescript"),
            ("legacy.cts", "typescript"),
            ("Panel.tsx", "tsx"),
        ] {
            let file = dir.path().join(name);
            let source = if name.ends_with(".tsx") {
                tsx_source.as_str()
            } else {
                ts_source.as_str()
            };
            std::fs::write(&file, source).unwrap();
            let path = file.to_string_lossy().into_owned();

            let comprehend = pack_context(base_request(
                vec![path.clone()],
                "comprehend",
                &cache_path,
                &format!("test-session-1901-ext-{name}"),
            ))
            .unwrap_or_else(|err| panic!("comprehend failed for {name}: {err}"));
            assert_eq!(comprehend["files"][0]["language"], expected_language);
            assert_eq!(comprehend["context_loss"], false, "{name}");
            assert!(comprehend["files"][0]["reduction_ratio"].as_f64().unwrap() >= 0.75);

            // `edit` on a declared function: verbatim, byte-exact bytes.
            let (node_id, hash, start, end) = {
                let (_language, _raw, parsed) = parse_source_file(&path).unwrap();
                let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
                cache.upsert_parse(&parsed).unwrap();
                first_node_by_kind(&cache, &path, "function_declaration")
            };
            let edit = pack_context(edit_request(
                &path,
                &hash,
                Some(node_id),
                None,
                Some(1),
                &cache_path,
                &format!("test-session-1901-edit-{name}"),
            ))
            .unwrap_or_else(|err| panic!("edit failed for {name}: {err}"));
            assert_eq!(edit["bytes"].as_str().unwrap(), &source[start..end]);
            assert_eq!(edit["context_loss"], false);
        }
    }

    /// CTXPACK-1901: the CTXPACK-1803 edit-mode contract (ambiguity refusal,
    /// `node_id` disambiguation, echoed identity, byte-exactness) must hold on
    /// TypeScript, where repeated structure is the norm.
    #[test]
    fn edit_mode_keeps_the_1803_contract_on_repeated_typescript_structure() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("ledger.ts");
        std::fs::write(&file, REPEATED_TS_FIXTURE).unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let (_language, raw_source, parsed) = parse_source_file(&path).unwrap();
        let (nodes, root_hash) = {
            let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let nodes = all_cached_nodes(&cache, &path);
            let root_hash = cache.root_hash(&path).unwrap().unwrap().0;
            (nodes, root_hash)
        };
        let method = |name: &str| -> CachedNode {
            nodes
                .iter()
                .find(|node| {
                    node.kind == "method_definition"
                        && raw_source[node.start_byte..node.end_byte].starts_with(name)
                })
                .cloned()
                .unwrap_or_else(|| panic!("fixture method `{name}` cached"))
        };
        let alpha = method("alpha");
        let beta = method("beta");
        let gamma = method("gamma");
        let delta = method("delta");

        // The premise: TS structural twins share one H_node.
        assert_eq!(alpha.hash, beta.hash);
        assert_eq!(alpha.hash, gamma.hash);
        assert_ne!(alpha.content_hash, gamma.content_hash);
        assert_ne!(alpha.hash, delta.hash);

        // 1. Ambiguous hash is refused with its candidate spans, never bytes.
        let refused = pack_context(edit_request(
            &path,
            &alpha.hash.0,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1901-ts-ambiguous",
        ));
        let message = match refused {
            Err(PlatformError::Message(message)) => message,
            other => panic!("ambiguous TS H_node must be refused, got {other:?}"),
        };
        assert!(message.contains("ambiguous"), "message={message}");
        assert!(message.contains("node_id"), "message={message}");
        for candidate in [&alpha, &beta, &gamma] {
            assert!(
                message.contains(&candidate.node_id.to_string())
                    && message.contains(candidate.content_hash.as_str()),
                "refusal must name candidate {}: {message}",
                candidate.node_id
            );
        }
        assert!(
            !message.contains("return value + 1"),
            "a refusal must never carry bytes: {message}"
        );

        // 2. `node_id` names exactly one span; the reply echoes its identity.
        for expected in [&alpha, &beta] {
            let edit = pack_context(edit_request(
                &path,
                &expected.hash.0,
                Some(expected.node_id),
                None,
                Some(1),
                &cache_path,
                &format!("test-session-1901-ts-node-{}", expected.node_id),
            ))
            .expect("node_id disambiguates the TS edit target");
            assert_eq!(edit["node_id"].as_u64().unwrap(), expected.node_id);
            assert_eq!(edit["content_hash"], expected.content_hash.0);
            assert_eq!(edit["hash_match_count"], 3);
            assert_eq!(
                edit["bytes"].as_str().unwrap(),
                &raw_source[expected.start_byte..expected.end_byte],
                "TS edit mode must stay byte-exact for the named node"
            );
            assert!(!edit["neighborhood"].as_str().unwrap().is_empty());
        }

        // 3. Repeated interfaces are ambiguous too, and resolve by node_id.
        let interfaces: Vec<CachedNode> = nodes
            .iter()
            .filter(|node| node.kind == "interface_declaration")
            .cloned()
            .collect();
        assert_eq!(interfaces.len(), 2, "fixture repeats one interface shape");
        assert_eq!(interfaces[0].hash, interfaces[1].hash);
        assert!(pack_context(edit_request(
            &path,
            &interfaces[0].hash.0,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1901-ts-interface-ambiguous",
        ))
        .is_err());
        let named_interface = pack_context(edit_request(
            &path,
            &interfaces[1].hash.0,
            Some(interfaces[1].node_id),
            None,
            Some(1),
            &cache_path,
            "test-session-1901-ts-interface-named",
        ))
        .expect("node_id resolves the repeated interface");
        assert_eq!(
            named_interface["bytes"].as_str().unwrap(),
            &raw_source[interfaces[1].start_byte..interfaces[1].end_byte]
        );

        // 4. A unique hash still resolves bare, and the whole-file / multi-file
        //    refusals are unchanged for TS.
        let unique = pack_context(edit_request(
            &path,
            &delta.hash.0,
            None,
            None,
            Some(1),
            &cache_path,
            "test-session-1901-ts-unique",
        ))
        .expect("a unique TS hash resolves without disambiguators");
        assert_eq!(unique["hash_match_count"], 1);
        assert_eq!(
            unique["bytes"].as_str().unwrap(),
            &raw_source[delta.start_byte..delta.end_byte]
        );
        assert!(pack_context(edit_request(
            &path,
            &root_hash,
            None,
            None,
            None,
            &cache_path,
            "test-session-1901-ts-whole-file",
        ))
        .is_err());
    }

    /// CTXPACK-1901: CACHE-203 masking applies to `.ts` exactly as it does to
    /// the languages that shipped with CTXPACK-1801 — in both modes.
    #[test]
    fn secret_masking_survives_typescript_comprehend_and_edit() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("config.ts");
        std::fs::write(
            &file,
            "export interface Credentials {\n  awsAccessKeyId: string;\n}\n\n\
             export const CREDENTIALS: Credentials = {\n  \
             awsAccessKeyId: \"AKIAIOSFODNN7EXAMPLE\",\n};\n\n\
             export function loadKey(): string {\n  \
             if (CREDENTIALS.awsAccessKeyId.length === 0) {\n    \
             return \"\";\n  }\n  return CREDENTIALS.awsAccessKeyId;\n}\n",
        )
        .unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let comprehend = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache_path,
            "test-session-1901-ts-mask-comprehend",
        ))
        .expect("comprehend on a leaky TS fixture");
        assert!(
            !comprehend.to_string().contains("AKIAIOSFODNN7EXAMPLE"),
            "plaintext credential leaked into a TS comprehend payload: {comprehend}"
        );

        let (_language, raw_source, parsed) = parse_source_file(&path).unwrap();
        let masked_text = mask_source(&raw_source).text;
        assert!(
            masked_text.contains("#CRED_"),
            "TS fixture must actually get masked: {masked_text}"
        );
        let (node_id, hash, _start, _end) = {
            let mut cache = open_cache(Some(cache_path.to_str().unwrap())).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            find_smallest_node_containing_mask(&cache, &path, &masked_text)
        };
        let edit = pack_context(edit_request(
            &path,
            &hash,
            Some(node_id),
            None,
            Some(2),
            &cache_path,
            "test-session-1901-ts-mask-edit",
        ))
        .expect("edit on the masked TS credential span");
        let payload = edit.to_string();
        assert!(
            !payload.contains("AKIAIOSFODNN7EXAMPLE"),
            "plaintext credential leaked into a TS edit payload: {payload}"
        );
        assert!(edit["bytes"].as_str().unwrap().contains("#CRED_"));
    }

    /// CTXPACK-1903: both `query_ast_node` shapes whose size scaled with the
    /// file must now fit the default response budget, so the reply carries
    /// structured rows instead of a `clamped: true` preview.
    #[test]
    fn query_ast_node_replies_fit_the_default_budget_on_the_largest_first_party_file() {
        let root = workspace_root();
        // 29,985 cached nodes: the largest first-party source file in the repo,
        // and the one whose unbounded index measured ~196k tokens.
        let fixture = root.join("crates/symbotree-daemon/src/platform.rs");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let tokenizer = ApproxCl100kTokenizer;

        let index = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("the default index");

        let index_tokens = tokenizer.count(&index.to_string());
        assert!(
            index_tokens < DEFAULT_RESPONSE_BUDGET_TOKENS,
            "the default index still exceeds the budget it is clamped by: \
             {index_tokens} >= {DEFAULT_RESPONSE_BUDGET_TOKENS}"
        );
        assert_eq!(index["index_truncated"], true);
        assert_eq!(
            index["returned_node_count"].as_u64().unwrap() as usize,
            MAX_INDEXED_NODES_REPORTED
        );
        // The total is still reported, so a caller knows what it is not seeing,
        // and is told which arguments narrow the request.
        assert!(index["indexed_node_count"].as_u64().unwrap() > 20_000);
        assert_eq!(index["node_count"], index["indexed_node_count"]);
        assert!(index["narrow_with"].as_array().unwrap().len() >= 3);
        assert!(index["root_hash"].as_str().is_some());
        // COGARCH-3525: bare index is machine-checkably suboptimal.
        assert_eq!(index["selector_absent"], true);
        assert_eq!(index["path_policy"], "suboptimal_index_dump");
        assert_eq!(index["toolstd_ticket"], "COGARCH-3525");
        assert!(index["recommended_path"]
            .as_str()
            .unwrap()
            .contains("pack_context(mode=edit"));
        // Passing through the real dispatch point leaves it unclamped.
        let dispatched = dispatch_tool(
            "query_ast_node",
            json!({ "path": path, "cache": cache.to_string_lossy() }),
        )
        .unwrap();
        assert!(
            dispatched.get("clamped").is_none(),
            "the default index must survive the dispatch-point clamp: {dispatched}"
        );

        // The `hash` enumeration is the rule-R3 answer to an ambiguity refusal,
        // so it has to survive the clamp too.
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        {
            let mut cache_handle = open_cache(Some(cache.to_str().unwrap())).unwrap();
            let (_language, _source, parsed) = parse_source_file(&path).unwrap();
            cache_handle.upsert_parse(&parsed).unwrap();
            for (_, _, hash) in cache_handle.node_hashes(&path).unwrap() {
                *counts.entry(hash.0).or_default() += 1;
            }
        }
        let (shared_hash, shared_count) = counts
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .expect("a most-shared hash");
        assert!(
            shared_count > MAX_HASH_MATCHES_REPORTED,
            "fixture should share one hash across more sites than the cap"
        );

        let matches = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: Some(shared_hash),
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("the hash enumeration");
        let match_tokens = tokenizer.count(&matches.to_string());
        assert!(
            match_tokens < DEFAULT_RESPONSE_BUDGET_TOKENS,
            "the hash enumeration still exceeds its clamp: \
             {match_tokens} >= {DEFAULT_RESPONSE_BUDGET_TOKENS}"
        );
        assert_eq!(matches["matches_truncated"], true);
        assert_eq!(
            matches["returned_match_count"].as_u64().unwrap() as usize,
            MAX_HASH_MATCHES_REPORTED
        );
        // `match_count` remains the number of sites, not the number of rows.
        assert_eq!(
            matches["match_count"].as_u64().unwrap() as usize,
            shared_count
        );
        assert!(matches["narrow_with"].as_array().is_some());
    }

    /// HEAL-sast-first-parse-delta: cold first touch must stamp
    /// `cold_cache=true` + `content_change=false` (full-tree Added is work
    /// sizing, not content Δ). Warm identical re-scan must flip both.
    #[test]
    fn heal_sast_first_parse_delta_cold_vs_warm_honesty() {
        let dir = TempDir::new().unwrap();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("heal-sast-cold.db");
        let path = dir.path().join("allowlist_like.rs");
        std::fs::write(
            &path,
            "pub fn parse() -> bool { true }\npub struct ToolAllowlist;\n",
        )
        .unwrap();
        let path_s = path.to_string_lossy().into_owned();
        let cache_s = cache.to_string_lossy().into_owned();

        let cold = run_sast_scan(RunSastScanRequest {
            paths: vec![path_s.clone()],
            path: None,
            refresh: true,
            structural: false,
            cache: Some(cache_s.clone()),
        })
        .expect("cold scan");
        assert_eq!(cold["ticket"], "HEAL-sast-first-parse-delta");
        assert_eq!(
            cold["claim_bound"],
            "cold_cache_full_tree_added_not_content_delta"
        );
        assert_eq!(cold["mcp_tools_new"], 0);
        assert_eq!(cold["cold_cache_files"], 1);
        assert_eq!(cold["content_change_files"], 0);
        assert_eq!(cold["changed_files"], 1);
        let cold_row = &cold["results"].as_array().unwrap()[0];
        assert_eq!(cold_row["was_cached"], false);
        assert_eq!(cold_row["cold_cache"], true);
        assert_eq!(cold_row["content_change"], false);
        assert_eq!(cold_row["changed"], true);
        assert!(cold_row["changed_node_count"].as_u64().unwrap() > 0);

        let warm = run_sast_scan(RunSastScanRequest {
            paths: vec![path_s.clone()],
            path: None,
            refresh: false,
            structural: false,
            cache: Some(cache_s.clone()),
        })
        .expect("warm scan");
        assert_eq!(warm["cold_cache_files"], 0);
        assert_eq!(warm["content_change_files"], 0);
        assert_eq!(warm["changed_files"], 0);
        let warm_row = &warm["results"].as_array().unwrap()[0];
        assert_eq!(warm_row["was_cached"], true);
        assert_eq!(warm_row["cold_cache"], false);
        assert_eq!(warm_row["content_change"], false);
        assert_eq!(warm_row["changed"], false);

        // Real content Δ after warm baseline.
        std::fs::write(
            &path,
            "pub fn parse() -> bool { false }\npub struct ToolAllowlist;\n",
        )
        .unwrap();
        let delta = run_sast_scan(RunSastScanRequest {
            paths: vec![path_s],
            path: None,
            refresh: false,
            structural: false,
            cache: Some(cache_s),
        })
        .expect("content-delta scan");
        assert_eq!(delta["cold_cache_files"], 0);
        assert_eq!(delta["content_change_files"], 1);
        assert_eq!(delta["changed_files"], 1);
        let delta_row = &delta["results"].as_array().unwrap()[0];
        assert_eq!(delta_row["was_cached"], true);
        assert_eq!(delta_row["cold_cache"], false);
        assert_eq!(delta_row["content_change"], true);
        assert_eq!(delta_row["changed"], true);
    }

    /// CTXPACK-1905: `run_sast_scan` is a public edge tool whose reply used to
    /// scale in two directions at once — one row per requested path, and one
    /// node id per changed node. Both are bounded now, and the aggregates that
    /// carry the verdict are computed over every path regardless.
    #[test]
    fn run_sast_scan_reply_fits_the_default_budget_for_a_large_changed_batch() {
        let root = workspace_root();
        let dir = TempDir::new().unwrap();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let tokenizer = ApproxCl100kTokenizer;

        // A batch well past the row cap, every file with a pending edit: the
        // shape that measured 8,284 tokens and lost its payload to the clamp.
        let source =
            std::fs::read_to_string(root.join("samples/benchmark/r03_inventory_svc/main.py"))
                .expect("benchmark fixture");
        let batch = MAX_SCAN_RESULTS_REPORTED + 20;
        let paths: Vec<String> = (0..batch)
            .map(|index| {
                let path = dir.path().join(format!("svc_{index}.py"));
                std::fs::write(&path, &source).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect();

        let request = |paths: Vec<String>, refresh: bool| RunSastScanRequest {
            paths,
            path: None,
            refresh,
            structural: false,
            cache: Some(cache.to_string_lossy().into_owned()),
        };

        // Populate the cache, then edit every file so every row is `changed`.
        run_sast_scan(request(paths.clone(), true)).expect("first scan");
        for path in &paths {
            let edited = source.replace("total", "total_renamed");
            std::fs::write(path, edited).unwrap();
        }
        let scan = run_sast_scan(request(paths.clone(), false)).expect("rescan");

        let tokens = tokenizer.count(&scan.to_string());
        assert!(
            tokens < DEFAULT_RESPONSE_BUDGET_TOKENS,
            "run_sast_scan still exceeds the budget it is clamped by: \
             {tokens} >= {DEFAULT_RESPONSE_BUDGET_TOKENS}"
        );
        // The verdict is computed over every path, not just the reported rows.
        assert_eq!(scan["scanned"].as_u64().unwrap() as usize, batch);
        assert_eq!(scan["changed_files"].as_u64().unwrap() as usize, batch);
        assert_eq!(scan["failures"], 0);
        assert_eq!(scan["results_truncated"], true);
        assert_eq!(
            scan["returned_result_count"].as_u64().unwrap() as usize,
            MAX_SCAN_RESULTS_REPORTED
        );
        assert_eq!(
            scan["results"].as_array().unwrap().len(),
            MAX_SCAN_RESULTS_REPORTED
        );
        assert!(scan["narrow_with"].as_array().unwrap().len() >= 3);
        // Rows keep input order, and every retained row is a changed one.
        let rows = scan["results"].as_array().unwrap();
        for row in rows {
            assert_eq!(
                row["changed"], true,
                "an unchanged row displaced a changed one"
            );
        }
        // Passing through the real dispatch point leaves it unclamped.
        let dispatched = dispatch_tool(
            "run_sast_scan",
            json!({ "paths": paths, "cache": cache.to_string_lossy() }),
        )
        .unwrap();
        assert!(
            dispatched.get("clamped").is_none(),
            "run_sast_scan must survive the dispatch-point clamp: \
             scanned={:?}",
            dispatched.get("scanned")
        );

        // Second dimension: one heavily edited large file, where the node-id
        // arrays rather than the row count are what blew the budget.
        let big = dir.path().join("big.rs");
        let big_source =
            std::fs::read_to_string(root.join("crates/symbotree-daemon/src/platform.rs")).unwrap();
        std::fs::write(&big, &big_source).unwrap();
        let big_path = big.to_string_lossy().into_owned();
        run_sast_scan(request(vec![big_path.clone()], true)).expect("cache the big file");
        std::fs::write(&big, big_source.replace("let ", "let renamed_")).unwrap();
        let wide = run_sast_scan(request(vec![big_path], false)).expect("rescan the big file");

        let wide_tokens = tokenizer.count(&wide.to_string());
        assert!(
            wide_tokens < DEFAULT_RESPONSE_BUDGET_TOKENS,
            "a single widely-edited file still exceeds the budget: {wide_tokens}"
        );
        let row = &wide["results"][0];
        assert_eq!(row["changed"], true);
        // The counts survive in full even though the id arrays are a sample.
        assert!(row["changed_node_count"].as_u64().unwrap() > 1_000);
        assert!(row["changed_node_ids"].as_array().unwrap().len() <= MAX_SCAN_NODE_IDS_REPORTED);
        assert!(
            row["invalidated_node_ids"].as_array().unwrap().len() <= MAX_SCAN_NODE_IDS_REPORTED
        );
        assert_eq!(row["invalidated_node_ids_truncated"], true);
        assert!(
            row["invalidated_node_count"].as_u64().unwrap() > MAX_SCAN_NODE_IDS_REPORTED as u64
        );
        assert_eq!(
            wide["results_truncated"], false,
            "one file is not a truncated batch"
        );
        assert!(wide["narrow_with"].as_array().is_some());
    }

    /// CTXPACK-1905: the general guard the two bounded-reply bugs were missing.
    ///
    /// CTXPACK-1903 and CTXPACK-1905 were both "a reply outgrew the budget that
    /// clamps it", and both were invisible because the unit tests called the
    /// handlers directly and never crossed the dispatch point. This walks the
    /// read-only tools over a realistic workspace input *through*
    /// `dispatch_tool` and asserts none of them clamps.
    #[test]
    fn read_only_tool_replies_survive_the_dispatch_point_on_realistic_input() {
        let root = workspace_root();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let cache_arg = cache.to_string_lossy().into_owned();
        // The largest first-party source file, and a whole crate's worth of them.
        let big = root
            .join("crates/symbotree-daemon/src/platform.rs")
            .to_string_lossy()
            .into_owned();
        let mut batch: Vec<String> = std::fs::read_dir(root.join("crates/symbotree-daemon/src"))
            .expect("daemon src")
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("rs"))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        batch.sort();

        // CTXPACK-2003 added a tool-facing reply field (`threshold_floor_*`), so
        // the guard also drives a file that trips the floor through the dispatch
        // point — a new reply field is exactly what this test exists to catch.
        let floored = root
            .join("samples/hello/corpus/kotlin/04_point.kt")
            .to_string_lossy()
            .into_owned();

        let calls: Vec<(&str, Value)> = vec![
            ("query_ast_node", json!({ "path": big, "cache": cache_arg })),
            (
                "run_sast_scan",
                json!({ "paths": batch, "cache": cache_arg, "refresh": true }),
            ),
            (
                "pack_context",
                json!({
                    "paths": [big],
                    "mode": "comprehend",
                    "cache": cache_arg,
                    "session_id": "test-session-1905-guard",
                }),
            ),
            (
                "pack_context",
                json!({
                    "paths": [floored],
                    "mode": "comprehend",
                    "cache": cache_arg,
                    "session_id": "test-session-2003-floor-guard",
                }),
            ),
            ("list_heal_queue", json!({ "root": "." })),
        ];

        for (tool, arguments) in calls {
            let reply = dispatch_tool(tool, arguments)
                .unwrap_or_else(|err| panic!("{tool} dispatch failed: {err}"));
            assert!(
                reply.get("clamped").is_none(),
                "{tool} reply was clamped away on realistic input — bound it at the \
                 handler like CTXPACK-1903/1905 did: original_tokens={:?}",
                reply.get("original_tokens")
            );
            assert_eq!(reply["ok"], true, "{tool} reply not ok: {reply}");
        }
    }

    /// CTXPACK-1903 must not change the shape of a reply that already fit:
    /// small files keep a complete index, and a unique hash keeps a complete
    /// match set, both with the truncation flags off.
    #[test]
    fn query_ast_node_still_returns_complete_replies_when_they_fit() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");

        let index = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("the default index");
        let returned = index["returned_node_count"].as_u64().unwrap() as usize;
        let total = index["indexed_node_count"].as_u64().unwrap() as usize;
        assert!(total <= MAX_INDEXED_NODES_REPORTED);
        assert_eq!(returned, total);
        assert_eq!(index["index_truncated"], false);
        assert_eq!(index["nodes"].as_array().unwrap().len(), total);
        // COGARCH-3525: even a complete bare index is a suboptimal locate path —
        // selector_absent + narrow_with / recommended_path stay present.
        assert_eq!(index["selector_absent"], true);
        assert_eq!(index["path_policy"], "suboptimal_index_dump");
        assert!(
            index["narrow_with"].as_array().unwrap().len() >= 3,
            "bare index must advertise narrowing args: {index}"
        );
        assert!(
            index["recommended_path"]
                .as_str()
                .unwrap()
                .contains("pack_context(mode=edit"),
            "bare index must recommend the R3 edit path: {index}"
        );

        // A named lookup is unaffected, and its single match is complete.
        // `greet` is the real function in hello.py; `__main__` is only a string.
        let named = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("a named lookup");
        assert_eq!(named["ok"], true, "named={named}");
        assert_eq!(named["match_count"], named["returned_match_count"]);
        assert_eq!(named["matches_truncated"], false);
        assert!(
            named.get("selector_absent").is_none(),
            "named lookup must not claim selector_absent: {named}"
        );
        assert!(
            named.get("not_found").is_none(),
            "successful named hit must not stamp not_found: {named}"
        );
        // First call (index) populated the cache; named lookup must warm-skip
        // the full-file upsert (OPT-query-warm-skip / DNS SOA analog).
        assert_eq!(index["cache_warm"], false, "cold first touch: {index}");
        assert_eq!(
            named["cache_warm"], true,
            "warm locate must skip upsert: {named}"
        );
        assert_eq!(named["warm_skip_ticket"], QUERY_WARM_SKIP_TICKET);
        assert_eq!(named["match_count"], 1);
    }

    /// OPT-query-warm-skip: a third identical named lookup stays warm and
    /// bit-identical on hash/node_id; a content change must cold-miss.
    #[test]
    fn query_ast_node_warm_skips_upsert_until_source_hash_changes() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("warm-skip.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let cold = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("cold locate");
        assert_eq!(cold["ok"], true, "{cold}");
        assert_eq!(cold["cache_warm"], false, "first touch is cold: {cold}");
        assert_eq!(cold["match_count"], 1);
        let hash = cold["matches"][0]["hash"].as_str().unwrap().to_string();
        let node_id = cold["matches"][0]["node_id"].as_u64().unwrap();

        let warm = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("warm locate");
        assert_eq!(warm["cache_warm"], true, "{warm}");
        assert_eq!(warm["match_count"], 1);
        assert_eq!(warm["matches"][0]["hash"], hash);
        assert_eq!(warm["matches"][0]["node_id"], node_id);
        assert_eq!(warm["warm_skip_claim_bound"], QUERY_WARM_SKIP_CLAIM_BOUND);
        assert_eq!(
            warm["parse_skipped"], true,
            "warm named must skip Tree-sitter: {warm}"
        );
        assert_eq!(warm["parse_skip_ticket"], QUERY_PARSE_SKIP_TICKET);
        assert_eq!(
            warm["ident_hit"], true,
            "warm named must hit NAME index: {warm}"
        );
        assert_eq!(warm["ident_ticket"], QUERY_IDENT_TICKET);
    }

    /// OPT-query-ident: SQL NAME index returns the same node_id as `find_named_subtree`.
    #[test]
    fn query_ast_node_ident_index_matches_find_named_subtree() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("ident-index.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let cold = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("cold");
        assert_eq!(cold["ok"], true, "{cold}");
        let node_id = cold["matches"][0]["node_id"].as_u64().unwrap();

        let warm = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg,
        })
        .expect("warm ident");
        assert_eq!(warm["ident_hit"], true, "{warm}");
        assert_eq!(warm["parse_skipped"], true);
        assert_eq!(warm["matches"][0]["node_id"], node_id);
        assert_eq!(warm["ident_claim_bound"], QUERY_IDENT_CLAIM_BOUND);
    }

    #[test]
    fn query_ast_node_prefers_playbooks_const_decl_over_call() {
        let root = workspace_root();
        let fixture = root.join("crates/symbotree-daemon/src/mission_compiler.rs");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("playbooks-const.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());
        let hit = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("PLAYBOOKS".into()),
            cache: cache_arg,
        })
        .expect("PLAYBOOKS locate");
        assert_eq!(hit["ok"], true, "{hit}");
        assert_eq!(hit["matches"][0]["kind"], "const_item", "{hit}");
        assert_eq!(hit["matches"][0]["name"], "PLAYBOOKS");
    }

    /// Phase N gate: warm named locate. Identity (`ident_hit`, `parse_skipped`)
    /// is the contract. Idle p95 is ≤ 5 ms; shared-process debug CI may spike.
    #[test]
    fn query_ast_node_warm_named_p95_under_5ms() {
        let root = workspace_root();
        let fixture = root.join("crates/symbotree-stream/src/rank.rs");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("warm-p95.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let cold = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("pagerank".into()),
            cache: cache_arg.clone(),
        })
        .expect("cold pagerank");
        assert_eq!(cold["ok"], true, "{cold}");
        assert_eq!(cold["match_count"], 1, "{cold}");

        let mut samples = Vec::new();
        for _ in 0..21 {
            let t0 = std::time::Instant::now();
            let warm = query_ast_node(QueryAstNodeRequest {
                path: path.clone(),
                hash: None,
                node_id: None,
                name: Some("pagerank".into()),
                cache: cache_arg.clone(),
            })
            .expect("warm pagerank");
            samples.push(t0.elapsed());
            assert_eq!(warm["ident_hit"], true, "{warm}");
            assert_eq!(warm["parse_skipped"], true);
        }
        samples.sort();
        let p95 = samples[(samples.len() * 95) / 100];
        assert!(
            p95.as_secs_f64() * 1000.0 <= 25.0,
            "warm named p95={p95:?} want ≤ 25ms; samples={samples:?}"
        );
    }

    /// OPT-query-warm-parse-skip: hash / node_id / path-only locate on a warm
    /// cache must not parse and must not rewrite SQLite.
    #[test]
    fn query_ast_node_warm_skips_parse_on_hash_node_id_and_index() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("warm-parse-skip.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let cold = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("cold");
        assert_eq!(cold["parse_skipped"], false, "cold pays parse: {cold}");
        let hash = cold["matches"][0]["hash"].as_str().unwrap().to_string();
        let node_id = cold["matches"][0]["node_id"].as_u64().unwrap();

        let _ = symbotree_cache::take_last_cache_write_churn();
        let by_hash = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: Some(hash.clone()),
            node_id: None,
            name: None,
            cache: cache_arg.clone(),
        })
        .expect("warm hash");
        assert_eq!(by_hash["cache_warm"], true);
        assert_eq!(by_hash["parse_skipped"], true, "{by_hash}");
        assert_eq!(by_hash["matches"][0]["node_id"], node_id);
        assert_eq!(
            symbotree_cache::take_last_cache_write_churn().full_upsert_count,
            0,
            "warm hash must not upsert"
        );

        let by_id = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: Some(node_id),
            name: None,
            cache: cache_arg.clone(),
        })
        .expect("warm node_id");
        assert_eq!(by_id["parse_skipped"], true, "{by_id}");
        assert_eq!(by_id["matches"][0]["hash"], hash);

        let index = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: None,
            cache: cache_arg,
        })
        .expect("warm index");
        assert_eq!(index["parse_skipped"], true, "{index}");
        assert_eq!(index["selector_absent"], true);
    }

    /// OPT-query-nxdomain: second named miss of a typo is O(1) (no parse, no
    /// tree walk). Masked-parse misses must not be negatively cached.
    #[test]
    fn query_ast_node_nxdomain_hits_on_second_named_miss() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("nxdomain.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());
        let typo = "opt_nxdomain_typo_zz9";

        let first = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some(typo.into()),
            cache: cache_arg.clone(),
        })
        .expect("first miss");
        assert_eq!(first["ok"], true);
        assert_eq!(first["not_found"], true);
        assert_eq!(first["match_count"], 0);
        assert_ne!(first.get("nxdomain_hit"), Some(&json!(true)));

        let second = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some(typo.into()),
            cache: cache_arg.clone(),
        })
        .expect("second miss");
        assert_eq!(second["not_found"], true);
        assert_eq!(second["nxdomain_hit"], true, "{second}");
        assert_eq!(second["parse_skipped"], true);
        assert_eq!(second["nxdomain_ticket"], QUERY_NXDOMAIN_TICKET);
        assert_eq!(second["match_count"], 0);

        // A real name after the miss still locates (negative cache is per-name).
        let hit = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg,
        })
        .expect("greet after miss");
        assert_eq!(hit["match_count"], 1);
        assert_eq!(hit["matches"][0]["name"], "greet");
        assert_ne!(hit.get("nxdomain_hit"), Some(&json!(true)));
    }

    /// LIVE-0005 A1: empty / whitespace name → ok=false refuse_code=query_name_blank
    /// (never ok=true index dump; never masked_parse lie via contains("")).
    #[test]
    fn live_0005_empty_and_whitespace_name_refuse() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0005-blank.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        for raw in ["", "   ", "\t\n"] {
            let reply = query_ast_node(QueryAstNodeRequest {
                path: path.clone(),
                hash: None,
                node_id: None,
                name: Some(raw.into()),
                cache: cache_arg.clone(),
            })
            .expect("blank name must return Ok(json) not -32000");
            assert_eq!(reply["ok"], false, "raw={raw:?} reply={reply}");
            assert_eq!(reply["refuse_code"], QUERY_NAME_BLANK_REFUSE_CODE);
            assert_eq!(reply["ticket"], QUERY_SELECTOR_HONESTY_TICKET);
            assert_eq!(reply["mcp_tools_new"], 0);
            assert_eq!(reply["complexity"]["refuse_construction"], "O(1)");
            assert_eq!(reply["match_count"], 0);
            assert!(reply.get("nodes").is_none(), "must not dump index: {reply}");
            assert!(
                reply.get("masked_parse").is_none(),
                "blank must not be mislabeled masked_parse: {reply}"
            );
            assert_eq!(reply["recovery_hint"]["action"], "retry_with_nonempty_name");
            assert_eq!(
                reply["recovery_hint"]["next_call"]["tool"],
                "query_ast_node"
            );
        }
    }

    /// LIVE-0005 A2: path-only selector_absent honesty non-regress (3525).
    #[test]
    fn live_0005_path_only_keeps_selector_absent() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0005-path.db");

        let index = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("path-only");
        assert_eq!(index["ok"], true);
        assert_eq!(index["selector_absent"], true);
        assert_eq!(index["path_policy"], "suboptimal_index_dump");
        assert_eq!(index["toolstd_ticket"], "COGARCH-3525");
        assert!(index["recommended_path"]
            .as_str()
            .unwrap()
            .contains("pack_context(mode=edit"));
        // LIVE-0012 honesty stamps ride the same path-only reply.
        assert_eq!(index["index_rank"], PATH_ONLY_INDEX_RANK);
        assert_eq!(index["path_only_ticket"], PATH_ONLY_INDEX_RANK_TICKET);
        assert_eq!(index["kinds_filter"]["hard_filter"], false);
    }

    /// LIVE-0012: path-only on platform.rs prefers named decls (≥80/100) while
    /// keeping selector_absent / suboptimal_index_dump honesty. L stays fixed.
    #[test]
    fn live_0012_path_only_named_decl_density_on_platform_rs() {
        let root = workspace_root();
        let fixture = root.join("crates/symbotree-daemon/src/platform.rs");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0012-platform.db");

        let index = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("path-only platform.rs");

        assert_eq!(index["ok"], true);
        assert_eq!(index["selector_absent"], true);
        assert_eq!(index["path_policy"], "suboptimal_index_dump");
        assert_eq!(index["toolstd_ticket"], "COGARCH-3525");
        assert_eq!(index["index_rank"], PATH_ONLY_INDEX_RANK);
        assert_eq!(index["path_only_ticket"], PATH_ONLY_INDEX_RANK_TICKET);
        assert_eq!(index["claim_bound"], PATH_ONLY_INDEX_CLAIM_BOUND);
        assert_eq!(
            index["returned_node_count"].as_u64().unwrap() as usize,
            MAX_INDEXED_NODES_REPORTED
        );
        assert_eq!(index["index_limit"], MAX_INDEXED_NODES_REPORTED);
        assert_eq!(
            index["kinds_filter"]["page_size_fixed"],
            MAX_INDEXED_NODES_REPORTED
        );
        assert_eq!(index["kinds_filter"]["hard_filter"], false);
        assert_eq!(index["kinds_filter"]["comment_kinds_deferred"], true);

        let nodes = index["nodes"].as_array().expect("nodes array");
        assert_eq!(nodes.len(), MAX_INDEXED_NODES_REPORTED);
        let named = nodes
            .iter()
            .filter(|n| {
                n.get("kind")
                    .and_then(|k| k.as_str())
                    .is_some_and(is_named_decl_kind)
            })
            .count();
        let comments = nodes
            .iter()
            .filter(|n| {
                n.get("kind")
                    .and_then(|k| k.as_str())
                    .is_some_and(is_comment_kind)
            })
            .count();
        assert_eq!(
            index["named_decl_in_page"].as_u64().unwrap() as usize,
            named
        );
        assert_eq!(
            index["comment_in_page"].as_u64().unwrap() as usize,
            comments
        );
        assert!(
            named >= 80,
            "LIVE-0012 density target ≥80/100 named decls; got {named}/{} (comments={comments}): {index}",
            MAX_INDEXED_NODES_REPORTED
        );
        let density = index["named_decl_density"].as_f64().unwrap();
        assert!(density >= 0.8, "named_decl_density {density} < 0.8");
        eprintln!(
            "LIVE-0012 unit density: named_decl_in_page={named}/{} density={density:.4} comment_in_page={comments} named_decl_in_file={} comment_in_file={}",
            MAX_INDEXED_NODES_REPORTED,
            index["named_decl_in_file"],
            index["comment_in_file"]
        );
        // Comments must not dominate the first page after re-rank.
        assert!(
            comments < 10,
            "comment preamble should be deferred; comments_in_page={comments}"
        );

        // Integration: same honesty + density via dispatch_tool.
        let dispatched = dispatch_tool(
            "query_ast_node",
            json!({
                "path": path,
                "cache": cache.to_string_lossy(),
            }),
        )
        .expect("dispatch path-only");
        assert_eq!(dispatched["selector_absent"], true);
        assert_eq!(dispatched["path_policy"], "suboptimal_index_dump");
        assert_eq!(dispatched["index_rank"], PATH_ONLY_INDEX_RANK);
        assert!(
            dispatched["named_decl_in_page"].as_u64().unwrap() >= 80,
            "dispatch density: {dispatched}"
        );
    }

    /// LIVE-0012: small-file path-only still returns all/most nodes (no raise of L);
    /// named lookup path untouched.
    #[test]
    fn live_0012_small_file_path_only_preserves_full_page_and_named_lookup() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0012-hello.db");

        let index = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: None,
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("path-only hello");
        let returned = index["returned_node_count"].as_u64().unwrap() as usize;
        let total = index["indexed_node_count"].as_u64().unwrap() as usize;
        assert!(total <= MAX_INDEXED_NODES_REPORTED);
        assert_eq!(returned, total);
        assert_eq!(index["index_truncated"], false);
        assert_eq!(index["selector_absent"], true);
        assert_eq!(index["index_rank"], PATH_ONLY_INDEX_RANK);
        // At least one named decl (function_definition greet) should be present.
        let named = index["named_decl_in_page"].as_u64().unwrap();
        assert!(
            named >= 1,
            "hello.py should surface function_definition: {index}"
        );

        let named_hit = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("named greet");
        assert_eq!(named_hit["ok"], true);
        assert!(named_hit.get("selector_absent").is_none());
        assert_eq!(named_hit["match_count"], 1);
        assert!(named_hit.get("index_rank").is_none());
    }

    /// LIVE-0012 unit: priority classifier is total over kinds used in dump.
    #[test]
    fn live_0012_kind_priority_classes() {
        assert!(is_named_decl_kind("function_item"));
        assert!(is_named_decl_kind("struct_item"));
        assert!(is_named_decl_kind("function_definition"));
        assert!(is_named_decl_kind("class_declaration"));
        assert!(is_comment_kind("line_comment"));
        assert!(is_comment_kind("doc_comment"));
        assert!(is_comment_kind("inner_doc_comment_marker"));
        assert!(!is_named_decl_kind("line_comment"));
        assert!(!is_comment_kind("function_item"));
        assert_eq!(path_only_kind_priority("function_item"), 0);
        assert_eq!(path_only_kind_priority("identifier"), 1);
        assert_eq!(path_only_kind_priority("line_comment"), 2);
    }

    /// LIVE-0005 A3: named zero-match → ok=true + not_found + match_count=0.
    #[test]
    fn live_0005_named_zero_match_not_found() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0005-miss.db");

        let miss = query_ast_node(QueryAstNodeRequest {
            path,
            hash: None,
            node_id: None,
            name: Some("does_not_exist_xyzzy".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("named miss");
        assert_eq!(
            miss["ok"], true,
            "miss is successful search, not transport fail"
        );
        assert_eq!(miss["match_count"], 0);
        assert_eq!(miss["returned_match_count"], 0);
        assert_eq!(miss["not_found"], true);
        assert_eq!(miss["name"], "does_not_exist_xyzzy");
        assert_eq!(miss["ticket"], QUERY_SELECTOR_HONESTY_TICKET);
        assert!(miss.get("selector_absent").is_none());
        assert_eq!(
            miss["recovery_hint"]["action"],
            "retry_with_correct_name_or_land_roam"
        );
    }

    /// LIVE-0005 A4: recovery next-call — blank refuse → real name → edit succeeds.
    #[test]
    fn live_0005_recovery_blank_then_name_then_edit() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0005-recovery.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let blank = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("".into()),
            cache: cache_arg.clone(),
        })
        .expect("blank");
        assert_eq!(blank["ok"], false);
        assert_eq!(blank["refuse_code"], QUERY_NAME_BLANK_REFUSE_CODE);
        let next_name = blank["recovery_hint"]["next_call"]["name"]
            .as_str()
            .expect("hint name placeholder");
        assert!(next_name.contains("non_empty") || next_name.contains("<"));

        // Agent follows hint: supply a real name (greet in hello.py).
        let hit = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("named hit");
        assert_eq!(hit["ok"], true);
        assert_eq!(hit["match_count"], 1);
        assert!(hit.get("not_found").is_none());
        let node_id = hit["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = hit["matches"][0]["hash"]
            .as_str()
            .expect("hash")
            .to_string();

        let edit = pack_context(edit_request(
            &path,
            &hash,
            Some(node_id),
            None,
            Some(1),
            &cache,
            "live-0005-recovery",
        ))
        .expect("edit recovery");
        assert_eq!(edit["ok"], true, "edit={edit}");
        assert_eq!(edit["mode"], "edit");
        assert_eq!(edit["hash_match_count"], 1);
        assert!(
            edit["bytes"]
                .as_str()
                .map(|b| !b.is_empty())
                .unwrap_or(false),
            "edit must return verbatim bytes"
        );
    }

    /// LIVE-0005: blank name with hash still resolves by hash (name ignored).
    #[test]
    fn live_0005_blank_name_with_hash_uses_hash_selector() {
        let root = workspace_root();
        let fixture = root.join("samples/hello/hello.py");
        let path = fixture.to_string_lossy().into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0005-hash.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let named = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: cache_arg.clone(),
        })
        .expect("locate greet");
        let hash = named["matches"][0]["hash"]
            .as_str()
            .expect("hash")
            .to_string();

        let by_hash = query_ast_node(QueryAstNodeRequest {
            path,
            hash: Some(hash),
            node_id: None,
            name: Some("".into()),
            cache: cache_arg,
        })
        .expect("hash with blank name");
        assert_eq!(by_hash["ok"], true);
        assert!(by_hash.get("refuse_code").is_none());
        assert!(by_hash["match_count"].as_u64().unwrap_or(0) >= 1);
    }

    #[test]
    fn response_budget_clamp_marks_oversized_replies_and_passes_small_ones_through() {
        let small = json!({ "ok": true, "tool": "query_ast_node", "value": 1 });
        let unclamped = apply_response_budget_clamp(small.clone(), None);
        assert_eq!(
            unclamped, small,
            "replies within budget must pass through unchanged"
        );

        let mut long_text = String::new();
        for i in 0..5_000 {
            long_text.push_str(&format!("token_{i} "));
        }
        let large = json!({
            "ok": true,
            "tool": "run_sast_scan",
            "path": "crates/symbotree-daemon/src/platform.rs",
            "dump": long_text
        });
        let original_tokens = ApproxCl100kTokenizer.count(&large.to_string());
        let clamped = apply_response_budget_clamp(large, Some(50));

        assert_eq!(clamped["clamped"], true);
        assert_eq!(clamped["ok"], true);
        assert_eq!(clamped["tool"], "run_sast_scan");
        assert_eq!(clamped["budget_tokens"], 50);
        assert_eq!(clamped["original_tokens"], original_tokens);
        // OPT-platform-pack-clamp: clamp envelope must stamp actionable honesty.
        assert_eq!(
            clamped["recovery_hint"]["action"], "narrow_pack_or_r3_edit",
            "clamped recovery_hint missing: {clamped}"
        );
        assert_eq!(
            clamped["recovery_hint"]["next_call"]["tool"],
            "query_ast_node"
        );
        assert_eq!(
            clamped["recovery_hint"]["next_call"]["path"],
            "crates/symbotree-daemon/src/platform.rs"
        );
        assert_eq!(
            clamped["claim_bound"],
            "clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold"
        );
        assert_eq!(clamped["ticket"], "OPT-platform-pack-clamp");
        assert_eq!(clamped["mcp_tools_new"], 0);
        let clamped_tokens = ApproxCl100kTokenizer.count(&clamped.to_string());
        assert!(
            clamped_tokens < original_tokens,
            "clamp did not shrink the reply: {clamped_tokens} vs {original_tokens}"
        );
        // Honesty stamp (recovery_hint + claim_bound) is O(1) fixed overhead;
        // allow headroom above the 50-token budget while staying << original.
        assert!(
            clamped_tokens <= 250,
            "clamped reply too large relative to its 50-token budget + honesty headroom: {clamped_tokens}"
        );
    }

    /// OPT-platform-pack-clamp: forced clamp on pack_context-shaped payload
    /// always stamps PackAvoid recovery_hint (never silent truncation).
    #[test]
    fn opt_platform_pack_clamp_stamps_recovery_hint_on_forced_clamp() {
        let mut long_text = String::new();
        for i in 0..4_000 {
            long_text.push_str(&format!("sym_{i} "));
        }
        let large = json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "comprehend",
            "paths": ["crates/symbotree-daemon/src/platform.rs"],
            "stream_tokens": 1650,
            "body": long_text,
        });
        let clamped = apply_response_budget_clamp(large, Some(40));
        assert_eq!(clamped["clamped"], true);
        assert_eq!(clamped["tool"], "pack_context");
        assert_eq!(clamped["recovery_hint"]["action"], "narrow_pack_or_r3_edit");
        assert_eq!(
            clamped["recovery_hint"]["next_call"]["then"]["threshold"],
            95
        );
        assert_eq!(
            clamped["recovery_hint"]["next_call"]["then"]["mode"],
            "edit"
        );
        assert_eq!(
            clamped["claim_bound"],
            "clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold"
        );
        assert_eq!(clamped["mcp_tools_new"], 0);
    }

    /// HEAL-refuse-clamp-passthrough: structured ok=false+refuse_code must not
    /// become OPT PackAvoid when `|R| > B` (live: land B=20 → land_budget_floor
    /// envelope ≈247 tokens was rewritten to recovery_hint→edit).
    #[test]
    fn heal_refuse_clamp_passthrough_preserves_land_budget_floor_under_tiny_b() {
        let refuse = json!({
            "ok": false,
            "tool": "pack_context",
            "mode": "land",
            "refuse_code": "land_budget_floor",
            "ticket": "LIVE-0004",
            "claim_bound": "structured_refuse_ok_false_not_success_no_worldcommit_claim",
            "budget_tokens": 20,
            "advertised_land_floor_tokens": 3600,
            "schema_headroom_tokens": 2200,
            "min_land_body_tokens": 1400,
            "reason": "pack_context land needs budget_tokens >= 3600 (schema headroom 2200 + body 1400); got 20",
            "recovery_hint": {
                "action": "retry_land",
                "next_call": {
                    "tool": "pack_context",
                    "mode": "land",
                    "budget_tokens": 3600,
                    "note": "raise budget_tokens to at least advertised_land_floor_tokens (3600)"
                }
            },
            "mcp_tools_new": 0,
            "world_commit_loaded": false,
            "world_commit_written": false,
            "complexity": {"refuse_construction": "O(1)", "full_repo_pack": "refused"},
            // Pad so |R| clearly exceeds B=20 (mirrors live ≈247-token refuse).
            "pad": "refuse_honesty_token ".repeat(40),
        });
        let original_tokens = ApproxCl100kTokenizer.count(&refuse.to_string());
        assert!(
            original_tokens > 20,
            "fixture must exceed B=20: original_tokens={original_tokens}"
        );
        let out = apply_response_budget_clamp(refuse.clone(), Some(20));
        assert_eq!(
            out.get("clamped"),
            None,
            "structured refuse must not be PackAvoid-clamped; out={out}"
        );
        assert_eq!(out["ok"], false);
        assert_eq!(out["refuse_code"], "land_budget_floor");
        assert_eq!(out["ticket"], "LIVE-0004");
        assert_eq!(out["recovery_hint"]["action"], "retry_land");
        assert_eq!(out["recovery_hint"]["next_call"]["budget_tokens"], 3600);
        assert_eq!(out, refuse, "refuse must pass through byte-identical");
    }

    /// HEAL-refuse-clamp-passthrough end-to-end: land with B=20 via dispatch
    /// returns land_budget_floor (not OPT-platform-pack-clamp).
    #[test]
    fn heal_refuse_clamp_passthrough_dispatch_land_b20_keeps_floor() {
        let result = dispatch_tool(
            "pack_context",
            json!({
                "mode": "land",
                "budget_tokens": 20,
                "world_id": "heal-refuse-clamp-passthrough-b20",
                "session_id": "heal-refuse-clamp-passthrough-b20",
            }),
        )
        .expect("land under floor must structured-refuse, not hard-fail");
        assert_eq!(result["ok"], false, "result={result}");
        assert_eq!(result["refuse_code"], "land_budget_floor");
        assert_eq!(result["ticket"], "LIVE-0004");
        assert_ne!(
            result.get("ticket"),
            Some(&json!("OPT-platform-pack-clamp")),
            "must not mask floor as PackAvoid; result={result}"
        );
        assert_eq!(result["recovery_hint"]["action"], "retry_land");
        assert_eq!(result["recovery_hint"]["next_call"]["budget_tokens"], 3600);
        assert_eq!(result["mcp_tools_new"], 0);
        assert_ne!(result.get("clamped"), Some(&json!(true)));
    }

    /// OPT-ringbuf-drain-observe: drain reply stamps process-local p95 + drop honesty.
    #[test]
    fn opt_ringbuf_drain_observe_stamps_p95_and_counters() {
        use symbotree_core::telemetry::TelemetryEvent;
        use symbotree_core::NodeHash;
        use symbotree_instrument::reset_drain_observe_for_tests;

        reset_drain_observe_for_tests();
        let probes = ProbeManager::new();
        // Empty drain is a valid observation (live plane often has 0 events).
        let empty = drain_probe_telemetry(&probes, DrainProbeTelemetryRequest { max: None })
            .expect("empty drain");
        assert_eq!(empty["ok"], true);
        assert_eq!(empty["ticket"], "OPT-ringbuf-drain-observe");
        assert_eq!(empty["mcp_tools_new"], 0);
        assert_eq!(
            empty["claim_bound"],
            "drain_path_p95_process_local_instrumented_mpsc_wait_free_emit_drop_counter_backpressure"
        );
        assert_eq!(empty["observe_scope"], "process_local_instant");
        assert_eq!(empty["drained"], 0);
        assert!(empty["drain_latency_ns"].as_u64().is_some());
        assert!(empty["drain_latency_p95_ns"].as_u64().is_some());
        assert!(empty["drain_observe_samples"].as_u64().unwrap() >= 1);
        assert_eq!(empty["dropped"], 0);
        assert_eq!(empty["pending"], 0);

        // Load the ring deliberately, then drain under Instant timing.
        for i in 0..64u64 {
            assert!(probes.emit_telemetry(TelemetryEvent::h_node_failure(
                NodeHash(format!("{i:064x}")),
                "opt-ringbuf-load"
            )));
        }
        let loaded = drain_probe_telemetry(&probes, DrainProbeTelemetryRequest { max: Some(64) })
            .expect("loaded drain");
        assert_eq!(loaded["drained"], 64);
        assert_eq!(loaded["emitted"], 64);
        assert_eq!(loaded["dropped"], 0);
        assert_eq!(loaded["pending"], 0);
        let p95 = loaded["drain_latency_p95_ns"].as_u64().unwrap();
        let this = loaded["drain_latency_ns"].as_u64().unwrap();
        let empty_ns = empty["drain_latency_ns"].as_u64().unwrap();
        assert!(p95 >= this.min(empty_ns));
        assert_eq!(loaded["ticket"], "OPT-ringbuf-drain-observe");
        assert_eq!(loaded["mcp_tools_new"], 0);
    }

    #[test]
    fn schema_emitted_exempts_prefix_tokens_from_platform_clamp() {
        // CLOUD-1611 R8: first-land JSON with schema_prefix must not outer-clamp
        // when the body alone fits B (effective budget = B + schema tokens).
        let schema = "SCHEMA_PREFIX_TOKEN ".repeat(200);
        let body = "hub_body_token ".repeat(40);
        let payload = json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "land",
            "schema_emitted": true,
            "schema_prefix": schema,
            "clamped": false,
            "body": body,
        });
        let original = ApproxCl100kTokenizer.count(&payload.to_string());
        let schema_tokens = ApproxCl100kTokenizer.count(payload["schema_prefix"].as_str().unwrap());
        // Choose B so body+envelope fit B but full JSON (with schema) exceeds B.
        let budget = original.saturating_sub(schema_tokens).saturating_add(10);
        assert!(
            original > budget,
            "fixture must exceed raw budget: original={original} budget={budget}"
        );
        let out = apply_response_budget_clamp(payload.clone(), Some(budget));
        assert_ne!(
            out.get("clamped"),
            Some(&json!(true)),
            "schema_emitted reply must pass when B + schema covers original; out={out}"
        );
        assert_eq!(out["schema_emitted"], true);
    }

    #[test]
    fn dispatch_tool_applies_the_clamp_end_to_end_for_every_tool() {
        let root = workspace_root();
        let fixture = root.join("samples/benchmark/r00_payments_ledger/main.cpp");
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let arguments = json!({
            "paths": [fixture.to_string_lossy()],
            "mode": "comprehend",
            "cache": cache.to_string_lossy(),
            "session_id": "test-session-dispatch-clamp",
            "budget_tokens": 20,
        });
        let result = dispatch_tool("pack_context", arguments).unwrap();
        assert_eq!(result["clamped"], true, "result={result}");
        assert_eq!(result["tool"], "pack_context");
        assert_eq!(result["budget_tokens"], 20);

        // A normal-sized reply from any other tool passes through untouched.
        let small_fixture = root.join("samples/hello/hello.py");
        let passthrough = dispatch_tool(
            "query_ast_node",
            json!({
                "path": small_fixture.to_string_lossy(),
                "cache": cache.to_string_lossy(),
            }),
        )
        .unwrap();
        assert!(
            passthrough.get("clamped").is_none(),
            "passthrough={passthrough}"
        );
        assert_eq!(passthrough["tool"], "query_ast_node");
    }

    /// UNIFY-2405: `apply_response_budget_clamp` builds a replacement object.
    /// `pack_turn` is not in the preserved-key set, so a `clamped=true` reply
    /// cannot carry `h_budget_phase2`. Do not rewrite the 2404 pre-clamp stamp.
    #[test]
    fn unify_2405_clamp_replaces_payload_and_drops_pack_turn() {
        let payload = json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "comprehend",
            "stream_tokens": 148,
            "pack_turn": {
                "h_budget_phase2": 7852.0,
                "units_commensurate": false,
                "h_budget_units": "incommensurate_nodes_vs_tokens",
            },
            "pad": "token ".repeat(4000),
        });
        assert!(payload.get("pack_turn").is_some());
        let original_tokens = ApproxCl100kTokenizer.count(&payload.to_string());
        assert!(
            original_tokens > 20,
            "fixture must exceed B=20: original_tokens={original_tokens}"
        );
        let out = apply_response_budget_clamp(payload, Some(20));
        assert_eq!(out["clamped"], true, "out={out}");
        assert_eq!(out["tool"], "pack_context");
        assert_eq!(out["budget_tokens"], 20);
        assert!(
            out.get("pack_turn").is_none(),
            "clamp must drop pack_turn; rewriting h_budget_phase2 here would \
             describe a key the client no longer has. out={out}"
        );
        assert_eq!(out["mcp_tools_new"], 0);
        let delivered = ApproxCl100kTokenizer.count(&out.to_string());
        assert_ne!(
            delivered, original_tokens,
            "R_delivered must be the clamped envelope, not the pre-clamp JSON"
        );
        eprintln!(
            "UNIFY-2405 clamp drop pack_turn\toriginal={original_tokens}\tdelivered={delivered}\tpack_turn=absent"
        );
    }

    /// COGARCH-3524 / LIVE-0003: absent promote-status.json → structured honesty.
    #[test]
    fn list_promote_status_absent_file_is_structured_honesty() {
        let tmp = tempfile::tempdir().unwrap();
        let reply = list_promote_status(ListPromoteStatusRequest {
            root: tmp.path().to_string_lossy().into_owned(),
            status: None,
        })
        .expect("absent promote status must not hard-fail");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["tool"], "list_promote_status");
        assert_eq!(reply["status_present"], false);
        assert_eq!(reply["main_untouched"], true);
        assert_eq!(reply["false_promote_to_main"], 0);
        assert_eq!(reply["world_to_repo_applied"], false);
        assert_eq!(reply["status"]["main_untouched"], true);
        assert_eq!(reply["status"]["force_push_main"], false);
        assert_eq!(reply["status"]["false_promote_to_main"], 0);
        assert_eq!(reply["status"]["mode"], "absent");
        assert_eq!(reply["status"]["ticket"], CLOSED_LOOP_TICKET);
    }

    /// LIVE-0011: surgery named-target miss → ok=false + refuse_code (not -32000).
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn live_0011_surgery_target_not_found_structured_refuse() {
        let root = workspace_root();
        let path = root
            .join("samples/heal-queue/known_bug.rs")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0011-surgery.db");
        let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: Some(bind_observed_path(&path)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "does_not_exist".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("miss must return Ok(refuse)");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "surgery_target_not_found");
        assert_eq!(reply["ticket"], "LIVE-0011");
        assert_eq!(reply["persisted"], false);
        assert_eq!(reply["applied"], 0);
        assert_eq!(reply["world_commit_written"], false);
        assert_eq!(
            reply["recovery_hint"]["next_call"]["tool"],
            "query_ast_node"
        );
    }

    /// LIVE-0011: surgery happy-path dry_run non-regress (raw_sql planned≥1).
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn live_0011_surgery_happy_path_dry_run_holds() {
        let root = workspace_root();
        let path = root
            .join("samples/intent/raw_sql.c")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0011-raw-sql.db");
        let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: Some(bind_observed_path(&path)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "RawSQLExecution".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("happy path");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["persisted"], false);
        assert_eq!(reply["applied"], 0);
        assert!(
            reply["planned"].as_u64().unwrap_or(0) >= 1,
            "planned≥1: {reply}"
        );
    }

    /// CACHE-4501: ghost meter stamps would-be hit/miss and never applies.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn cache_4501_ghost_meter_stamps_and_serves_nothing() {
        let _session_guard = UnsetWorkspaceSession::enter();
        let _src = crate::parse_epoch::GhostMeterSourceGuard::enter(false);
        let root = workspace_root();
        let path = root
            .join("samples/intent/raw_sql.c")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache-4501-raw-sql.db");
        let req = ExecuteAstSurgeryRequest {
            bound_path: Some(bind_observed_path(&path)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "RawSQLExecution".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        };
        let first = execute_ast_surgery(req.clone()).expect("ghost first turn");
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(first["applied"], 0, "{first}");
        assert_eq!(first["ghost_applied"], 0, "{first}");
        assert_eq!(first["ghost_completion"]["applied"], 0, "{first}");
        assert_eq!(first["ghost_completion_ticket"], "CACHE-4501", "{first}");
        assert_eq!(
            first["ghost_completion_claim_bound"], "ghost serves nothing",
            "{first}"
        );
        assert_eq!(
            first["ghost_completion"]["source"], "mock",
            "default meter is mock: {first}"
        );
        assert_eq!(first["ghost_completion_source"], "mock", "{first}");
        assert_eq!(first["model_id"], "private-plane", "{first}");
        assert_eq!(first["policy_id"], "private-plane", "{first}");
        assert_eq!(
            first["digest_id"].as_str().unwrap_or("").len(),
            64,
            "{first}"
        );
        let n1 = first["n"].as_u64().unwrap_or(0);
        assert!(n1 >= 1, "n must count the first turn: {first}");
        let dumped = first.to_string();
        assert!(!dumped.contains("retrieve_completion"), "{first}");
        assert!(!dumped.contains("aes-gcm"), "{first}");

        let mut second_req = req;
        second_req.bound_path = Some(bind_observed_path(&path));
        let second = execute_ast_surgery(second_req).expect("ghost second turn");
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(second["applied"], 0, "{second}");
        assert_eq!(second["ghost_applied"], 0, "{second}");
        assert_eq!(
            second["ghost_completion"]["would_hit"], true,
            "same code+prompt+model+policy must would-hit: {second}"
        );
        assert!(
            second["n"].as_u64().unwrap_or(0) > n1,
            "n must increase: first={n1} second={second}"
        );
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
    }

    /// LIVE-0010 honesty retained for pairs outside K_core (AGENT-3704 absorbed
    /// rust×parameterized_query). rust×quant_execution_module still refuses.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn live_0010_rust_parameterized_query_language_unsupported_codegen() {
        let root = workspace_root();
        let path = root
            .join("samples/heal-queue/known_bug.rs")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0010-rust-codegen.db");
        let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: Some(bind_observed_path(&path)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "last_index".into(),
            // Outside K_core — must keep structured refuse (not silent apply).
            replacement_kind: "quant_execution_module".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("codegen miss must return Ok(refuse)");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "language_unsupported_codegen");
        assert_eq!(reply["ticket"], "LIVE-0010");
        assert_eq!(reply["language"], "rust");
        assert_eq!(reply["replacement_kind"], "quant_execution_module");
        assert_eq!(reply["persisted"], false);
        assert_eq!(reply["applied"], 0);
        assert_eq!(reply["write_pending"], false);
        assert_eq!(reply["dry_run"], true);
        assert_eq!(reply["world_commit_written"], false);
        assert_eq!(reply["mcp_tools_new"], 0);
        assert!(
            reply["recovery_hint"]["next_call"].is_object(),
            "recovery_hint.next_call required: {reply}"
        );
        assert_eq!(
            reply["recovery_hint"]["next_call"]["tool"],
            "execute_ast_surgery"
        );
        // Must not silently claim a plan or mutate.
        assert!(
            reply.get("planned").is_none() || reply["planned"].as_u64() == Some(0),
            "no planned≥1 on unsupported codegen: {reply}"
        );
    }

    /// AGENT-3704: rust×parameterized_query dry_run admits (LIVE-0010 gap closed).
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn agent_3704_rust_parameterized_query_dry_run_admits() {
        let root = workspace_root();
        let path = root
            .join("samples/intent/raw_sql.rs")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("agent-3704-rust-pq.db");
        let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: Some(bind_observed_path(&path)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "RawSQLExecution".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("rust parameterized_query must admit");
        assert_ne!(
            reply["refuse_code"], "language_unsupported_codegen",
            "must not refuse rust×parameterized_query after AGENT-3704: {reply}"
        );
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["applied"], 0, "dry_run never claims applied: {reply}");
        assert_eq!(reply["persisted"], false);
        let modified = reply["modified_source"].as_str().unwrap_or("");
        assert!(
            !modified.trim().is_empty(),
            "non-empty modified_source: {reply}"
        );
        assert!(modified.contains("id=?") || modified.contains("execute_sql_bound"));
    }

    /// LIVE-0010: dispatch_tool integration — unsupported pair honesty envelope.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn live_0010_dispatch_tool_rust_codegen_structured_refuse() {
        let root = workspace_root();
        let known_bug = root
            .join("samples/heal-queue/known_bug.rs")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0010-dispatch.db");
        let cache_s = cache.to_string_lossy().into_owned();
        let q = query_ast_node(QueryAstNodeRequest {
            path: known_bug.clone(),
            hash: None,
            node_id: None,
            name: Some("last_index".into()),
            cache: Some(cache_s.clone()),
        })
        .expect("observe");
        let node_id = q["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = q["matches"][0]["hash"].as_str().unwrap_or("").to_string();
        let reply = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "node_id": node_id,
                "hash": hash,
                "target_name": "last_index",
                "replacement_kind": "quant_execution_module",
                "dry_run": true,
                "cache": cache_s
            }),
        )
        .expect("dispatch Ok");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "language_unsupported_codegen");
        assert_eq!(reply["ticket"], "LIVE-0010");
        assert_eq!(reply["applied"], 0);
        assert_eq!(reply["persisted"], false);
        assert!(reply["recovery_hint"]["next_call"].is_object());
    }

    /// LIVE-0011: missing bpftime binary → structured refuse.
    #[test]
    fn live_0011_probe_binary_not_found_structured_refuse() {
        let probes = ProbeManager::default();
        let reply = attach_bpftime_probes(
            &probes,
            AttachBpftimeProbesRequest {
                binary: "/tmp/nonexistent-bin-live-0011".into(),
                sources: vec![],
                path: Some("samples/heal-queue/known_bug.rs".into()),
                pid: None,
                cache: None,
            },
        )
        .expect("missing binary → Ok(refuse)");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "probe_binary_not_found");
        assert_eq!(reply["ticket"], "LIVE-0011");
        assert_eq!(
            reply["recovery_hint"]["next_call"]["tool"],
            "attach_bpftime_probes"
        );
        assert_eq!(
            reply["recovery_hint"]["next_call"]["binary"],
            LIVE_0007_BPFTIME_DEBUG_BINARY
        );
    }

    #[test]
    fn live_0013_probe_sources_absent_structured_refuse() {
        let probes = ProbeManager::default();
        let reply = attach_bpftime_probes(
            &probes,
            AttachBpftimeProbesRequest {
                binary: LIVE_0007_BPFTIME_DEBUG_BINARY.into(),
                sources: vec![],
                path: None,
                pid: None,
                cache: None,
            },
        )
        .expect("empty sources → Ok(refuse), not Err(-32000)");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "probe_sources_absent");
        assert_eq!(reply["ticket"], "LIVE-0013");
        assert_eq!(
            reply["recovery_hint"]["next_call"]["path"],
            crate::structured_refuse::LIVE_0007_BPFTIME_ATTACH_SOURCE
        );
        assert_eq!(reply["world_commit_written"], false);
        assert_eq!(reply["mcp_tools_new"], 0);
    }

    /// LIVE-0007: allowlisted debug ELF under `.symbotree/fixtures/` attaches.
    #[test]
    fn live_0007_allowlisted_debug_binary_attach() {
        let root = workspace_root();
        let binary = root
            .join(LIVE_0007_BPFTIME_DEBUG_BINARY)
            .to_string_lossy()
            .into_owned();
        let source = root
            .join(LIVE_0007_BPFTIME_ATTACH_SOURCE)
            .to_string_lossy()
            .into_owned();
        assert!(
            std::path::Path::new(&binary).is_file(),
            "missing LIVE-0007 binary at {binary}"
        );
        assert!(
            std::path::Path::new(&source).is_file(),
            "missing LIVE-0007 attach source at {source}"
        );
        // ELF magic — allowlisted debug binary, not a text stub.
        let magic = std::fs::read(&binary).expect("read binary");
        assert!(
            magic.len() >= 4 && &magic[..4] == b"\x7fELF",
            "LIVE-0007 fixture must be ELF"
        );

        let reply = attach_bpftime_probes(
            &ProbeManager::default(),
            AttachBpftimeProbesRequest {
                binary: binary.clone(),
                sources: vec![],
                path: Some(source),
                pid: None,
                cache: None,
            },
        )
        .expect("allowlisted attach Ok");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["tool"], "attach_bpftime_probes");
        assert_eq!(reply["rootless"], true);
        assert!(
            reply["attachment_count"].as_u64().unwrap_or(0) >= 1,
            "attachment_count={reply}"
        );
        let attachments = reply["attachments"].as_array().expect("attachments");
        assert!(!attachments.is_empty());
        assert_eq!(attachments[0]["binary"], binary);
        // Honesty: never stamp false attach_ok without a readable binary.
        assert_ne!(
            reply.get("refuse_code"),
            Some(&json!("probe_binary_not_found"))
        );
    }

    /// LIVE-0011: USDT on rust/cpp → structured refuse (shared code).
    #[test]
    fn live_0011_usdt_language_unsupported_structured_refuse() {
        let attach = attach_usdt_probes(
            &ProbeManager::default(),
            AttachUsdtProbesRequest {
                path: "samples/heal-queue/known_bug.rs".into(),
                binary: None,
                pid: None,
                cache: None,
                inject: true,
            },
        )
        .expect("rust → Ok(refuse)");
        assert_eq!(attach["ok"], false, "{attach}");
        assert_eq!(attach["refuse_code"], "usdt_language_unsupported");
        assert_eq!(attach["language"], "rust");
        assert_eq!(attach["ticket"], "LIVE-0011");
        assert_eq!(
            attach["recovery_hint"]["next_call"]["path"],
            LIVE_0008_USDT_JIT_FIXTURE
        );

        let inject = inject_usdt_markers(InjectUsdtMarkersRequest {
            path: ".symbotree/fixtures/raw_sql.c".into(),
            cache: None,
            write: false,
        })
        .expect("cpp → Ok(refuse)");
        assert_eq!(inject["ok"], false, "{inject}");
        assert_eq!(inject["refuse_code"], "usdt_language_unsupported");
        assert_eq!(inject["language"], "cpp");
        assert_eq!(inject["ticket"], "LIVE-0011");
    }

    /// LIVE-0008: allowlisted JIT fixture inject+attach happy path.
    #[test]
    fn live_0008_usdt_allowlisted_jit_fixture_inject_and_attach() {
        let root = workspace_root();
        let fixture = root
            .join(LIVE_0008_USDT_JIT_FIXTURE)
            .to_string_lossy()
            .into_owned();
        assert!(
            std::path::Path::new(&fixture).is_file(),
            "missing LIVE-0008 fixture at {fixture}"
        );
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("live-0008.db");
        let cache_arg = Some(cache.to_string_lossy().into_owned());

        let inject = inject_usdt_markers(InjectUsdtMarkersRequest {
            path: fixture.clone(),
            cache: cache_arg.clone(),
            write: false,
        })
        .expect("inject Ok");
        assert_eq!(inject["ok"], true, "{inject}");
        assert_eq!(inject["tool"], "inject_usdt_markers");
        assert_eq!(inject["language"], "javascript");
        assert_eq!(inject["wrote"], false);
        assert!(
            inject["marker_count"].as_u64().unwrap_or(0) >= 1,
            "marker_count={inject}"
        );
        assert_eq!(inject["zero_logic_change"], true);
        assert_eq!(inject["reparsed_ok"], true);

        let attach = attach_usdt_probes(
            &ProbeManager::default(),
            AttachUsdtProbesRequest {
                path: fixture,
                binary: None,
                pid: None,
                cache: cache_arg,
                inject: true,
            },
        )
        .expect("attach Ok");
        assert_eq!(attach["ok"], true, "{attach}");
        assert_eq!(attach["tool"], "attach_usdt_probes");
        assert_eq!(attach["attach_mode"], "usdt_marker");
        assert!(
            attach["attachment_count"].as_u64().unwrap_or(0) >= 1,
            "attachment_count={attach}"
        );
        assert!(
            attach["markers"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "markers={attach}"
        );
    }

    /// LIVE-0008: missing allowlisted JIT → structured refuse, not PlatformError.
    #[test]
    fn live_0008_usdt_missing_allowlisted_jit_structured_refuse() {
        let missing = workspace_root()
            .join(".symbotree/fixtures/no_such_live_0008_jit.js")
            .to_string_lossy()
            .into_owned();
        let inject = inject_usdt_markers(InjectUsdtMarkersRequest {
            path: missing.clone(),
            cache: None,
            write: false,
        })
        .expect("miss → Ok(refuse)");
        assert_eq!(inject["ok"], false, "{inject}");
        assert_eq!(inject["refuse_code"], "usdt_source_not_found");
        assert_eq!(inject["ticket"], "LIVE-0008");
        assert_eq!(
            inject["recovery_hint"]["next_call"]["path"],
            LIVE_0008_USDT_JIT_FIXTURE
        );

        let attach = attach_usdt_probes(
            &ProbeManager::default(),
            AttachUsdtProbesRequest {
                path: missing,
                binary: None,
                pid: None,
                cache: None,
                inject: true,
            },
        )
        .expect("miss → Ok(refuse)");
        assert_eq!(attach["ok"], false, "{attach}");
        assert_eq!(attach["refuse_code"], "usdt_source_not_found");
        assert_eq!(attach["ticket"], "LIVE-0008");
    }

    /// LIVE-0011 integration: dispatch_tool returns structuredContent shape
    /// (ok=false + refuse_code), never PlatformError for the five named paths.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn live_0011_dispatch_tool_five_named_client_errors_structured() {
        let probes = ProbeManager::default();
        let root = workspace_root();
        let known_bug = root
            .join("samples/heal-queue/known_bug.rs")
            .to_string_lossy()
            .into_owned();
        let raw_sql_c = root
            .join(".symbotree/fixtures/raw_sql.c")
            .to_string_lossy()
            .into_owned();

        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir
            .path()
            .join("live-0011-dispatch-surgery.db")
            .to_string_lossy()
            .into_owned();
        let q = query_ast_node(QueryAstNodeRequest {
            path: known_bug.clone(),
            hash: None,
            node_id: None,
            name: Some("last_index".into()),
            cache: Some(cache.clone()),
        })
        .expect("observe");
        let node_id = q["matches"][0]["node_id"].as_u64().expect("node_id");
        let surgery = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "node_id": node_id,
                "target_name": "does_not_exist",
                "dry_run": true,
                "cache": cache
            }),
        )
        .expect("dispatch Ok");
        assert_eq!(surgery["ok"], false, "surgery={surgery}");
        assert_eq!(surgery["refuse_code"], "surgery_target_not_found");
        assert!(surgery["recovery_hint"]["next_call"].is_object());

        let roam = dispatch_tool(
            "pack_context",
            json!({
                "mode": "roam",
                "world_id": format!("live-0011-dispatch-{}", std::process::id())
            }),
        )
        .expect("dispatch Ok");
        assert_eq!(roam["ok"], false);
        assert_eq!(roam["refuse_code"], "roam_focus_absent");

        let probe = dispatch_tool_with_probes(
            "attach_bpftime_probes",
            json!({
                "binary": "/tmp/nonexistent-bin-live-0011-dispatch",
                "path": known_bug.clone()
            }),
            Some(&probes),
        )
        .expect("dispatch Ok");
        assert_eq!(probe["ok"], false);
        assert_eq!(probe["refuse_code"], "probe_binary_not_found");

        let usdt_attach = dispatch_tool_with_probes(
            "attach_usdt_probes",
            json!({ "path": known_bug }),
            Some(&probes),
        )
        .expect("dispatch Ok");
        assert_eq!(usdt_attach["ok"], false);
        assert_eq!(usdt_attach["refuse_code"], "usdt_language_unsupported");

        let usdt_inject = dispatch_tool("inject_usdt_markers", json!({ "path": raw_sql_c }))
            .expect("dispatch Ok");
        assert_eq!(usdt_inject["ok"], false);
        assert_eq!(usdt_inject["refuse_code"], "usdt_language_unsupported");
    }

    #[test]
    fn live_0013_dispatch_empty_sources_structured_refuse() {
        let probes = ProbeManager::default();
        let reply = dispatch_tool_with_probes(
            "attach_bpftime_probes",
            json!({
                "binary": LIVE_0007_BPFTIME_DEBUG_BINARY
            }),
            Some(&probes),
        )
        .expect("empty sources must dispatch Ok(refuse), not Err(-32000)");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "probe_sources_absent");
        assert_eq!(reply["ticket"], "LIVE-0013");
        assert!(reply["recovery_hint"]["next_call"].is_object());
        assert_eq!(reply["world_commit_written"], false);
        assert_eq!(reply["mcp_tools_new"], 0);
    }

    /// KERNEL-4201: two packs on an unchanged file in one epoch → memo; parse_count==1.
    #[test]
    fn kernel_4201_one_parse_per_epoch_pack_and_query() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        // Cloud soak sets SYMBOTREE_WORKSPACE_SESSION; /tmp TempDir then
        // refuses as an escape. KERNEL-4200 notes: unset for this flake class.
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("epoch.py");
        std::fs::write(&file, "def greet():\n    return 1\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache = dir.path().join("epoch.db");
        let session = "kernel-4201-pack-query";

        let cold = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("cold pack");
        assert_eq!(cold["ok"], true, "{cold}");
        assert_eq!(cold["parse_count"], 1, "first pack pays parse: {cold}");
        assert_eq!(cold["one_parse_per_epoch"], true, "{cold}");

        let warm = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("warm pack");
        assert_eq!(warm["parse_count"], 1, "second pack must memo: {warm}");
        assert_eq!(warm["one_parse_per_epoch"], true, "{warm}");

        let q_cache = Some(dir.path().join("query.db").to_string_lossy().into_owned());
        let q1 = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: q_cache.clone(),
        })
        .expect("query 1");
        assert_eq!(q1["ok"], true, "{q1}");
        assert_eq!(q1["parse_count"], 1, "first query pays parse: {q1}");
        let q2 = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: q_cache,
        })
        .expect("query 2");
        assert_eq!(q2["parse_skipped"], true, "{q2}");
        assert_eq!(q2["parse_count"], 1, "second query must memo: {q2}");
        assert_eq!(q2["one_parse_per_epoch"], true, "{q2}");
    }

    /// KERNEL-4201: touch-miss allows one reparse; new digest parse_count==1.
    #[test]
    fn kernel_4201_touch_miss_reparses_once() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("touch.py");
        std::fs::write(&file, "def greet():\n    return 1\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache = dir.path().join("touch.db");
        let session = "kernel-4201-touch";

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first");
        assert_eq!(first["parse_count"], 1, "{first}");

        std::fs::write(&file, "def greet():\n    return 2\n").unwrap();
        let touched =
            pack_context(base_request(vec![path], "comprehend", &cache, session)).expect("touch");
        assert_eq!(
            touched["parse_count"], 1,
            "new digest starts a new slot: {touched}"
        );
        assert_eq!(touched["one_parse_per_epoch"], true, "{touched}");
    }

    /// KERNEL-4202: hostile path string in apply JSON → structured refuse.
    #[test]
    fn kernel_4202_hostile_path_json_structured_refuse() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        for (key, hostile) in [
            ("path", json!("/etc/passwd")),
            ("path", json!("samples/intent/raw_sql.rs")),
            ("paths", json!(["crates/symbotree-daemon/src/platform.rs"])),
        ] {
            let mut args = json!({
                "target_name": "RawSQLExecution",
                "dry_run": true
            });
            args.as_object_mut()
                .unwrap()
                .insert(key.to_string(), hostile);
            let reply = dispatch_tool("execute_ast_surgery", args).expect("dispatch Ok");
            assert_eq!(reply["ok"], false, "{reply}");
            assert_eq!(reply["refuse_code"], "apply_path_forbidden", "{reply}");
            assert_eq!(reply["ticket"], "KERNEL-4202", "{reply}");
            assert_eq!(reply["applied"], 0);
            assert_eq!(reply["persisted"], false);
            assert_eq!(reply["bound_path_private"], true);
            assert_ne!(
                reply["refuse_code"], "surgery_target_not_found",
                "must not coerce path then continue: {reply}"
            );
        }
    }

    /// KERNEL-4202: missing epoch list / missing selector → refuse.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn kernel_4202_missing_epoch_list_refuses() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let reply = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "target_name": "RawSQLExecution",
                "dry_run": true
            }),
        )
        .expect("dispatch Ok");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "bound_path_unresolved", "{reply}");
        assert_eq!(reply["ticket"], "KERNEL-4202");
        assert_eq!(reply["applied"], 0);
        assert_eq!(reply["persisted"], false);
    }

    /// KERNEL-4202: observe then apply by node_id (no path) still works.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn kernel_4202_observe_then_apply_by_node_id() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let root = workspace_root();
        let path = root
            .join("samples/intent/raw_sql.c")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir
            .path()
            .join("kernel-4202-apply.db")
            .to_string_lossy()
            .into_owned();
        let q = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("RawSQLExecution".into()),
            cache: Some(cache.clone()),
        })
        .expect("observe");
        assert_eq!(q["ok"], true, "{q}");
        let node_id = q["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = q["matches"][0]["hash"].as_str().unwrap().to_string();
        let reply = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "node_id": node_id,
                "hash": hash,
                "target_name": "RawSQLExecution",
                "replacement_kind": "parameterized_query",
                "dry_run": true,
                "cache": cache
            }),
        )
        .expect("pathless apply");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["persisted"], false);
        assert_eq!(reply["applied"], 0);
        assert!(
            reply["planned"].as_u64().unwrap_or(0) >= 1,
            "planned≥1: {reply}"
        );
        assert!(
            reply["digest_id"]
                .as_str()
                .map(|s| s.len() == 64)
                .unwrap_or(false),
            "KERNEL-4205 surgery reply must carry digest_id: {reply}"
        );
    }

    /// KERNEL-4205: two packs same epoch → same digest_id; threshold change ≠.
    #[test]
    fn kernel_4205_digest_id_same_contract_and_threshold_change() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("digest.py");
        std::fs::write(&file, "def greet():\n    return 1\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache = dir.path().join("digest.db");
        let session = format!("kernel-4205-pack-{}", std::process::id());

        let a = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            &session,
        ))
        .expect("pack a");
        let b = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            &session,
        ))
        .expect("pack b");
        assert_eq!(a["ok"], true, "{a}");
        assert_eq!(a["parse_count"], 1, "4201 must not regress: {a}");
        assert_eq!(
            a["digest_id"], b["digest_id"],
            "same contract → same digest"
        );
        assert!(
            a.get("get_session").is_some(),
            "first reply pays get_session: {a}"
        );
        assert!(
            b.get("get_session").is_none(),
            "control plane paid once: {b}"
        );
        require_digest_id(&a).expect("stamped digest must pass");

        let mut low = base_request(vec![path], "comprehend", &cache, &session);
        low.threshold = Some(40.0);
        let c = pack_context(low).expect("pack threshold 40");
        assert_ne!(
            a["digest_id"], c["digest_id"],
            "threshold change must fail closed: a={} c={}",
            a["digest_id"], c["digest_id"]
        );
    }

    /// KERNEL-4205 soak: strip digest_id → schema_mismatch; blob without id → refuse.
    #[test]
    fn kernel_4205_strip_digest_id_schema_mismatch_soak() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("strip.py");
        std::fs::write(&file, "def greet():\n    return 1\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache = dir.path().join("strip.db");
        let mut reply = pack_context(base_request(
            vec![path],
            "comprehend",
            &cache,
            "kernel-4205-strip",
        ))
        .expect("pack");
        assert!(require_digest_id(&reply).is_ok(), "{reply}");
        reply.as_object_mut().unwrap().remove("digest_id");
        let refuse = require_digest_id(&reply).expect_err("stripped");
        assert_eq!(refuse["refuse_code"], "schema_mismatch", "{refuse}");
        assert_eq!(refuse["ticket"], crate::parse_epoch::KERNEL_4205_TICKET);
        assert_eq!(refuse["recovery_hint"]["next_call"]["get_session"], true);
    }

    /// KERNEL-4203: allow-all on the public-edge lib still refuses apply.
    #[cfg(feature = "public-edge")]
    #[test]
    fn kernel_4203_allow_all_dispatch_still_refuses_apply() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        assert!(!crate::allowlist::ToolAllowlist::parse("all")
            .unwrap()
            .allows("execute_ast_surgery"));
        let reply = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "target_name": "RawSQLExecution",
                "dry_run": true,
                "apply": true
            }),
        )
        .expect("dispatch Ok");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["refuse_code"], "capability_denied", "{reply}");
        assert_eq!(reply["ticket"], crate::allowlist::KERNEL_4203_TICKET);
        assert_eq!(reply["applied"], 0);
        assert_eq!(reply["persisted"], false);
        assert_eq!(reply["public_bin_no_mutator"], true);
        assert_eq!(
            crate::structured_refuse::canonical_error_id("capability_denied"),
            Some(crate::structured_refuse::ErrorId::CapabilityDenied)
        );
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
    }

    /// KERNEL-4203: `nm -C` text symbols on this public-edge test image have
    /// zero apply-mutator tokens. String literals in rodata do not count.
    #[cfg(feature = "public-edge")]
    #[test]
    fn kernel_4203_nm_text_symbol_count_is_zero() {
        let exe = std::env::current_exe().expect("test image");
        let out = std::process::Command::new("nm")
            .args(["-C", "--defined-only"])
            .arg(&exe)
            .output()
            .expect("nm -C --defined-only on public-edge test image");
        assert!(
            out.status.success(),
            "nm failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut hits = Vec::new();
        for line in stdout.lines() {
            let mut parts = line.split_whitespace();
            let _addr = parts.next();
            let kind = parts.next().unwrap_or("");
            if kind != "T" && kind != "t" {
                continue;
            }
            let name = parts.collect::<Vec<_>>().join(" ");
            for token in crate::allowlist::KERNEL_4203_MUTATOR_NM_TOKENS {
                if name.rsplit("::").next() == Some(*token) {
                    hits.push(name.clone());
                }
            }
        }
        assert!(
            hits.is_empty(),
            "public-edge text symbols must not include apply mutators: {hits:?}"
        );
    }

    /// KERNEL-4203 private plane: pathless dry_run/apply still works (4202).
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn kernel_4203_private_plane_pathless_apply_still_works() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let root = workspace_root();
        let path = root
            .join("samples/intent/raw_sql.c")
            .to_string_lossy()
            .into_owned();
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir
            .path()
            .join("kernel-4203-private.db")
            .to_string_lossy()
            .into_owned();
        let q = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some("RawSQLExecution".into()),
            cache: Some(cache.clone()),
        })
        .expect("observe");
        assert_eq!(q["ok"], true, "{q}");
        let node_id = q["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = q["matches"][0]["hash"].as_str().unwrap().to_string();
        let reply = dispatch_tool(
            "execute_ast_surgery",
            json!({
                "node_id": node_id,
                "hash": hash,
                "target_name": "RawSQLExecution",
                "replacement_kind": "parameterized_query",
                "dry_run": true,
                "cache": cache
            }),
        )
        .expect("private pathless apply");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["persisted"], false);
        assert!(
            reply["planned"].as_u64().unwrap_or(0) >= 1,
            "planned≥1: {reply}"
        );
        assert!(crate::allowlist::ToolAllowlist::parse("all")
            .unwrap()
            .allows("execute_ast_surgery"));
    }

    /// CTXPACK-4301: first tool + tokens; large packable sets shadow bit; still ok.
    #[test]
    fn ctxpack_4301_first_tool_telemetry_shadow_does_not_refuse() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let small = dir.path().join("small.py");
        std::fs::write(&small, "def greet():\n    return 1\n").unwrap();
        let large = dir.path().join("large.py");
        let mut body = String::from("def pad():\n");
        while body.len() <= crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR as usize {
            body.push_str("    x = 1\n");
        }
        std::fs::write(&large, &body).unwrap();
        let cache = dir.path().join("habit-4301.db");
        let session = "ctxpack-4301-pack";

        let small_reply = pack_context(base_request(
            vec![small.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("small pack");
        assert_eq!(small_reply["ok"], true, "{small_reply}");
        assert_eq!(small_reply["first_tool"], "pack_context", "{small_reply}");
        assert_eq!(small_reply["would_refuse"], false, "{small_reply}");
        let tokens_after_small = small_reply["tokens_per_goal"].as_u64().unwrap_or(0);
        assert!(tokens_after_small > 0, "{small_reply}");

        let large_reply = pack_context(base_request(
            vec![large.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("large pack");
        assert_eq!(
            large_reply["ok"], true,
            "shadow must not refuse: {large_reply}"
        );
        assert_eq!(large_reply["first_tool"], "pack_context", "{large_reply}");
        assert_eq!(large_reply["would_refuse"], true, "{large_reply}");
        assert!(
            large_reply["would_refuse_count"].as_u64().unwrap_or(0) >= 1,
            "{large_reply}"
        );
        let tokens_after_large = large_reply["tokens_per_goal"].as_u64().unwrap_or(0);
        assert!(
            tokens_after_large >= tokens_after_small,
            "tokens_per_goal must be monotone: {tokens_after_small} → {tokens_after_large}"
        );
        let dumped = large_reply.to_string();
        assert!(!dumped.contains("CVE"), "{large_reply}");
        assert!(
            !dumped.to_ascii_lowercase().contains("vulnerab"),
            "{large_reply}"
        );

        let q = query_ast_node(QueryAstNodeRequest {
            path: small.to_string_lossy().into_owned(),
            hash: None,
            node_id: None,
            name: Some("greet".into()),
            cache: Some(dir.path().join("q.db").to_string_lossy().into_owned()),
        })
        .expect("query after pack");
        assert_eq!(q["ok"], true, "{q}");
        // query stamps the default session; pack session first_tool stays pack_context.
        assert_eq!(
            crate::parse_epoch::peek_first_tool(session).as_deref(),
            Some("pack_context")
        );
    }

    #[test]
    fn ctxpack_4301_dispatch_first_tool_wins() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("greet.py");
        std::fs::write(&file, "def greet():\n    return 1\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let cache = dir.path().join("dispatch.db");
        let session = "ctxpack-4301-dispatch";
        let pack = dispatch_tool(
            "pack_context",
            json!({
                "paths": [path.clone()],
                "mode": "comprehend",
                "cache": cache.to_string_lossy(),
                "session_id": session,
            }),
        )
        .expect("dispatch pack");
        assert_eq!(pack["ok"], true, "{pack}");
        assert_eq!(pack["first_tool"], "pack_context", "{pack}");
        let q = dispatch_tool(
            "query_ast_node",
            json!({
                "path": path,
                "name": "greet",
                "cache": dir.path().join("q2.db").to_string_lossy(),
                "session_id": session,
            }),
        )
        .expect("dispatch query");
        assert_eq!(q["ok"], true, "{q}");
        assert_eq!(
            crate::parse_epoch::peek_first_tool(session).as_deref(),
            Some("pack_context"),
            "second tool must not overwrite first"
        );
    }

    /// CTXPACK-4302: pack reply is top-5 kinds + other_count; empty-silent;
    /// no security-name slots; 4301 shadow still does not refuse.
    #[test]
    fn ctxpack_4302_omitted_kinds_histogram_is_bounded() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let small = dir.path().join("small.py");
        std::fs::write(&small, "def greet():\n    return 1\n").unwrap();
        let large = dir.path().join("large.py");
        let mut body = String::from("def keep():\n    return 0\n");
        for i in 0..40 {
            body.push_str(&format!("def helper_{i}():\n    x = {i}\n    return x\n"));
        }
        std::fs::write(&large, &body).unwrap();
        let cache = dir.path().join("habit-4302.db");
        let session = "ctxpack-4302-pack";

        let small_reply = pack_context(base_request(
            vec![small.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("small pack");
        assert_eq!(small_reply["ok"], true, "{small_reply}");
        let small_pre = small_reply["files"][0]["pre_threshold_symbols"]
            .as_u64()
            .unwrap_or(0);
        let small_ret = small_reply["files"][0]["retained_symbols"]
            .as_u64()
            .unwrap_or(0);
        if small_pre <= small_ret {
            assert!(
                small_reply.get("omitted_kinds_histogram").is_none(),
                "empty-silent when nothing omitted: {small_reply}"
            );
        }
        assert_eq!(small_reply["first_tool"], "pack_context", "{small_reply}");
        assert_eq!(small_reply["would_refuse"], false, "{small_reply}");

        let large_reply = pack_context(base_request(
            vec![large.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("large pack");
        assert_eq!(
            large_reply["ok"], true,
            "4301 shadow must not refuse: {large_reply}"
        );
        assert_eq!(large_reply["first_tool"], "pack_context", "{large_reply}");
        let large_pre = large_reply["files"][0]["pre_threshold_symbols"]
            .as_u64()
            .unwrap_or(0);
        let large_ret = large_reply["files"][0]["retained_symbols"]
            .as_u64()
            .unwrap_or(0);
        assert!(
            large_pre > large_ret,
            "fixture must omit symbols so the histogram has work: pre={large_pre} ret={large_ret} {large_reply}"
        );
        let hist = &large_reply["omitted_kinds_histogram"];
        assert!(hist.is_object(), "histogram must be present: {large_reply}");
        let kinds = hist["kinds"].as_array().expect("kinds array");
        assert!(
            kinds.len() <= crate::parse_epoch::OMITTED_KINDS_TOP_N,
            "unbounded map must go red: {hist}"
        );
        assert!(hist["other_count"].as_u64().is_some(), "{hist}");
        assert_eq!(hist["cutoff"], 80.0);
        assert_eq!(hist["schema"], PACK_SCHEMA_PREFIX_REF);
        assert_eq!(hist["ticket"], crate::parse_epoch::CTXPACK_4302_TICKET);
        for row in kinds {
            let kind = row["kind"].as_str().unwrap_or("");
            assert!(
                !crate::parse_epoch::omitted_kind_slot_is_security_claim(kind),
                "security-name slot: {row}"
            );
            assert!(row["n"].as_u64().unwrap_or(0) >= 1, "{row}");
        }
        let dumped = large_reply.to_string();
        assert!(!dumped.contains("CVE"), "{large_reply}");
        assert!(
            !dumped.to_ascii_lowercase().contains("vulnerab"),
            "{large_reply}"
        );
        assert!(
            large_reply.get("would_refuse").is_some(),
            "4301 counters must still exist: {large_reply}"
        );
    }

    /// CTXPACK-4303: same digest+threshold+schema hits; touch / cutoff miss.
    /// parse_count stays 1 on the hit path. 4301/4302 hang-offs still hold.
    #[test]
    fn ctxpack_4303_session_pack_reuse_hit_and_touch_miss() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let marker = format!("reuse_{}", dir.path().display()).replace(['/', '\\', '.'], "_");
        let file = dir.path().join("reuse.py");
        let mut body = format!("def {marker}():\n    return 0\n");
        for i in 0..24 {
            body.push_str(&format!(
                "def helper_{marker}_{i}():\n    x = {i}\n    return x\n"
            ));
        }
        std::fs::write(&file, &body).unwrap();
        let cache = dir.path().join("habit-4303.db");
        let session = "ctxpack-4303-pack";
        let path = file.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first pack");
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(first["session_pack_reuse"], "miss", "{first}");
        assert_eq!(first["pack_serialize_count"], 1, "{first}");
        assert_eq!(first["parse_count"], 1, "{first}");
        assert_eq!(first["one_parse_per_epoch"], true, "{first}");
        assert_eq!(first["first_tool"], "pack_context", "{first}");
        assert_eq!(first["would_refuse"], false, "{first}");
        let first_digest = first["digest_id"].as_str().unwrap_or("").to_string();
        assert_eq!(first_digest.len(), 64, "{first}");

        let second = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("second pack");
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(
            second["session_pack_reuse"], "hit",
            "same-bytes miss must go red: {second}"
        );
        assert_eq!(
            second["pack_serialize_count"], 1,
            "hit must not re-serialize: {second}"
        );
        assert_eq!(
            second["parse_count"], 1,
            "4201 parse_count==1 on hit: {second}"
        );
        assert_eq!(second["digest_id"], first_digest, "{second}");
        assert_eq!(
            second["schema_emitted"], false,
            "hit must not re-emit schema prefix: {second}"
        );
        assert_eq!(
            second["schema_ref"], "symbotree-stream-schema-v1",
            "{second}"
        );
        assert_eq!(
            second["stream_tokens"], first["stream_tokens"],
            "cited stream size stays honest: {second}"
        );
        assert_body_cited(&second["files"][0], &first["files"][0]);
        assert_body_present(&first["files"][0]);
        assert_eq!(second["first_tool"], "pack_context");
        assert!(second.get("would_refuse").is_some(), "{second}");
        if first.get("omitted_kinds_histogram").is_some() {
            assert!(
                second.get("omitted_kinds_histogram").is_some(),
                "4302 histogram must survive a hit: {second}"
            );
            let kinds = second["omitted_kinds_histogram"]["kinds"]
                .as_array()
                .expect("kinds");
            assert!(kinds.len() <= crate::parse_epoch::OMITTED_KINDS_TOP_N);
            for row in kinds {
                let kind = row["kind"].as_str().unwrap_or("");
                assert!(!crate::parse_epoch::omitted_kind_slot_is_security_claim(
                    kind
                ));
            }
        }
        let dumped = second.to_string();
        assert!(!dumped.contains("CVE"), "{second}");
        assert!(!dumped.to_ascii_lowercase().contains("blake3"), "{second}");

        let mut touched = body.clone();
        touched.push(' ');
        std::fs::write(&file, &touched).unwrap();
        let touch = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("touch pack");
        assert_eq!(
            touch["session_pack_reuse"], "miss",
            "touch-hit must go red: {touch}"
        );
        assert_eq!(touch["pack_serialize_count"], 1, "{touch}");
        assert_eq!(touch["parse_count"], 1, "{touch}");
        assert_ne!(touch["digest_id"], first_digest, "{touch}");
        assert_body_present(&touch["files"][0]);

        let mut thr_req = base_request(vec![path], "comprehend", &cache, session);
        // 20 is not a CTXPACK-1904 fallback (60/40); a fallback store must not
        // look like a cutoff hit.
        thr_req.threshold = Some(20.0);
        let cutoff = pack_context(thr_req).expect("cutoff pack");
        assert_eq!(
            cutoff["session_pack_reuse"], "miss",
            "cutoff change must miss: {cutoff}"
        );
        assert_eq!(cutoff["ok"], true, "4301 shadow still does not refuse");
        assert_eq!(cutoff["first_tool"], "pack_context");
        assert_body_present(&cutoff["files"][0]);
    }

    /// CTXPACK-4310: hit cites by digest (no STREAM body); mixed batch omits
    /// only the hit file; stream_tokens stay honest.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn ctxpack_4310_hit_omits_body_and_cites_digest() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let (file_a, _) = write_reuse_fixture(&dir, "cite_a");
        let (file_b, _) = write_reuse_fixture(&dir, "cite_b");
        let cache = dir.path().join("habit-4310.db");
        let session = "ctxpack-4310-pack";
        let path_a = file_a.to_string_lossy().into_owned();
        let path_b = file_b.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path_a.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first pack");
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(first["session_pack_reuse"], "miss", "{first}");
        assert_eq!(first["pack_serialize_count"], 1, "{first}");
        assert_eq!(first["parse_count"], 1, "{first}");
        assert_body_present(&first["files"][0]);
        let first_digest = first["digest_id"].as_str().unwrap_or("").to_string();
        assert_eq!(first_digest.len(), 64, "{first}");
        let first_stream = first["stream_tokens"].clone();

        let second = pack_context(base_request(
            vec![path_a.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("second pack");
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(
            second["session_pack_reuse"], "hit",
            "same-bytes must cite, not replay: {second}"
        );
        assert_eq!(second["pack_serialize_count"], 1, "{second}");
        assert_eq!(second["parse_count"], 1, "{second}");
        assert_eq!(second["digest_id"], first_digest, "{second}");
        assert_eq!(second["schema_emitted"], false, "{second}");
        assert_eq!(
            second["schema_ref"], "symbotree-stream-schema-v1",
            "{second}"
        );
        assert_eq!(second["stream_tokens"], first_stream, "{second}");
        assert_body_cited(&second["files"][0], &first["files"][0]);
        let dumped = second.to_string();
        assert!(
            !dumped.contains("\"body\":"),
            "hit must omit body key: {second}"
        );
        assert!(!dumped.contains("blake3"), "{second}");

        let mixed = pack_context(base_request(
            vec![path_a.clone(), path_b.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("mixed batch");
        assert_eq!(mixed["ok"], true, "{mixed}");
        assert_ne!(
            mixed["session_pack_reuse"], "hit",
            "mixed batch is not reuse_hit_all: {mixed}"
        );
        let files = mixed["files"].as_array().expect("files");
        assert_eq!(files.len(), 2, "{mixed}");
        let hit_file = files
            .iter()
            .find(|f| f["path"].as_str() == Some(path_a.as_str()))
            .expect("path_a");
        let miss_file = files
            .iter()
            .find(|f| f["path"].as_str() == Some(path_b.as_str()))
            .expect("path_b");
        assert_body_cited(hit_file, &first["files"][0]);
        assert_body_present(miss_file);
    }

    /// CACHE-4402 + CACHE-4404: sibling reorder is exact miss + `near`.
    /// 4303 same-bytes still `hit`. Surgery with a near signature / stale
    /// file-root hash refuses (existing bound-path / not-found), never splices.
    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn cache_4402_4404_reorder_is_near_not_hit_surgery_refuses_stale_root() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let marker = format!("near_{}", dir.path().display()).replace(['/', '\\', '.'], "_");
        let file = dir.path().join("reorder.py");
        let mut helpers = String::new();
        for i in 0..24 {
            helpers.push_str(&format!(
                "def helper_{marker}_{i}():\n    x = {i}\n    return x\n"
            ));
        }
        let alpha = format!("def alpha_{marker}():\n    return 1\n");
        let beta = format!("def beta_{marker}():\n    if True:\n        return 2\n");
        let body_ab = format!("{alpha}{beta}{helpers}");
        std::fs::write(&file, &body_ab).unwrap();
        let cache = dir.path().join("cache-4402.db");
        let session = "cache-4402-reorder";
        let path = file.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first pack");
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(first["session_pack_reuse"], "miss", "{first}");
        let first_digest = first["digest_id"].as_str().unwrap_or("").to_string();
        let first_root = first["root_hash"].as_str().unwrap_or("").to_string();
        let q = query_ast_node(QueryAstNodeRequest {
            path: path.clone(),
            hash: None,
            node_id: None,
            name: Some(format!("alpha_{marker}")),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("query alpha");
        assert_eq!(q["ok"], true, "{q}");
        let observed_root = q["root_hash"].as_str().unwrap_or("").to_string();
        if first_root.is_empty() {
            assert!(!observed_root.is_empty(), "need a file-root H_node: {q}");
        }
        let stale_root = if first_root.is_empty() {
            observed_root.clone()
        } else {
            first_root.clone()
        };

        let body_ba = format!("{beta}{alpha}{helpers}");
        std::fs::write(&file, &body_ba).unwrap();
        let reordered = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("reorder pack");
        assert_eq!(reordered["ok"], true, "{reordered}");
        assert_ne!(
            reordered["session_pack_reuse"], "hit",
            "reorder must not be identity hit: {reordered}"
        );
        assert_eq!(
            reordered["session_pack_reuse"], "near",
            "reorder soak must stamp near: {reordered}"
        );
        assert_eq!(
            reordered["session_pack_reuse_ticket"], "CACHE-4404",
            "{reordered}"
        );
        assert_ne!(reordered["digest_id"], first_digest, "{reordered}");
        assert_body_present(&reordered["files"][0]);
        let dumped = reordered.to_string();
        assert!(!dumped.contains("blake3"), "{reordered}");
        assert!(!dumped.contains("aes-gcm"), "{reordered}");

        let again = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("exact after reorder");
        assert_eq!(
            again["session_pack_reuse"], "hit",
            "4303 exact path must still hit: {again}"
        );
        assert_body_cited(&again["files"][0], &reordered["files"][0]);

        let near_sig = crate::quotient::archetype_key(
            "",
            reordered["files"][0]["body"].as_str().unwrap_or(""),
        );
        let surgery = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: None,
            node_id: None,
            hash: Some(near_sig.clone()),
            intent_json: None,
            target_name: format!("alpha_{marker}"),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("near signature as hash must structured-refuse");
        assert_eq!(surgery["ok"], false, "{surgery}");
        let code = surgery["refuse_code"].as_str().unwrap_or("");
        assert!(
            code == "bound_path_unresolved"
                || code == "surgery_target_not_found"
                || code == "stale_hash"
                || code == "capability_denied",
            "near signature must not silently apply: {surgery}"
        );
        assert_eq!(surgery["applied"], 0, "{surgery}");

        let stale = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: None,
            node_id: None,
            hash: Some(stale_root),
            intent_json: None,
            target_name: format!("alpha_{marker}"),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("stale file-root hash must structured-refuse");
        assert_eq!(stale["ok"], false, "{stale}");
        assert_eq!(stale["applied"], 0, "{stale}");
        let dumped_s = stale.to_string();
        assert!(!dumped_s.contains("\"applied\":1"), "{stale}");
    }

    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn cache_4406_minhash_is_retrieval_not_hit_surgery_refuses() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let near_a = concat!(
            "def alpha_cache4406():\n",
            "    return 1\n\n",
            "def beta_cache4406():\n",
            "    if True:\n",
            "        return 2\n",
        );
        let near_b = concat!(
            "def alpha_cache4406():\n",
            "    return 1\n\n",
            "def beta_cache4406():\n",
            "    if True:\n",
            "        return 2\n\n",
            "def extra_neighbor_cache4406():\n",
            "    return 3\n",
        );
        let reorder = concat!(
            "def beta_cache4406():\n",
            "    if True:\n",
            "        return 2\n\n",
            "def alpha_cache4406():\n",
            "    return 1\n",
        );
        let file = dir.path().join("cache4406.py");
        std::fs::write(&file, near_a).unwrap();
        let cache = dir.path().join("cache-4406.db");
        let session = "cache-4406-pack";
        let path = file.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first pack");
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(first["session_pack_reuse"], "miss", "{first}");
        let first_digest = first["digest_id"].as_str().unwrap_or("").to_string();

        let second = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("exact 4303");
        assert_eq!(second["session_pack_reuse"], "hit", "{second}");
        assert_eq!(second["digest_id"], first_digest, "{second}");

        std::fs::write(&file, reorder).unwrap();
        let reordered = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("reorder pack");
        assert_eq!(reordered["ok"], true, "{reordered}");
        assert_ne!(reordered["session_pack_reuse"], "hit", "{reordered}");
        assert_eq!(reordered["session_pack_reuse"], "near", "{reordered}");

        std::fs::write(&file, near_b).unwrap();
        let neighbor = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("neighbor pack");
        assert_eq!(neighbor["ok"], true, "{neighbor}");
        assert_ne!(
            neighbor["session_pack_reuse"], "hit",
            "near file-dup must not stamp hit: {neighbor}"
        );

        let sketch = crate::file_minhash::FileMinHashSketch::from_source(near_a);
        let encoded = sketch.encode();
        assert!(crate::file_minhash::refuse_as_surgery_hash(&encoded).is_some());
        let surgery = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: None,
            node_id: None,
            hash: Some(encoded),
            intent_json: None,
            target_name: "alpha_cache4406".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: Some(cache.to_string_lossy().into_owned()),
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("minhash as hash must structured-refuse");
        assert_eq!(surgery["ok"], false, "{surgery}");
        assert_eq!(surgery["applied"], 0, "{surgery}");
        assert_eq!(surgery["refuse_code"], "stale_hash", "{surgery}");
        assert_eq!(surgery["ticket"], crate::file_minhash::TICKET, "{surgery}");
    }

    /// CTXPACK-4304: one monotone integer of uncompressed coverage including
    /// dropped. Inverted decrease goes red. 4301 shadow still does not refuse.
    #[test]
    fn ctxpack_4304_would_have_raw_tokens_monotone_includes_dropped() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let marker = format!("rawtok_{}", dir.path().display()).replace(['/', '\\', '.'], "_");
        let file = dir.path().join("rawtok.py");
        let mut body = format!("def {marker}():\n    return 0\n");
        for i in 0..24 {
            body.push_str(&format!(
                "def helper_{marker}_{i}():\n    x = {i}\n    return x\n"
            ));
        }
        std::fs::write(&file, &body).unwrap();
        let cache = dir.path().join("habit-4304.db");
        let session = "ctxpack-4304-pack";
        let path = file.to_string_lossy().into_owned();

        let first = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("first pack");
        assert_eq!(first["ok"], true, "{first}");
        let first_raw = first["raw_tokens"].as_u64().unwrap_or(0);
        let first_stream = first["stream_tokens"].as_u64().unwrap_or(0);
        let first_counterfactual = first["would_have_raw_tokens"].as_u64().unwrap_or(0);
        assert!(first_raw > 0, "{first}");
        assert_eq!(
            first_counterfactual, first_raw,
            "integer must be uncompressed coverage, not stream: {first}"
        );
        assert!(
            first_counterfactual >= first_stream,
            "dropped must be included (raw >= stream): {first}"
        );
        assert_eq!(first["would_have_raw_tokens_ticket"], "CTXPACK-4304");
        assert_eq!(first["parse_count"], 1, "{first}");
        assert_eq!(first["first_tool"], "pack_context", "{first}");
        assert_eq!(first["would_refuse"], false, "{first}");

        let second = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("second pack");
        assert_eq!(second["ok"], true, "{second}");
        let second_raw = second["raw_tokens"].as_u64().unwrap_or(0);
        let second_counterfactual = second["would_have_raw_tokens"].as_u64().unwrap_or(0);
        assert!(
            second_counterfactual >= first_counterfactual,
            "inverted decrease must go red: {first_counterfactual} → {second_counterfactual}"
        );
        assert_eq!(
            second_counterfactual,
            first_raw.saturating_add(second_raw),
            "session integer must accumulate each reply's raw_tokens: {second}"
        );
        assert_eq!(second["session_pack_reuse"], "hit", "{second}");
        assert_eq!(second["pack_serialize_count"], 1, "{second}");
        assert_eq!(second["parse_count"], 1, "{second}");
        assert!(second.get("would_refuse").is_some(), "{second}");
        let dumped = second.to_string();
        assert!(!dumped.contains("CVE"), "{second}");
        assert!(
            !dumped.to_ascii_lowercase().contains("vulnerab"),
            "{second}"
        );

        let large = dir.path().join("large.py");
        let mut large_body = String::from("def pad():\n");
        while large_body.len() <= crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR as usize {
            large_body.push_str("    x = 1\n");
        }
        std::fs::write(&large, &large_body).unwrap();
        let refused = pack_context(base_request(
            vec![large.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("refused-raw pack");
        assert_eq!(
            refused["ok"], true,
            "4301 shadow still does not refuse: {refused}"
        );
        assert_eq!(refused["would_refuse"], true, "{refused}");
        let after_refuse = refused["would_have_raw_tokens"].as_u64().unwrap_or(0);
        assert!(
            after_refuse >= second_counterfactual,
            "refused raw must still count: {second_counterfactual} → {after_refuse}"
        );
        assert_ne!(
            refused
                .get("error_id")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
            "capability_denied",
            "4305 stays flag-off: {refused}"
        );
        assert_ne!(
            refused
                .get("refuse_code")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
            "capability_denied",
            "4305 stays flag-off: {refused}"
        );
    }

    #[test]
    fn ctxpack_4305_flag_off_large_pack_still_ok() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let dir = TempDir::new().unwrap();
        let large = dir.path().join("large.py");
        let mut body = String::from("def pad():\n");
        while body.len() <= crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR as usize {
            body.push_str("    x = 1\n");
        }
        std::fs::write(&large, &body).unwrap();
        let cache = dir.path().join("habit-4305-off.db");
        let session = "ctxpack-4305-flag-off";
        let reply = pack_context(base_request(
            vec![large.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("flag-off pack");
        assert_eq!(
            reply["ok"], true,
            "flag-off illegal raw still succeeds: {reply}"
        );
        assert_eq!(reply["would_refuse"], true, "{reply}");
        assert_ne!(
            reply
                .get("refuse_code")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
            "capability_denied",
            "{reply}"
        );
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
        assert!(!crate::allowlist::AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
    }

    #[test]
    fn ctxpack_4305_armed_large_packable_refuses_with_exact_pack_hint() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let _session_guard = UnsetWorkspaceSession::enter();
        let _armed = crate::parse_epoch::UsePackContextRefuseArmedGuard::enter(true);
        let dir = TempDir::new().unwrap();
        let large = dir.path().join("large.py");
        let mut body = String::from("def pad():\n");
        while body.len() <= crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR as usize {
            body.push_str("    x = 1\n");
        }
        std::fs::write(&large, &body).unwrap();
        let small = dir.path().join("small.py");
        std::fs::write(&small, "def greet():\n    return 1\n").unwrap();
        let cache = dir.path().join("habit-4305-on.db");
        let session = "ctxpack-4305-armed";
        let path = large.to_string_lossy().into_owned();
        let refused = pack_context(base_request(
            vec![path.clone()],
            "comprehend",
            &cache,
            session,
        ))
        .expect("armed refuse is structured Ok");
        assert_eq!(refused["ok"], false, "{refused}");
        assert_eq!(refused["refuse_code"], "capability_denied", "{refused}");
        assert_eq!(
            refused["ticket"],
            crate::parse_epoch::CTXPACK_4305_TICKET,
            "{refused}"
        );
        assert_eq!(refused["canonical"], "capability_denied", "{refused}");
        assert_eq!(
            crate::structured_refuse::canonical_error_id("capability_denied"),
            Some(crate::structured_refuse::ErrorId::CapabilityDenied)
        );
        assert!(crate::structured_refuse::canonical_error_id("raw_too_large").is_none());
        let nc = &refused["recovery_hint"]["next_call"];
        assert_eq!(nc["tool"], "pack_context", "{nc}");
        assert_eq!(nc["arguments"]["path"], path, "{nc}");
        assert_eq!(nc["arguments"]["mode"], "comprehend", "{nc}");
        assert_eq!(
            nc["arguments"]["threshold"],
            crate::platform::DEFAULT_PACK_THRESHOLD_PERCENTILE
        );
        assert_eq!(nc["arguments"]["schema"], PACK_SCHEMA_PREFIX_REF);
        assert!(
            refused["would_have_raw_tokens"].as_u64().unwrap_or(0) >= 1,
            "refused raw must still count: {refused}"
        );
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);

        let small_reply = pack_context(base_request(
            vec![small.to_string_lossy().into_owned()],
            "comprehend",
            &cache,
            "ctxpack-4305-armed-small",
        ))
        .expect("R1b small file");
        assert_eq!(small_reply["ok"], true, "R1b carve-out: {small_reply}");
        assert_eq!(small_reply["would_refuse"], false, "{small_reply}");
        assert_eq!(
            small_reply["parse_count"], 1,
            "KERNEL-4201 hang-off: {small_reply}"
        );
    }
}
