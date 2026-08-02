//! CTXPACK-1801: `pack_context` + response budget clamp.
//!
//! Delivers STREAM-301..304 thresholded symbol streams (and narrow edit-mode
//! verbatim spans) through one read-only MCP tool. The budget clamp lives at
//! the single [`crate::platform::dispatch_tool_with_probes`] call site so
//! *every* tool reply — including closed-loop / surgery status — respects a
//! documented token budget.
//!
//! Scope sentinel: context packing only. Never mutates sources, never widens
//! public Cloud Run `autonomy-edge`, and never touches heal/promote/release.

use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use symbotree_cache::AstCache;
use symbotree_core::{mask_source, Language, NodeHash};
use symbotree_parser::parse_masked_source;
use symbotree_stream::{
    detect_context_loss, render_compact_stream_body, serialize_ranked_cached,
    ApproxCl100kTokenizer, RankOptions, StreamOptions, STATIC_STREAM_SCHEMA_PREFIX,
    TOKEN_REDUCTION_TARGET,
};

use crate::platform::PlatformError;

/// Default response budget for **all** tool replies at the dispatch clamp.
///
/// Documented default: 8192 approx_cl100k tokens. Override per call via
/// `pack_context.budget_tokens`, or globally via
/// `SYMBOTREE_RESPONSE_BUDGET_TOKENS`.
pub const DEFAULT_RESPONSE_BUDGET_TOKENS: usize = 8192;

/// Env override for the dispatch-point response budget.
pub const RESPONSE_BUDGET_ENV_KEY: &str = "SYMBOTREE_RESPONSE_BUDGET_TOKENS";

/// Per-daemon-session state for once-per-session static schema prefix emission.
#[derive(Debug, Default)]
pub struct PackSession {
    schema_prefix_emitted: AtomicBool,
}

impl PackSession {
    pub fn new() -> Self {
        Self {
            schema_prefix_emitted: AtomicBool::new(false),
        }
    }

    /// First pack reply receives the full static schema; later replies only
    /// reference it (`schema_prefix_ref: true`) so the prefix is never re-sent.
    pub fn take_schema_prefix(&self) -> Option<&'static str> {
        if self
            .schema_prefix_emitted
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            Some(STATIC_STREAM_SCHEMA_PREFIX)
        } else {
            None
        }
    }

    pub fn schema_emitted(&self) -> bool {
        self.schema_prefix_emitted.load(Ordering::SeqCst)
    }

    /// Test helper: reset so the next pack reply re-emits the prefix.
    pub fn reset_schema_prefix(&self) {
        self.schema_prefix_emitted.store(false, Ordering::SeqCst);
    }
}

/// Process-wide fallback session when callers invoke dispatch without a
/// [`DaemonState`](crate::server::DaemonState) (unit tests / convenience).
fn global_pack_session() -> &'static PackSession {
    use std::sync::OnceLock;
    static SESSION: OnceLock<PackSession> = OnceLock::new();
    SESSION.get_or_init(PackSession::new)
}

pub fn resolve_pack_session(session: Option<&PackSession>) -> &PackSession {
    session.unwrap_or_else(|| global_pack_session())
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackContextRequest {
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default = "default_mode")]
    pub mode: String,
    /// PageRank threshold percentile (STREAM-302/304). Default 80.0.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    /// Optional max symbol depth retained in compact streams / neighborhoods.
    #[serde(default)]
    pub depth: Option<u32>,
    /// Optional per-call response budget override (tokens).
    #[serde(default)]
    pub budget_tokens: Option<usize>,
    #[serde(default)]
    pub cache: Option<String>,
}

fn default_mode() -> String {
    "comprehend".into()
}

fn default_threshold() -> f64 {
    80.0
}

fn resolve_paths(req: &PackContextRequest) -> Vec<String> {
    let mut out = req.paths.clone();
    if let Some(path) = req.path.as_deref() {
        if !path.is_empty() && !out.iter().any(|p| p == path) {
            out.push(path.to_string());
        }
    }
    out
}

