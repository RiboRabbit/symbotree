//! WORLD-4002 — Site engram ledger (Merkle trail per \(H_{\mathrm{node}}\) locus).
//!
//! Persist an append-only, site-addressed trail at CACHE loci, bound to
//! `git_sha`, with STREAM-304-shaped summaries \(\le 80\) `approx_cl100k`
//! tokens. Written **only** on lease-admitted durable apply
//! (`applied≥1` ∧ `persisted=true`). Source bytes and diff hunks are never
//! stored (git remains the byte authority — WORLD-4001 D1).
//!
//! Layout (chosen over a single JSONL sidecar):
//! `.symbotree/world/<world_id>/engrams/<H_node>/<node_id|na>/<seq>.json`
//! plus `HEAD.json` at the locus (O(1) seq/parent) and a rolling
//! `engrams/HEADS.json` digest (O(1) `engrams_head` update).
//!
//! Why not JSONL: last-\(d\) lookup would be \(O(E)\) scan unless a second
//! index existed (two formats). Per-locus path resolve is \(O(1)\) expected
//! (directory key = hash map). Crash-safe append is temp+rename, same as
//! WORLD-3602. Inode blow-up is the stress-test (see notes): prefer JSONL
//! only if a repo's \(E\) creates more inodes than the FS comfortably holds;
//! this ticket keeps the epic default because it matches the complexity claim.
//!
//! Law (B2):
//! \[
//! \#\{\text{lease-admitted durable applies}\}
//! = \#\{\varepsilon\text{ appended at that locus}\}
//! \quad\land\quad
//! \#\{\text{refused applies that appended}\}=0
//! \]
//!
//! Complexity: append \(O(1)\) amortized (one object + O(1) HEAD + O(1)
//! rolling digest); `load_last(d)` \(O(d)\) after O(1) path resolve;
//! \(H(\varepsilon)=O(|\sigma|+|parent|+|H_v|+|git\_sha|)\); disk \(O(E)\);
//! in-RAM history refused (never load the whole ledger into a Vec cache).
//!
//! No new MCP tool / pack_context mode (`mcp_tools_new=0`).

use crate::e3_crdt::tenant_partition;
use crate::world_commit::{commit_abs_path, git_tip_sha, load_world_commit, set_engrams_head};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use symbotree_stream::ApproxCl100kTokenizer;

pub const ENGRAM_TICKET: &str = "WORLD-4002";
pub const ENGRAM_SCHEMA: &str = "symbotree-site-engram-v1";
pub const ENGRAM_CLAIM_BOUND: &str =
    "lease_admitted_durable_apply_appends_one_engram_refuse_appends_zero";
/// Target mean / hard cap on stored `summary_stream` under approx_cl100k_offline.
pub const SUMMARY_TOKEN_CAP: usize = 80;
pub const DEFAULT_LOAD_LAST_D: usize = 8;
pub const TOKENIZER_ID: &str = ApproxCl100kTokenizer::MODEL_ID;
/// Genesis parent when the locus has no prior \(\varepsilon\).
pub const GENESIS_PARENT_H: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

const FORBIDDEN_SOURCE_KEYS: &[&str] = &["source", "source_bytes", "diff", "diff_hunks", "hunk"];

/// Site engram \(\varepsilon_{v,t}\). Normative fields (WORLD-4000 §4.2 / 4002).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngramRecord {
    pub schema: String,
    pub parent_h: String,
    #[serde(rename = "H_node")]
    pub h_node: String,
    /// CTXPACK-1803: required when structural hash is ambiguous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u64>,
    pub git_sha: String,
    #[serde(rename = "H(S)")]
    pub h_s: String,
    pub agent_id: String,
    pub world_id: String,
    /// Cost \(J\); zero if unknown.
    #[serde(default, rename = "J")]
    pub j: u64,
    pub summary_stream: String,
    pub summary_tokens: usize,
    #[serde(default)]
    pub truncated: bool,
    pub seq: u64,
    pub written_at: String,
    #[serde(rename = "H(ε)")]
    pub h_eps: String,
    #[serde(default = "engram_tokenizer_default")]
    pub tokenizer: String,
}

fn engram_tokenizer_default() -> String {
    TOKENIZER_ID.to_string()
}

impl EngramRecord {
    /// Stored source-byte count. Always 0 for a well-formed engram.
    pub fn stored_source_bytes(&self) -> usize {
        0
    }
}

