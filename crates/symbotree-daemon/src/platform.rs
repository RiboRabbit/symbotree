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
//! CTXPACK-1801 adds read-only `pack_context` (comprehend/edit) and applies a
//! response budget clamp at the single tool-dispatch point for all replies.

use crate::pack::{
    clamp_tool_reply, pack_context, resolve_pack_session, resolve_response_budget,
    PackContextRequest, PackSession,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use symbotree_bootstrap::{
    default_queue_path, load_heal_queue, load_promote_status, run_closed_loop,
    run_heal_queue_ingest, ClosedLoopOptions, HealClass, HealIngestPaths, HealQueueOptions,
};
use symbotree_cache::{AstCache, HashMode};
use symbotree_core::{mask_source, Language, NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    decode_with_rollback, find_named_subtree, inject_usdt_nops_for_jit_source, is_jit_language,
    is_stage4_deny, localize_intents, parse_intent_batch_str, DecodeRequest, NativeCompiler,
};
use symbotree_engine::{EngineOptions, GateVerdict, NeuralEngine};
use symbotree_instrument::{ProbeManager, UsdtAttachTarget};
use symbotree_parser::{parse_masked_source, ParserWorkerPool, WorkerPoolConfig};
use symbotree_stream::{serialize_ranked_cached, RankOptions, StreamOptions};
use thiserror::Error;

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
    pub path: String,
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
}

fn default_target_name() -> String {
    "RawSQLExecution".into()
}

fn default_replacement_kind() -> String {
    "parameterized_query".into()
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

fn open_cache(explicit: Option<&str>) -> Result<AstCache, PlatformError> {
    let path = resolve_cache_path(explicit);
    ensure_parent(&path)?;
    let path_str = path
        .to_str()
        .ok_or_else(|| PlatformError::msg("cache path is not valid UTF-8"))?;
    AstCache::open(path_str).map_err(|err| PlatformError::msg(err.to_string()))
}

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
    let source = std::fs::read_to_string(path)
        .map_err(|err| PlatformError::msg(format!("reading source file {path}: {err}")))?;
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

/// MCP `execute_ast_surgery` — Local AST Surgery behind optional SMT admission.
pub fn execute_ast_surgery(req: ExecuteAstSurgeryRequest) -> Result<Value, PlatformError> {
    let path = req.path;
    let (language, source, parsed) = parse_source_file(&path)?;
    let mut cache = open_cache(req.cache.as_deref())?;
    cache
        .upsert_parse(&parsed)
        .map_err(|err| PlatformError::msg(err.to_string()))?;

    let provided_intents = match req.intent_json.as_deref() {
        Some(spec) => Some(load_intent_payload(spec)?),
        None => None,
    };

    let mut intents = if let Some(batch) = provided_intents.as_ref() {
        batch.clone()
    } else {
        let target =
            find_named_subtree(&parsed.root, &source, &req.target_name).ok_or_else(|| {
                PlatformError::msg(format!(
                    "no AST subtree named `{}` in {path}",
                    req.target_name
                ))
            })?;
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
            Some(source.as_str()),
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
                        source: source.clone(),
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
        source,
        intents,
        require_smt_admission: req.smt_gate,
    };
    // Prefer the transactional path so Stage 4 Deny / terminal failure never
    // persist partial edits (DECODER-504 O(1) rollback remains intact).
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
            let mut value = serde_json::to_value(&decoded)?;
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("tool".into(), json!("execute_ast_surgery"));
                obj.insert("llm_syntax_bypassed".into(), json!(true));
            }
            Ok(value)
        }
        Err(err) => Ok(json!({
            "ok": false,
            "tool": "execute_ast_surgery",
            "path": path,
            "error": err.to_string(),
        })),
    }
}