fn llm_stream_options() -> StreamOptions {
    // Hashes / token text stay engine-private — compact body never echoes them.
    StreamOptions {
        include_identifiers: true,
        include_literals: false,
        include_asg_anchors: true,
        include_hashes: false,
    }
}

fn rank_options(threshold: f64) -> RankOptions {
    RankOptions {
        threshold_percentile: Some(threshold.clamp(0.0, 100.0)),
        exempt_semantic_anchors: true,
        ..RankOptions::default()
    }
}

fn open_cache(explicit: Option<&str>) -> Result<AstCache, PlatformError> {
    let path = if let Some(p) = explicit {
        std::path::PathBuf::from(p)
    } else if let Ok(env) = std::env::var("SYMBOTREE_CACHE") {
        if env.trim().is_empty() {
            std::path::PathBuf::from(".symbotree/cache.db")
        } else {
            std::path::PathBuf::from(env)
        }
    } else {
        std::path::PathBuf::from(".symbotree/cache.db")
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| PlatformError::msg(format!("cache parent: {e}")))?;
        }
    }
    AstCache::open(path.to_str().unwrap_or(".symbotree/cache.db"))
        .map_err(|e| PlatformError::msg(format!("open cache: {e}")))
}

fn parse_masked_file(
    path: &str,
) -> Result<(Language, String, String, symbotree_core::ParseResult), PlatformError> {
    // Named `disk_source` (not `raw`) so tree-sitter Rust does not treat
    // `&raw` as a 2024 raw-reference expression during BOOTSTRAP-701 host_parse.
    let disk_source = std::fs::read_to_string(path)
        .map_err(|e| PlatformError::msg(format!("read {path}: {e}")))?;
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(PlatformError::msg(format!(
            "unsupported / unknown language for path: {path}"
        )));
    }
    let masked = mask_source(&disk_source);
    let masked_text = masked.text.clone();
    let parsed = parse_masked_source(path, masked, language)
        .map_err(|e| PlatformError::msg(format!("parse {path}: {e}")))?;
    Ok((language, disk_source, masked_text, parsed))
}

fn filter_by_depth(
    body: String,
    ranked: &symbotree_stream::RankedSymbolStream,
    depth: Option<u32>,
) -> String {
    let Some(max_depth) = depth else {
        return body;
    };
    let mut out = String::new();
    for ranked_sym in &ranked.symbols {
        if ranked_sym.symbol.depth <= max_depth {
            out.push_str(ranked_sym.symbol.op.as_str());
            if let Some(name) = ranked_sym.symbol.name.as_deref() {
                out.push(' ');
                out.push_str(name);
            }
            out.push('\n');
        }
    }
    out
}

fn is_whole_file_span(kind: &str, start: usize, end: usize, file_len: usize) -> bool {
    let span = end.saturating_sub(start);
    if file_len > 0 && span as f64 / file_len as f64 >= 0.95 {
        return true;
    }
    matches!(
        kind,
        "translation_unit"
            | "program"
            | "module"
            | "source_file"
            | "compilation_unit"
            | "document"
            | "file"
    )
}

/// Resolve the token budget for a tool reply at the dispatch clamp.
pub fn resolve_response_budget(tool: &str, arguments: &Value) -> usize {
    if tool == "pack_context" {
        if let Some(b) = arguments
            .get("budget_tokens")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
        {
            return b.max(1);
        }
    }
    if let Ok(raw) = std::env::var(RESPONSE_BUDGET_ENV_KEY) {
        if let Ok(n) = raw.trim().parse::<usize>() {
            return n.max(1);
        }
    }
    DEFAULT_RESPONSE_BUDGET_TOKENS
}