/// Honesty envelope for append / load (structured refuse, never panic).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EngramHonesty {
    pub ok: bool,
    pub ticket: String,
    pub claim_bound: String,
    pub mcp_tools_new: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refuse_code: Option<String>,
    pub reason: String,
    pub appended: bool,
    pub missing: bool,
    pub truncated: bool,
    pub cross_tenant_leakage: u64,
    pub summary_tokens: usize,
    pub stored_source_bytes: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h_eps: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engrams_head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engrams_head_present: Option<bool>,
    pub tokenizer: String,
}

impl EngramHonesty {
    fn base(reason: &str) -> Self {
        Self {
            ok: true,
            ticket: ENGRAM_TICKET.into(),
            claim_bound: ENGRAM_CLAIM_BOUND.into(),
            mcp_tools_new: 0,
            refuse_code: None,
            reason: reason.into(),
            appended: false,
            missing: false,
            truncated: false,
            cross_tenant_leakage: 0,
            summary_tokens: 0,
            stored_source_bytes: 0,
            seq: None,
            h_eps: None,
            engrams_head: None,
            engrams_head_present: None,
            tokenizer: TOKENIZER_ID.into(),
        }
    }

    pub(crate) fn refuse(code: &str, reason: impl Into<String>) -> Self {
        let mut h = Self::base(&reason.into());
        h.ok = false;
        h.refuse_code = Some(code.into());
        h
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({"ok": false, "ticket": ENGRAM_TICKET}))
    }
}

/// `load_last` result: last \(d\) records, **oldest-first** (seq ascending).
#[derive(Debug, Clone)]
pub struct LoadLastResult {
    pub honesty: EngramHonesty,
    pub records: Vec<EngramRecord>,
}

/// Inputs for a lease-admitted durable-apply append.
#[derive(Debug, Clone)]
pub struct EngramAppendRequest<'a> {
    pub root: &'a Path,
    pub world_id: &'a str,
    pub agent_id: &'a str,
    pub caller_tenant_world: Option<&'a str>,
    pub h_node: &'a str,
    pub node_id: Option<u64>,
    pub git_sha: &'a str,
    pub h_s: &'a str,
    pub j: u64,
    pub kind: &'a str,
    pub target_name: &'a str,
    pub path: &'a str,
    pub dry_run: bool,
    pub lease_admitted: bool,
    pub persisted: bool,
    pub applied: u64,
}

/// Rolling digest sidecar (O(1) update; not a balanced Merkle tree).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct HeadsFile {
    #[serde(default)]
    engrams_head: String,
    #[serde(default)]
    seq_total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct LocusHead {
    #[serde(default)]
    seq: u64,
    #[serde(default)]
    h_eps: String,
    #[serde(default)]
    parent_h: String,
}

fn world_dir(root: &Path, world_id: &str) -> PathBuf {
    commit_abs_path(root, world_id)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.join(".symbotree").join("world").join("unsafe"))
}

fn sanitize_hash_component(h: &str) -> String {
    let trimmed = h.trim();
    if trimmed.is_empty() {
        return "unknown".into();
    }
    trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_hexdigit() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(128)
        .collect()
}

fn node_key(node_id: Option<u64>) -> String {
    match node_id {
        Some(id) => id.to_string(),
        None => "na".into(),
    }
}

/// Locus directory: `engrams/<H_node>/<node_id|na>/`.
pub fn locus_dir(root: &Path, world_id: &str, h_node: &str, node_id: Option<u64>) -> PathBuf {
    world_dir(root, world_id)
        .join("engrams")
        .join(sanitize_hash_component(h_node))
        .join(node_key(node_id))
}

fn heads_path(root: &Path, world_id: &str) -> PathBuf {
    world_dir(root, world_id).join("engrams").join("HEADS.json")
}

fn written_at_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

// EngramHonesty is an intentionally rich structured-refuse payload (mirrors
// this crate's convention of *Honesty result types everywhere), not an
// accidental bloat; boxing it would ripple through every call site below.
#[allow(clippy::result_large_err)]
fn atomic_write_json(path: &Path, value: &impl Serialize) -> Result<(), EngramHonesty> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            EngramHonesty::refuse("engram_mkdir_failed", format!("engram_mkdir_failed: {e}"))
        })?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| {
        EngramHonesty::refuse(
            "engram_serialize_failed",
            format!("engram_serialize_failed: {e}"),
        )
    })?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|e| {
        EngramHonesty::refuse("engram_write_failed", format!("engram_write_failed: {e}"))
    })?;
    fs::rename(&tmp, path).map_err(|e| {
        EngramHonesty::refuse("engram_rename_failed", format!("engram_rename_failed: {e}"))
    })?;
    Ok(())
}