/// MCP `query_ast_node` — parse + hash + CACHE-201 lookup.
pub fn query_ast_node(req: QueryAstNodeRequest) -> Result<Value, PlatformError> {
    let path = req.path;
    let (_language, source, parsed) = parse_source_file(&path)?;
    let mut cache = open_cache(req.cache.as_deref())?;
    cache
        .upsert_parse(&parsed)
        .map_err(|err| PlatformError::msg(err.to_string()))?;

    let root_hash = cache
        .root_hash(&path)
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let content_root = parsed.root.content_hash.clone();

    let mut matches = Vec::new();
    if let Some(hash) = req.hash.as_deref() {
        let key = NodeHash(hash.to_string());
        for node in cache
            .nodes_by_hash(&path, &key)
            .map_err(|err| PlatformError::msg(err.to_string()))?
        {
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
        if let Some(target) = find_named_subtree(&parsed.root, &source, name) {
            matches.push(QueryHit {
                node_id: target.id,
                kind: target.kind.clone(),
                hash: target.hash.0.clone(),
                content_hash: target.content_hash.0.clone(),
                start_byte: target.start_byte,
                end_byte: target.end_byte,
                name: Some(name.to_string()),
            });
        }
    } else {
        // Default: return root + a compact node hash index (hash surface).
        let hashes = cache
            .node_hashes(&path)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        return Ok(json!({
            "ok": true,
            "tool": "query_ast_node",
            "path": path,
            "language": format!("{:?}", parsed.language).to_ascii_lowercase(),
            "root_hash": root_hash.map(|h| h.0),
            "content_root_hash": content_root.0,
            "source_hash": parsed.source_hash,
            "node_count": parsed.node_count,
            "nodes": hashes.into_iter().map(|(id, kind, hash)| {
                json!({
                    "node_id": id,
                    "kind": kind,
                    "hash": hash.0,
                })
            }).collect::<Vec<_>>(),
        }));
    }

    Ok(json!({
        "ok": true,
        "tool": "query_ast_node",
        "path": path,
        "language": format!("{:?}", parsed.language).to_ascii_lowercase(),
        "root_hash": root_hash.map(|h| h.0),
        "content_root_hash": content_root.0,
        "match_count": matches.len(),
        "matches": matches,
    }))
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

    let config = WorkerPoolConfig::from_env();
    let pool = ParserWorkerPool::new(config)
        .map_err(|err| PlatformError::msg(format!("parser pool: {err}")))?;
    let parsed_batch = pool.parse_files_blocking(paths.clone());

    let mut cache = open_cache(req.cache.as_deref())?;
    let mode = if req.structural {
        HashMode::Structural
    } else {
        HashMode::Content
    };

    let mut results = Vec::new();
    let mut changed_files = 0usize;
    let mut failures = 0usize;

    for (path, result) in paths.iter().zip(parsed_batch) {
        match result {
            Ok(parsed) => {
                let diff = cache
                    .diff_parse_with(&parsed, mode)
                    .map_err(|err| PlatformError::msg(err.to_string()))?;
                let changed = !diff.is_unchanged();
                if changed {
                    changed_files += 1;
                }
                if req.refresh {
                    cache
                        .upsert_parse(&parsed)
                        .map_err(|err| PlatformError::msg(err.to_string()))?;
                }
                results.push(json!({
                    "path": path,
                    "ok": true,
                    "changed": changed,
                    "was_cached": diff.was_cached,
                    "changed_subtrees": diff.changes.len(),
                    "changed_node_ids": diff.changed_node_ids(),
                    "changed_node_count": diff.changed_node_count(),
                    "root_hash": diff.current_root_hash,
                    "cached_root_hash": diff.cached_root_hash,
                    "invalidated_node_ids": diff.invalidated_node_ids,
                }));
            }
            Err(err) => {
                failures += 1;
                results.push(json!({
                    "path": path,
                    "ok": false,
                    "error": err.to_string(),
                }));
            }
        }
    }

    Ok(json!({
        "ok": failures == 0,
        "tool": "run_sast_scan",
        "scanned": paths.len(),
        "changed_files": changed_files,
        "failures": failures,
        "structural": req.structural,
        "refresh": req.refresh,
        "results": results,
    }))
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
        return Err(PlatformError::msg(
            "attach_bpftime_probes requires `path` or non-empty `sources`",
        ));
    }
    let binary = PathBuf::from(&req.binary);
    if !binary.is_file() {
        return Err(PlatformError::msg(format!(
            "binary not found: {}",
            binary.display()
        )));
    }

    let mut cache = open_cache(req.cache.as_deref())?;
    let source_paths: Vec<PathBuf> = sources.iter().map(PathBuf::from).collect();
    let result = probes
        .attach_for_sources(&mut cache, &source_paths, &binary, req.pid)
        .map_err(PlatformError::msg)?;

    Ok(json!({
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
    }))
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
        let discovery = probes
            .discover(&mut cache, Path::new(path))
            .map_err(PlatformError::msg)?;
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

    Ok(body)
}

/// INSTRUMENT-601: detach all userspace probes.
pub fn detach_bpftime_probes(
    probes: &ProbeManager,
    _req: DetachBpftimeProbesRequest,
) -> Result<Value, PlatformError> {
    let result = probes.detach_all().map_err(PlatformError::msg)?;
    Ok(json!({
        "ok": result.ok,
        "tool": "detach_bpftime_probes",
        "detached": result.detached,
        "remaining": result.remaining,
        "ip_map_size": probes.ip_map().len(),
    }))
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
    let report = probes
        .trace_object_staleness(&mut cache, Path::new(&req.path))
        .map_err(PlatformError::msg)?;

    Ok(json!({
        "ok": report.ok,
        "tool": "trace_object_staleness",
        "path": report.path,
        "orphan_count": report.orphan_count,
        "orphaned": report.orphaned,
        "exception_sites": report.exception_sites,
        "alloc_targets": report.alloc_targets,
        "message": report.message,
        "tracked_object_count": probes.objects().len(),
    }))
}

/// INSTRUMENT-602: list orphaned heap objects from the live session.
pub fn list_stale_objects(
    probes: &ProbeManager,
    req: ListStaleObjectsRequest,
) -> Result<Value, PlatformError> {
    let mut refreshed = None;
    if let Some(path) = req.path.as_deref().filter(|p| !p.is_empty()) {
        let mut cache = open_cache(req.cache.as_deref())?;
        let report = probes
            .trace_object_staleness(&mut cache, Path::new(path))
            .map_err(PlatformError::msg)?;
        refreshed = Some(report);
    }
    let orphaned = probes.list_stale_objects();
    Ok(json!({
        "ok": true,
        "tool": "list_stale_objects",
        "orphan_count": orphaned.len(),
        "orphaned": orphaned,
        "tracked_object_count": probes.objects().len(),
        "refreshed": refreshed,
    }))
}