/// Clamp a tool reply to `budget_tokens`, setting `clamped: true|false`.
pub fn clamp_tool_reply(mut result: Value, budget_tokens: usize) -> Value {
    let tokenizer = ApproxCl100kTokenizer;
    let rendered = result.to_string();
    let tokens = tokenizer.count(&rendered);
    let obj = match result.as_object_mut() {
        Some(o) => o,
        None => {
            // Non-object replies become a clamped envelope.
            if tokens <= budget_tokens {
                return json!({
                    "payload": result,
                    "clamped": false,
                    "reply_tokens": tokens,
                    "budget_tokens": budget_tokens,
                });
            }
            let preview: String = rendered.chars().take(240).collect();
            return json!({
                "ok": true,
                "clamped": true,
                "reply_tokens": tokens,
                "budget_tokens": budget_tokens,
                "truncated_preview": preview,
            });
        }
    };

    if tokens <= budget_tokens {
        obj.insert("clamped".into(), json!(false));
        obj.insert("reply_tokens".into(), json!(tokens));
        obj.insert("budget_tokens".into(), json!(budget_tokens));
        return result;
    }

    // Preferentially shrink bulky string fields before hard truncation.
    const BULKY: &[&str] = &[
        "stream",
        "body",
        "verbatim",
        "neighborhood",
        "schema_prefix",
        "status",
        "payload",
        "text",
        "content",
        "report",
    ];
    for key in BULKY {
        if let Some(Value::String(s)) = obj.get_mut(*key) {
            if s.len() > 256 {
                let keep = s.chars().take(192).collect::<String>();
                *s = format!("{keep}…[clamped]");
            }
        }
    }
    // Nested files[] stream bodies.
    if let Some(Value::Array(files)) = obj.get_mut("files") {
        for file in files.iter_mut() {
            if let Some(m) = file.as_object_mut() {
                for key in ["stream", "body", "verbatim", "neighborhood"] {
                    if let Some(Value::String(s)) = m.get_mut(key) {
                        if s.len() > 256 {
                            let keep = s.chars().take(192).collect::<String>();
                            *s = format!("{keep}…[clamped]");
                        }
                    }
                }
            }
        }
    }

    let after = Value::Object(obj.clone()).to_string();
    let after_tokens = tokenizer.count(&after);
    if after_tokens <= budget_tokens {
        obj.insert("clamped".into(), json!(true));
        obj.insert("reply_tokens".into(), json!(after_tokens));
        obj.insert("budget_tokens".into(), json!(budget_tokens));
        obj.insert("original_reply_tokens".into(), json!(tokens));
        return result;
    }

    // Hard clamp: keep only a compact status envelope.
    let tool = obj.get("tool").cloned().unwrap_or_else(|| json!("unknown"));
    let ok = obj.get("ok").cloned().unwrap_or(json!(true));
    let preview: String = rendered.chars().take(240).collect();
    json!({
        "ok": ok,
        "tool": tool,
        "clamped": true,
        "reply_tokens": tokens,
        "budget_tokens": budget_tokens,
        "original_reply_tokens": tokens,
        "truncated_preview": preview,
    })
}

/// CTXPACK-1801 read-only `pack_context` MCP tool.
pub fn pack_context(
    req: PackContextRequest,
    session: &PackSession,
) -> Result<Value, PlatformError> {
    let mode = req.mode.trim().to_ascii_lowercase();
    match mode.as_str() {
        "comprehend" | "" => pack_comprehend(req, session),
        "edit" => pack_edit(req, session),
        other => Err(PlatformError::msg(format!(
            "pack_context: unknown mode `{other}` (expected comprehend|edit)"
        ))),
    }
}