/// \(H(\varepsilon)=\mathrm{sha256}(parent\|H_v\|\sigma\|git\_sha)\).
///
/// Time: \(O(|parent|+|H_v|+|\sigma|+|git\_sha|)\). SHA-256 is the same
/// primitive WORLD-3602 uses for \(H(S)\).
pub fn hash_engram(parent_h: &str, h_node: &str, summary: &str, git_sha: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(parent_h.as_bytes());
    hasher.update(b"||");
    hasher.update(h_node.as_bytes());
    hasher.update(b"||");
    hasher.update(summary.as_bytes());
    hasher.update(b"||");
    hasher.update(git_sha.as_bytes());
    hex::encode(hasher.finalize())
}

fn roll_engrams_head(prior: &str, locus_key: &str, h_eps: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prior.as_bytes());
    hasher.update(b"||");
    hasher.update(locus_key.as_bytes());
    hasher.update(b"||");
    hasher.update(h_eps.as_bytes());
    hex::encode(hasher.finalize())
}

fn locus_key(h_node: &str, node_id: Option<u64>) -> String {
    format!("{}/{}", sanitize_hash_component(h_node), node_key(node_id))
}

/// STREAM-304-shaped surgery summary (kind, target, path) — not an LLM essay.
///
/// Avoid naming the binding `raw`: `&raw` is a Rust 2024 raw-borrow form and
/// tree-sitter-rust emits an ERROR node on `&raw` (BOOTSTRAP-701 host_parse).
pub fn summarize_surgery(kind: &str, target_name: &str, path: &str) -> (String, usize, bool) {
    let stream = format!("op[ {kind}]\ncall[ {target_name}]\nident[ {path}]\n");
    clamp_summary(&stream, SUMMARY_TOKEN_CAP)
}

/// Truncate to `cap` approx_cl100k tokens with honesty (`truncated`).
pub fn clamp_summary(text: &str, cap: usize) -> (String, usize, bool) {
    let tok = ApproxCl100kTokenizer;
    let n = tok.count(text);
    if n <= cap {
        return (text.to_string(), n, false);
    }
    let marker = "\nident[ truncated]";
    let marker_tokens = tok.count(marker);
    let budget = cap.saturating_sub(marker_tokens).max(1);
    // Binary-search a prefix whose token count ≤ budget.
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let prefix: String = chars[..mid].iter().collect();
        if tok.count(&prefix) <= budget {
            lo = mid;
        } else {
            hi = mid.saturating_sub(1);
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push_str(marker);
    let mut counted = tok.count(&out);
    while counted > cap && !out.is_empty() {
        out.pop();
        counted = tok.count(&out);
    }
    (out, counted, true)
}

pub fn count_summary_tokens(text: &str) -> usize {
    ApproxCl100kTokenizer.count(text)
}

#[allow(clippy::result_large_err)]
fn assert_same_tenant(world_id: &str, caller: Option<&str>) -> Result<(), EngramHonesty> {
    let Some(caller) = caller.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if tenant_partition(world_id) != tenant_partition(caller) {
        let mut h = EngramHonesty::refuse(
            "cross_tenant",
            "engram write refused: caller tenant ≠ world tenant",
        );
        h.cross_tenant_leakage = 0;
        return Err(h);
    }
    Ok(())
}

#[allow(clippy::result_large_err)]
fn reject_source_bytes(value: &Value) -> Result<(), EngramHonesty> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    for key in FORBIDDEN_SOURCE_KEYS {
        if let Some(v) = obj.get(*key) {
            let nonempty = match v {
                Value::String(s) => !s.is_empty(),
                Value::Array(a) => !a.is_empty(),
                Value::Object(o) => !o.is_empty(),
                Value::Null => false,
                _ => true,
            };
            if nonempty {
                return Err(EngramHonesty::refuse(
                    "engram_source_bytes_forbidden",
                    format!("engram must not store {key}"),
                ));
            }
        }
    }
    Ok(())
}