/// INSTRUMENT-604: drain the lock-free eBPF ring buffer asynchronously.
pub fn drain_probe_telemetry(
    probes: &ProbeManager,
    req: DrainProbeTelemetryRequest,
) -> Result<Value, PlatformError> {
    let stats_before = probes.ring_stats();
    let max = match req.max {
        Some(0) | None => usize::MAX,
        Some(n) => n,
    };
    let events = probes.drain_telemetry(max);
    let stats_after = probes.ring_stats();
    Ok(json!({
        "ok": true,
        "tool": "drain_probe_telemetry",
        "drained": events.len(),
        "events": events,
        "stats_before": stats_before,
        "stats_after": stats_after,
        "lock_free": true,
    }))
}

/// INSTRUMENT-604: list ring-buffer stats and optionally drain a batch.
pub fn list_telemetry_events(
    probes: &ProbeManager,
    req: ListTelemetryEventsRequest,
) -> Result<Value, PlatformError> {
    let stats = probes.ring_stats();
    let events = if req.drain {
        probes.drain_telemetry(req.max)
    } else {
        Vec::new()
    };
    Ok(json!({
        "ok": true,
        "tool": "list_telemetry_events",
        "stats": stats,
        "drained": events.len(),
        "events": events,
        "lock_free": true,
    }))
}

/// INSTRUMENT-603: inject USDT NOP markers into JIT high-risk AST nodes.
pub fn inject_usdt_markers(req: InjectUsdtMarkersRequest) -> Result<Value, PlatformError> {
    let language = Language::from_path(&req.path);
    if !is_jit_language(language) {
        return Err(PlatformError::msg(format!(
            "inject_usdt_markers requires a JIT language (java/javascript); got {}",
            language.as_str()
        )));
    }
    let source = std::fs::read_to_string(&req.path)
        .map_err(|err| PlatformError::msg(format!("read {}: {err}", req.path)))?;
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
        return Err(PlatformError::msg(format!(
            "attach_usdt_probes requires a JIT language (java/javascript); got {}",
            language.as_str()
        )));
    }
    let source = std::fs::read_to_string(&req.path)
        .map_err(|err| PlatformError::msg(format!("read {}: {err}", req.path)))?;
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

    Ok(json!({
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
    }))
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
    Ok(json!({
        "ok": true,
        "tool": "ingest_heal_queue",
        "queue_path": queue_path.display().to_string(),
        "item_count": queue.items.len(),
        "rejected_noise": queue.rejected_noise,
        "detail": queue.detail,
        "queue": queue,
    }))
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
    };
    let mut cache = AstCache::open_in_memory()?;
    let report = run_closed_loop(&root, &mut cache, &options)?;
    Ok(json!({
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
        "report": report,
    }))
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
    let status = load_promote_status(&root, status_path.as_deref())?;
    Ok(json!({
        "ok": true,
        "tool": "list_promote_status",
        "status": status,
    }))
}

/// Dispatch an MCP tool name + JSON arguments (stateless CLI-1101 tools).
///
/// CTXPACK-1801: every successful reply is budget-clamped
/// (`DEFAULT_RESPONSE_BUDGET_TOKENS` = 8192 by default) with an explicit
/// `clamped` marker.
pub fn dispatch_tool(name: &str, arguments: Value) -> Result<Value, PlatformError> {
    dispatch_tool_with_session(name, arguments, None, None)
}

/// Dispatch with an optional shared [`ProbeManager`] for INSTRUMENT-601 tools.
pub fn dispatch_tool_with_probes(
    name: &str,
    arguments: Value,
    probes: Option<&ProbeManager>,
) -> Result<Value, PlatformError> {
    dispatch_tool_with_session(name, arguments, probes, None)
}

/// Dispatch with optional probe manager + pack session (schema-prefix state).
pub fn dispatch_tool_with_session(
    name: &str,
    arguments: Value,
    probes: Option<&ProbeManager>,
    session: Option<&PackSession>,
) -> Result<Value, PlatformError> {
    let budget = resolve_response_budget(name, &arguments);
    let result = dispatch_tool_inner(name, arguments, probes, session)?;
    Ok(clamp_tool_reply(result, budget))
}

fn dispatch_tool_inner(
    name: &str,
    arguments: Value,
    probes: Option<&ProbeManager>,
    session: Option<&PackSession>,
) -> Result<Value, PlatformError> {
    match name {
        "execute_ast_surgery" => {
            let req: ExecuteAstSurgeryRequest = serde_json::from_value(arguments)?;
            execute_ast_surgery(req)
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
            let session = resolve_pack_session(session);
            pack_context(req, session)
        }
        other => Err(PlatformError::msg(format!("unknown tool: {other}"))),
    }
}