fn pack_comprehend(req: PackContextRequest, session: &PackSession) -> Result<Value, PlatformError> {
    let paths = resolve_paths(&req);
    if paths.is_empty() {
        return Err(PlatformError::msg(
            "pack_context comprehend requires at least one path (paths|path)",
        ));
    }

    let mut cache = open_cache(req.cache.as_deref())?;
    let tokenizer = ApproxCl100kTokenizer;
    let mut files = Vec::new();
    let mut total_raw = 0usize;
    let mut total_stream = 0usize;
    let mut any_context_loss = false;
    let mut combined_body = String::new();

    for path in &paths {
        let (_lang, _raw, masked_text, parsed) = parse_masked_file(path)?;
        // Secret masking already applied via parse_masked_source; re-mask the
        // egress text as defense-in-depth before any packed payload leaves.
        let egress = mask_source(&masked_text).text;
        cache
            .upsert_parse(&parsed)
            .map_err(|e| PlatformError::msg(format!("cache upsert {path}: {e}")))?;

        let ranked = serialize_ranked_cached(
            &cache,
            path,
            Some(&egress),
            llm_stream_options(),
            rank_options(req.threshold),
        )
        .map_err(|e| PlatformError::msg(format!("rank stream {path}: {e}")))?;

        // Pre-threshold control-flow / func presence for context_loss.
        let unranked =
            symbotree_stream::serialize_cached(&cache, path, Some(&egress), llm_stream_options())
                .map_err(|e| PlatformError::msg(format!("serialize {path}: {e}")))?;
        let pre_cf = unranked.symbols.iter().any(|s| {
            matches!(
                s.op,
                symbotree_stream::IntentOp::If
                    | symbotree_stream::IntentOp::Else
                    | symbotree_stream::IntentOp::Loop
                    | symbotree_stream::IntentOp::Return
                    | symbotree_stream::IntentOp::Match
                    | symbotree_stream::IntentOp::Try
            )
        });
        let pre_func = unranked
            .symbols
            .iter()
            .any(|s| s.op == symbotree_stream::IntentOp::Func);
        let context_loss = detect_context_loss(&ranked, pre_cf, pre_func);
        any_context_loss |= context_loss;

        let body = filter_by_depth(render_compact_stream_body(&ranked), &ranked, req.depth);
        // Final secret mask on the compact body (identifiers should not carry secrets).
        let body = mask_source(&body).text;
        let raw_tokens = tokenizer.count(&egress);
        let stream_tokens = tokenizer.count(&body);
        total_raw += raw_tokens;
        total_stream += stream_tokens;
        let reduction_ratio = if raw_tokens == 0 {
            0.0
        } else {
            1.0 - (stream_tokens as f64 / raw_tokens as f64)
        };

        combined_body.push_str("# path: ");
        combined_body.push_str(path);
        combined_body.push('\n');
        combined_body.push_str(&body);

        files.push(json!({
            "path": path,
            "language": ranked.language.as_str(),
            "stream": body,
            "raw_tokens": raw_tokens,
            "stream_tokens": stream_tokens,
            "reduction_ratio": reduction_ratio,
            "meets_reduction_target": reduction_ratio + f64::EPSILON >= TOKEN_REDUCTION_TARGET,
            "context_loss": context_loss,
            "retained_symbols": ranked.symbols.len(),
            "pre_threshold_symbols": ranked.pre_threshold_count,
            "anchor_count": ranked.anchor_count,
        }));
    }

    let reduction_ratio = if total_raw == 0 {
        0.0
    } else {
        1.0 - (total_stream as f64 / total_raw as f64)
    };

    let schema_prefix = session.take_schema_prefix();
    let mut body = Map::new();
    body.insert("ok".into(), json!(true));
    body.insert("tool".into(), json!("pack_context"));
    body.insert("mode".into(), json!("comprehend"));
    body.insert("read_only".into(), json!(true));
    body.insert("files".into(), json!(files));
    body.insert("raw_tokens".into(), json!(total_raw));
    body.insert("stream_tokens".into(), json!(total_stream));
    body.insert("reduction_ratio".into(), json!(reduction_ratio));
    // Contract: packed comprehend streams never claim context loss when the
    // STREAM-304 detector agrees; expose the aggregate flag explicitly.
    body.insert("context_loss".into(), json!(any_context_loss));
    body.insert(
        "meets_reduction_target".into(),
        json!(reduction_ratio + f64::EPSILON >= TOKEN_REDUCTION_TARGET),
    );
    body.insert("threshold".into(), json!(req.threshold));
    body.insert("depth".into(), json!(req.depth));
    body.insert("tokenizer".into(), json!(ApproxCl100kTokenizer::MODEL_ID));
    body.insert(
        "default_budget_tokens".into(),
        json!(DEFAULT_RESPONSE_BUDGET_TOKENS),
    );

    if let Some(prefix) = schema_prefix {
        body.insert("schema_prefix".into(), json!(prefix));
        body.insert("schema_prefix_ref".into(), json!(false));
    } else {
        body.insert("schema_prefix_ref".into(), json!(true));
        body.insert(
            "schema_prefix_note".into(),
            json!("static STREAM schema already emitted this session; do not re-send"),
        );
    }
    // Combined compact stream (no hashes / no raw token text).
    body.insert("stream".into(), json!(mask_source(&combined_body).text));

    Ok(Value::Object(body))
}