#[allow(clippy::result_large_err)]
fn parse_record(bytes: &[u8], path: &Path) -> Result<EngramRecord, EngramHonesty> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| {
        EngramHonesty::refuse(
            "engram_corrupt",
            format!("engram_corrupt parse_failed {}: {e}", path.display()),
        )
    })?;
    reject_source_bytes(&value)?;
    let rec: EngramRecord = serde_json::from_value(value).map_err(|e| {
        EngramHonesty::refuse(
            "engram_corrupt",
            format!("engram_corrupt schema {}: {e}", path.display()),
        )
    })?;
    let recomputed = hash_engram(
        &rec.parent_h,
        &rec.h_node,
        &rec.summary_stream,
        &rec.git_sha,
    );
    if recomputed != rec.h_eps {
        return Err(EngramHonesty::refuse(
            "engram_hash_mismatch",
            format!(
                "H(ε) mismatch seq={} stored={} recomputed={recomputed}",
                rec.seq, rec.h_eps
            ),
        ));
    }
    if rec.summary_tokens > SUMMARY_TOKEN_CAP {
        return Err(EngramHonesty::refuse(
            "engram_summary_over_cap",
            format!(
                "stored summary_tokens={} exceeds cap {}",
                rec.summary_tokens, SUMMARY_TOKEN_CAP
            ),
        ));
    }
    let measured = count_summary_tokens(&rec.summary_stream);
    if measured > SUMMARY_TOKEN_CAP {
        return Err(EngramHonesty::refuse(
            "engram_summary_over_cap",
            format!("measured summary tokens={measured} exceeds cap"),
        ));
    }
    Ok(rec)
}

fn read_locus_head(dir: &Path) -> LocusHead {
    let p = dir.join("HEAD.json");
    match fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
        Err(_) => LocusHead::default(),
    }
}

fn read_heads(root: &Path, world_id: &str) -> HeadsFile {
    match fs::read(heads_path(root, world_id)) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
        Err(_) => HeadsFile::default(),
    }
}

/// Current rolling `engrams_head` digest, if any.
pub fn current_engrams_head(root: &Path, world_id: &str) -> Option<String> {
    let h = read_heads(root, world_id).engrams_head;
    if h.is_empty() {
        None
    } else {
        Some(h)
    }
}

/// Append \(\varepsilon\) at the locus. Crash-safe (temp+rename).
///
/// Append is \(O(1)\) amortized: one seq object + HEAD.json + HEADS.json
/// rolling digest. Does **not** rewrite WorldCommit working-set (\(O(|S|)\));
/// `engrams_head` is stamped onto an existing commit.json when present.
#[allow(clippy::result_large_err)]
pub fn append_engram(req: &EngramAppendRequest<'_>) -> Result<EngramRecord, EngramHonesty> {
    if req.dry_run {
        return Err(EngramHonesty::refuse(
            "engram_dry_run",
            "dry_run must not append an engram",
        ));
    }
    if !req.lease_admitted {
        return Err(EngramHonesty::refuse(
            "engram_lease_not_admitted",
            "engram append requires lease-admitted apply",
        ));
    }
    if !req.persisted || req.applied < 1 {
        return Err(EngramHonesty::refuse(
            "engram_not_durable",
            "engram append requires applied≥1 and persisted=true (no lie on applied without bytes)",
        ));
    }
    if req.h_node.trim().is_empty() {
        return Err(EngramHonesty::refuse(
            "engram_h_node_blank",
            "H_node required",
        ));
    }
    assert_same_tenant(req.world_id, req.caller_tenant_world)?;

    let dir = locus_dir(req.root, req.world_id, req.h_node, req.node_id);
    let head = read_locus_head(&dir);
    let seq = head.seq.saturating_add(1);
    let parent_h = if head.seq == 0 {
        GENESIS_PARENT_H.to_string()
    } else {
        head.h_eps.clone()
    };
    let (summary, summary_tokens, truncated) =
        summarize_surgery(req.kind, req.target_name, req.path);
    let h_eps = hash_engram(&parent_h, req.h_node, &summary, req.git_sha);
    let rec = EngramRecord {
        schema: ENGRAM_SCHEMA.into(),
        parent_h,
        h_node: req.h_node.to_string(),
        node_id: req.node_id,
        git_sha: req.git_sha.to_string(),
        h_s: req.h_s.to_string(),
        agent_id: req.agent_id.to_string(),
        world_id: req.world_id.to_string(),
        j: req.j,
        summary_stream: summary,
        summary_tokens,
        truncated,
        seq,
        written_at: written_at_now(),
        h_eps: h_eps.clone(),
        tokenizer: TOKENIZER_ID.into(),
    };

    let seq_path = dir.join(format!("{seq}.json"));
    atomic_write_json(&seq_path, &rec)?;
    atomic_write_json(
        &dir.join("HEAD.json"),
        &LocusHead {
            seq,
            h_eps: h_eps.clone(),
            parent_h: rec.parent_h.clone(),
        },
    )?;

    let mut heads = read_heads(req.root, req.world_id);
    let key = locus_key(req.h_node, req.node_id);
    heads.engrams_head = roll_engrams_head(&heads.engrams_head, &key, &h_eps);
    heads.seq_total = heads.seq_total.saturating_add(1);
    atomic_write_json(&heads_path(req.root, req.world_id), &heads)?;

    // Best-effort WorldCommit honesty field (O(|commit.json|), not on the
    // append hot path's O(1) claim — skipped when no commit exists).
    let _ = set_engrams_head(req.root, req.world_id, Some(heads.engrams_head.clone()));

    Ok(rec)
}