fn pack_edit(req: PackContextRequest, session: &PackSession) -> Result<Value, PlatformError> {
    let hash = req
        .hash
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| PlatformError::msg("pack_context edit requires exactly one H_node hash"))?;

    let paths = resolve_paths(&req);
    if paths.len() != 1 {
        return Err(PlatformError::msg(
            "pack_context edit refuses multi-file dumps: provide exactly one path with hash",
        ));
    }
    let path = &paths[0];

    let (_lang, _raw, masked_text, parsed) = parse_masked_file(path)?;
    let egress = mask_source(&masked_text).text;
    let mut cache = open_cache(req.cache.as_deref())?;
    cache
        .upsert_parse(&parsed)
        .map_err(|e| PlatformError::msg(format!("cache upsert {path}: {e}")))?;

    let key = NodeHash(hash.to_string());
    let matches = cache
        .nodes_by_hash(path, &key)
        .map_err(|e| PlatformError::msg(format!("nodes_by_hash: {e}")))?;
    if matches.is_empty() {
        return Err(PlatformError::msg(format!(
            "pack_context edit: no cached H_node matching hash {hash}"
        )));
    }
    // Prefer the narrowest span when duplicate hashes exist.
    let node = matches
        .iter()
        .min_by_key(|n| n.end_byte.saturating_sub(n.start_byte))
        .cloned()
        .unwrap();

    if is_whole_file_span(&node.kind, node.start_byte, node.end_byte, egress.len()) {
        return Err(PlatformError::msg(
            "pack_context edit refuses whole-file dumps: hash must name a proper subtree H_node",
        ));
    }

    let start = node.start_byte.min(egress.len());
    let end = node.end_byte.min(egress.len());
    if start > end {
        return Err(PlatformError::msg(
            "pack_context edit: invalid byte span for H_node",
        ));
    }
    // Verbatim bytes from the *masked* cache span (secret-safe egress).
    let verbatim = egress[start..end].to_string();
    let verbatim = mask_source(&verbatim).text;

    // Packed neighborhood: thresholded stream for the file, depth-filtered,
    // excluding the edit target node itself.
    let ranked = serialize_ranked_cached(
        &cache,
        path,
        Some(&egress),
        llm_stream_options(),
        rank_options(req.threshold),
    )
    .map_err(|e| PlatformError::msg(format!("rank neighborhood: {e}")))?;

    let neighborhood_depth = req.depth.unwrap_or(u32::MAX);
    let mut neighborhood = String::new();
    for ranked_sym in &ranked.symbols {
        if ranked_sym.symbol.node_id == node.node_id {
            continue;
        }
        if ranked_sym.symbol.depth > neighborhood_depth {
            continue;
        }
        neighborhood.push_str(ranked_sym.symbol.op.as_str());
        if let Some(name) = ranked_sym.symbol.name.as_deref() {
            neighborhood.push(' ');
            neighborhood.push_str(name);
        }
        neighborhood.push('\n');
    }
    let neighborhood = mask_source(&neighborhood).text;

    let schema_prefix = session.take_schema_prefix();
    let mut body = Map::new();
    body.insert("ok".into(), json!(true));
    body.insert("tool".into(), json!("pack_context"));
    body.insert("mode".into(), json!("edit"));
    body.insert("read_only".into(), json!(true));
    body.insert("path".into(), json!(path));
    body.insert("hash".into(), json!(hash));
    body.insert("node_id".into(), json!(node.node_id));
    body.insert("kind".into(), json!(node.kind));
    body.insert("start_byte".into(), json!(start));
    body.insert("end_byte".into(), json!(end));
    body.insert("verbatim".into(), json!(verbatim));
    body.insert("neighborhood".into(), json!(neighborhood));
    body.insert("context_loss".into(), json!(false));
    body.insert("tokenizer".into(), json!(ApproxCl100kTokenizer::MODEL_ID));
    body.insert(
        "default_budget_tokens".into(),
        json!(DEFAULT_RESPONSE_BUDGET_TOKENS),
    );
    body.insert("threshold".into(), json!(req.threshold));
    body.insert("depth".into(), json!(req.depth));

    if let Some(prefix) = schema_prefix {
        body.insert("schema_prefix".into(), json!(prefix));
        body.insert("schema_prefix_ref".into(), json!(false));
    } else {
        body.insert("schema_prefix_ref".into(), json!(true));
        body.insert(
            "schema_prefix_note".into(),
            json!("static STREAM schema already emitted this session; do not re-send"),
        );
    }

    Ok(Value::Object(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;
    use tempfile::TempDir;

    fn write_fixture(dir: &TempDir, name: &str, body: &str) -> String {
        let path = dir.path().join(name);
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(body.as_bytes()).unwrap();
        path.to_str().unwrap().to_string()
    }

    #[test]
    fn default_budget_is_documented_constant() {
        assert_eq!(DEFAULT_RESPONSE_BUDGET_TOKENS, 8192);
    }

    #[test]
    fn clamp_sets_marker_when_over_budget() {
        // ApproxCl100k treats contiguous alphanumerics as one token — use
        // many distinct words so the reply clearly exceeds a tiny budget.
        let words: String = (0..5_000).map(|i| format!("status_line_{i} ")).collect();
        let big = json!({
            "ok": true,
            "tool": "list_promote_status",
            "status": words,
        });
        let clamped = clamp_tool_reply(big, 64);
        assert_eq!(clamped["clamped"], true);
        assert!(clamped.get("budget_tokens").is_some());
    }

    #[test]
    fn clamp_sets_false_when_under_budget() {
        let small = json!({"ok": true, "tool": "ping", "msg": "hi"});
        let out = clamp_tool_reply(small, 10_000);
        assert_eq!(out["clamped"], false);
    }

    #[test]
    fn comprehend_reduces_benchmark_fixture() {
        let root = workspace_root();
        let fixture = root.join("samples/benchmark/r00_payments_ledger/main.cpp");
        assert!(fixture.is_file(), "missing {}", fixture.display());
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let session = PackSession::new();
        let result = pack_context(
            PackContextRequest {
                paths: vec![fixture.to_str().unwrap().into()],
                path: None,
                hash: None,
                mode: "comprehend".into(),
                threshold: 80.0,
                depth: None,
                budget_tokens: Some(100_000),
                cache: Some(cache.to_str().unwrap().into()),
            },
            &session,
        )
        .unwrap();
        assert_eq!(result["ok"], true);
        assert_eq!(result["mode"], "comprehend");
        assert_eq!(result["context_loss"], false);
        assert_eq!(result["schema_prefix_ref"], false);
        assert!(result.get("schema_prefix").is_some());
        let ratio = result["reduction_ratio"].as_f64().unwrap();
        assert!(
            ratio + f64::EPSILON >= TOKEN_REDUCTION_TARGET,
            "expected >=75% reduction, got {ratio}"
        );

        // Second call references schema — never re-sends full prefix.
        let result2 = pack_context(
            PackContextRequest {
                paths: vec![fixture.to_str().unwrap().into()],
                path: None,
                hash: None,
                mode: "comprehend".into(),
                threshold: 80.0,
                depth: None,
                budget_tokens: Some(100_000),
                cache: Some(cache.to_str().unwrap().into()),
            },
            &session,
        )
        .unwrap();
        assert_eq!(result2["schema_prefix_ref"], true);
        assert!(result2.get("schema_prefix").is_none());
    }

    #[test]
    fn edit_mode_byte_exact_and_refuses_whole_file() {
        let dir = TempDir::new().unwrap();
        let src = r#"
int helper(int x) {
    return x + 1;
}

int main() {
    return helper(2);
}
"#;
        let path = write_fixture(&dir, "edit.cpp", src);
        let cache_dir = TempDir::new().unwrap();
        let cache_path = cache_dir.path().join("cache.db");

        let masked = mask_source(src);
        let language = Language::from_path(&path);
        let parsed = parse_masked_source(&path, masked.clone(), language).unwrap();
        let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
        cache.upsert_parse(&parsed).unwrap();

        // Find a non-root function hash via node_hashes + nodes_by_hash.
        let hashes = cache.node_hashes(&path).unwrap();
        let func_hash = hashes
            .iter()
            .find_map(|(node_id, kind, hash)| {
                if !kind.contains("function") {
                    return None;
                }
                let node = cache.node_by_hash(&path, hash).ok().flatten()?;
                let span = node.end_byte.saturating_sub(node.start_byte);
                if span > 0 && span < masked.text.len() / 2 && *node_id > 0 {
                    Some(hash.0.clone())
                } else {
                    None
                }
            })
            .expect("function node");
        let session = PackSession::new();
        let result = pack_context(
            PackContextRequest {
                paths: vec![path.clone()],
                path: None,
                hash: Some(func_hash),
                mode: "edit".into(),
                threshold: 80.0,
                depth: Some(8),
                budget_tokens: Some(100_000),
                cache: Some(cache_path.to_str().unwrap().into()),
            },
            &session,
        )
        .unwrap();
        assert_eq!(result["mode"], "edit");
        let verbatim = result["verbatim"].as_str().unwrap();
        let start = result["start_byte"].as_u64().unwrap() as usize;
        let end = result["end_byte"].as_u64().unwrap() as usize;
        assert_eq!(verbatim, &masked.text[start..end]);

        // Whole-file / root refusal.
        let root_id = cache.root_node_id(&path).unwrap().expect("root id");
        let root_hash = cache
            .node_structural_hash(&path, root_id)
            .unwrap()
            .expect("root hash");
        let err = pack_context(
            PackContextRequest {
                paths: vec![path.clone()],
                path: None,
                hash: Some(root_hash.0),
                mode: "edit".into(),
                threshold: 80.0,
                depth: None,
                budget_tokens: None,
                cache: Some(cache_path.to_str().unwrap().into()),
            },
            &session,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("whole-file") || err.to_string().contains("refuses"),
            "unexpected err: {err}"
        );
    }

    #[test]
    fn secret_mask_retained_on_packed_egress() {
        let dir = TempDir::new().unwrap();
        // Build the AWS-shaped secret at runtime so pack.rs itself never
        // embeds a contiguous AKIA… literal inside a raw string (CACHE
        // masking would insert `#CRED_…` and break `r#"…"#` during
        // BOOTSTRAP-701 host_parse of this crate).
        let aws = format!("{}{}", "AKIA", "IOSFODNN7EXAMPLE");
        let src = format!("int main() {{\n    const char *key = \"{aws}\";\n    return 0;\n}}\n");
        let path = write_fixture(&dir, "secret.c", &src);
        let cache_dir = TempDir::new().unwrap();
        let cache = cache_dir.path().join("cache.db");
        let session = PackSession::new();
        let result = pack_context(
            PackContextRequest {
                paths: vec![path],
                path: None,
                hash: None,
                mode: "comprehend".into(),
                threshold: 50.0,
                depth: None,
                budget_tokens: Some(100_000),
                cache: Some(cache.to_str().unwrap().into()),
            },
            &session,
        )
        .unwrap();
        let blob = result.to_string();
        assert!(
            !blob.contains(&aws),
            "plaintext secret leaked in packed payload"
        );
    }

    fn workspace_root() -> std::path::PathBuf {
        let mut dir = std::env::current_dir().unwrap();
        for _ in 0..6 {
            if dir.join("samples/benchmark/MANIFEST.txt").is_file() {
                return dir;
            }
            if !dir.pop() {
                break;
            }
        }
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
}