/// Load last \(d\) engrams at the locus, **oldest-first**.
///
/// Missing ledger dir → honesty empty list (not panic).
/// Corrupt JSON / \(H(\varepsilon)\) mismatch → structured refuse of that
/// record (not silent skip, not panic).
pub fn load_last(
    root: &Path,
    world_id: &str,
    h_node: &str,
    node_id: Option<u64>,
    d: usize,
) -> LoadLastResult {
    let cap = if d == 0 { DEFAULT_LOAD_LAST_D } else { d };
    let dir = locus_dir(root, world_id, h_node, node_id);
    if !dir.is_dir() {
        let mut h = EngramHonesty::base("engram_ledger_absent");
        h.missing = true;
        h.reason = "engram_ledger_absent".into();
        return LoadLastResult {
            honesty: h,
            records: vec![],
        };
    }
    let head = read_locus_head(&dir);
    if head.seq == 0 {
        let mut h = EngramHonesty::base("engram_ledger_empty");
        h.missing = true;
        return LoadLastResult {
            honesty: h,
            records: vec![],
        };
    }
    let start = head.seq.saturating_sub(cap as u64).saturating_add(1).max(1);
    let mut records = Vec::new();
    for seq in start..=head.seq {
        let p = dir.join(format!("{seq}.json"));
        let bytes = match fs::read(&p) {
            Ok(b) => b,
            Err(e) => {
                let mut h = EngramHonesty::refuse(
                    "engram_corrupt",
                    format!("engram_corrupt read_failed {}: {e}", p.display()),
                );
                h.seq = Some(seq);
                return LoadLastResult {
                    honesty: h,
                    records,
                };
            }
        };
        match parse_record(&bytes, &p) {
            Ok(rec) => records.push(rec),
            Err(mut h) => {
                h.seq = Some(seq);
                return LoadLastResult {
                    honesty: h,
                    records,
                };
            }
        }
    }
    let last_tokens = records.last().map(|r| r.summary_tokens).unwrap_or(0);
    let mut h = EngramHonesty::base("loaded");
    h.summary_tokens = last_tokens;
    h.seq = records.last().map(|r| r.seq);
    h.h_eps = records.last().map(|r| r.h_eps.clone());
    h.engrams_head = current_engrams_head(root, world_id);
    h.engrams_head_present = Some(h.engrams_head.is_some());
    LoadLastResult {
        honesty: h,
        records,
    }
}

/// Count seq files at a locus (tests / B2). Does not load bodies into RAM.
pub fn locus_engram_count(root: &Path, world_id: &str, h_node: &str, node_id: Option<u64>) -> u64 {
    read_locus_head(&locus_dir(root, world_id, h_node, node_id)).seq
}

fn extract_h_node(
    reply: &Value,
    path: &str,
    target_name: &str,
) -> (String, Option<u64>, &'static str) {
    if let Some(h) = reply
        .get("hash")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let nid = reply.get("node_id").and_then(|v| v.as_u64());
        return (h.to_string(), nid, "ast_hash");
    }
    if let Some(h) = reply
        .get("target_hash")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return (h.to_string(), None, "target_hash");
    }
    if let Some(arr) = reply.get("intents").and_then(|v| v.as_array()) {
        for intent in arr {
            if let Some(h) = intent
                .get("target_hash")
                .or_else(|| intent.get("hash"))
                .or_else(|| intent.get("node_hash"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let nid = intent.get("node_id").and_then(|v| v.as_u64());
                return (h.to_string(), nid, "intent_hash");
            }
        }
    }
    let mut hasher = Sha256::new();
    hasher.update(path.as_bytes());
    hasher.update(b"\0");
    hasher.update(target_name.as_bytes());
    (hex::encode(hasher.finalize()), None, "path_target_digest")
}

/// Hook for `execute_ast_surgery` / closed-loop: append IFF lease-admitted
/// durable persist. Never panics; stamps honesty onto the reply.
pub fn attach_after_surgery(req: EngramAppendRequest<'_>, reply: &mut Value) {
    let persisted = reply
        .get("persisted")
        .and_then(|v| v.as_bool())
        .unwrap_or(req.persisted);
    let applied = reply
        .get("applied")
        .and_then(|v| v.as_u64())
        .unwrap_or(req.applied);
    let dry_run = reply
        .get("dry_run")
        .and_then(|v| v.as_bool())
        .unwrap_or(req.dry_run);

    if dry_run || !req.lease_admitted || !persisted || applied < 1 {
        if let Some(obj) = reply.as_object_mut() {
            obj.insert("engram_appended".into(), json!(false));
            obj.insert("engram_ticket".into(), json!(ENGRAM_TICKET));
            obj.insert("mcp_tools_new".into(), json!(0));
            if dry_run {
                obj.insert("engram_reason".into(), json!("dry_run"));
            } else if !req.lease_admitted {
                obj.insert("engram_reason".into(), json!("lease_not_admitted"));
            } else {
                obj.insert("engram_reason".into(), json!("not_durable"));
            }
        }
        return;
    }

    let (h_node, node_id, h_src) = extract_h_node(reply, req.path, req.target_name);
    let git_sha = if req.git_sha.is_empty() {
        git_tip_sha(req.root).unwrap_or_default()
    } else {
        req.git_sha.to_string()
    };
    let h_s = if req.h_s.is_empty() {
        load_world_commit(req.root, req.world_id)
            .commit
            .map(|c| c.h_s)
            .unwrap_or_default()
    } else {
        req.h_s.to_string()
    };
    let append_req = EngramAppendRequest {
        root: req.root,
        world_id: req.world_id,
        agent_id: req.agent_id,
        caller_tenant_world: req.caller_tenant_world,
        h_node: &h_node,
        node_id: node_id.or(req.node_id),
        git_sha: &git_sha,
        h_s: &h_s,
        j: req.j,
        kind: req.kind,
        target_name: req.target_name,
        path: req.path,
        dry_run: false,
        lease_admitted: true,
        persisted: true,
        applied,
    };
    match append_engram(&append_req) {
        Ok(rec) => {
            if let Some(obj) = reply.as_object_mut() {
                obj.insert("engram_appended".into(), json!(true));
                obj.insert("engram_ticket".into(), json!(ENGRAM_TICKET));
                obj.insert("engram_seq".into(), json!(rec.seq));
                obj.insert("engram_H".into(), json!(rec.h_eps));
                obj.insert("engram_truncated".into(), json!(rec.truncated));
                obj.insert("engram_summary_tokens".into(), json!(rec.summary_tokens));
                obj.insert("engram_tokenizer".into(), json!(TOKENIZER_ID));
                obj.insert("engram_h_node_source".into(), json!(h_src));
                obj.insert("engram_stored_source_bytes".into(), json!(0));
                obj.insert("mcp_tools_new".into(), json!(0));
                if let Some(head) = current_engrams_head(req.root, req.world_id) {
                    obj.insert("engrams_head".into(), json!(head));
                    obj.insert("engrams_head_present".into(), json!(true));
                }
            }
        }
        Err(h) => {
            if let Some(obj) = reply.as_object_mut() {
                obj.insert("engram_appended".into(), json!(false));
                obj.insert("engram".into(), h.to_json());
                obj.insert("engram_ticket".into(), json!(ENGRAM_TICKET));
                obj.insert("mcp_tools_new".into(), json!(0));
            }
        }
    }
}
