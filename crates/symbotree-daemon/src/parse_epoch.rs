//! KERNEL-4201 `one_parse_per_epoch` + KERNEL-4202 `bound_path_private`
//! + KERNEL-4205 `digest_id_required` + CTXPACK-4301 `first_tool_telemetry`
//! + CTXPACK-4302 `omitted_kinds_histogram` + CTXPACK-4303 `session_pack_reuse`
//! + CTXPACK-4304 `would_have_raw_tokens`.
//!
//! One Tree-sitter parse per `(file, contract, epoch, digest)`. Warm hash
//! hits (CTXPACK-2102 / OPT-query-warm-parse-skip) memo the tree and must
//! not increment. Threshold / schema / context-kind live in the epoch id so
//! a contract change is a new triple (Set 1 §112).
//!
//! KERNEL-4202: [`BoundPath`] is mintable only from [`epoch_paths`] /
//! [`all_epoch_paths`]. There is no `From<String>`. MCP apply has no path
//! field (see `execute_ast_surgery` dispatch).
//!
//! KERNEL-4205: every pack/query/surgery reply stamps one [`digest_id`].
//! Control-plane fields ride `get_session` once per session. Missing /
//! stripped digest refuses as 4204 `schema_mismatch` — never a 21st ErrorId.
//!
//! Ponytail: process-local `Mutex<HashMap>` like the existing warm-tree LRU.
//! Ceiling: digest is in-process (not durable across daemons); omitted-horizon
//! sketch stays 4205 honesty fields (not a Merkle of dropped NodeHash values).
//! 4302 stamps a bounded pack-reply histogram beside that sketch.
//! 4303 memos STREAM rank/serialize on 4205 content digest ‖ cutoff ‖ schema
//! (same Sha256; no BLAKE3; sketch string unchanged).
//! 4304 accumulates one session-scoped monotone integer
//! (`would_have_raw_tokens`) of uncompressed coverage including dropped
//! and refused raw. Ratios derived; never a prose lecture.
//! 4305 `use_pack_context_refuse` is flag-off until 4301 fire-rate is known;
//! when armed it aliases `capability_denied` (no 21st ErrorId).
//! CACHE-4402 hangs a retrieval sidecar off this ledger: COGARCH-3509
//! `archetype_key` (op-set signature prefix) → digest_id. Never writes
//! `nodes.hash`. CACHE-4404 stamps `session_pack_reuse=near` (not identity).
//! CACHE-4403 `vault_wrap_session_pack` is `not_applicable_in_memory`:
//! this ledger is process-local `Mutex<HashMap>` with no spill file.
//! SecretVault ChaCha20-Poly1305 wraps pack bytes only if they persist
//! on disk. Do not encrypt AstCache `.sqlite`. No AES-GCM.
//! CACHE-4501 `ghost_completion_meter` is a **separate** in-process key set:
//! `H(code_digest ‖ prompt_digest ‖ model_id ‖ policy_id)` with KERNEL-4205
//! `digest_id` as the code component. It logs would-be hit/miss and serves
//! nothing (`ghost_applied=0`). Never writes ciphertext. Never mixes with
//! STREAM / `session_pack` / near-reuse tables. AGENT-3735 stamps
//! `source: mock|live` (`SYMBOTREE_LIVE_MODEL=1` opt-in; unset is mock).

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Catalog / soak ticket id.
pub const KERNEL_4201_TICKET: &str = "KERNEL-4201";
/// Honesty claim: increment only on a real Tree-sitter walk.
pub const KERNEL_4201_CLAIM_BOUND: &str =
    "parse_count_eq_1_per_file_contract_epoch_digest_memo_elsewhere";

/// KERNEL-4202 catalog / soak ticket id.
pub const KERNEL_4202_TICKET: &str = "KERNEL-4202";
/// Honesty claim: BoundPath only from the epoch list; no `From<String>`.
pub const KERNEL_4202_CLAIM_BOUND: &str =
    "bound_path_from_epoch_list_only_no_from_string_mcp_apply_pathless";
/// In-process apply epoch used when tests note a path then mint BoundPath.
pub const KERNEL_4202_APPLY_EPOCH: &str = "kernel-4202-apply";

/// KERNEL-4205 catalog / soak ticket id.
pub const KERNEL_4205_TICKET: &str = "KERNEL-4205";
/// Honesty claim: one digest_id per reply; get_session once; mismatch fail-closed.
pub const KERNEL_4205_CLAIM_BOUND: &str =
    "one_digest_id_per_reply_get_session_once_schema_mismatch_fail_closed";

/// CTXPACK-4301 / PARK-S1-2 catalog id.
pub const CTXPACK_4301_TICKET: &str = "CTXPACK-4301";
/// Honesty: first tool × tokens-per-goal; `would_refuse` is shadow-only.
pub const CTXPACK_4301_CLAIM_BOUND: &str =
    "first_tool_per_goal_tokens_per_goal_would_refuse_shadow_never_refuses";
/// Catechism §498 size floor. Ticket 5 will refuse above this; ticket 1 only logs.
pub const RAW_REFUSE_BYTE_FLOOR: u64 = 8 * 1024;

/// CTXPACK-4302 / PARK-S1-1 catalog id.
pub const CTXPACK_4302_TICKET: &str = "CTXPACK-4302";
/// Honesty: top-5 Tree-sitter kinds + other_count; no security-name claims.
pub const CTXPACK_4302_CLAIM_BOUND: &str =
    "omitted_kinds_top5_plus_other_count_no_security_name_claims";
/// Set 1 §470: fixed-width histogram. Never an unbounded kind map on the reply.
pub const OMITTED_KINDS_TOP_N: usize = 5;

/// CTXPACK-4303 / PARK-S1-3 catalog id.
pub const CTXPACK_4303_TICKET: &str = "CTXPACK-4303";
/// Honesty: same digest+cutoff+schema hits; touch / cutoff / schema miss.
pub const CTXPACK_4303_CLAIM_BOUND: &str =
    "session_pack_reuse_hit_on_digest_cutoff_schema_miss_on_touch";

/// CACHE-4402 / PARK-H-1 catalog id.
pub const CACHE_4402_TICKET: &str = "CACHE-4402";
/// Honesty: retrieval index is op-set signature, never `nodes.hash`.
pub const CACHE_4402_CLAIM_BOUND: &str =
    "order_insensitive_near_match_retrieval_index_not_nodes_hash";

/// CACHE-4404 / PARK-H-2 catalog id.
pub const CACHE_4404_TICKET: &str = "CACHE-4404";
/// Honesty: near ≠ hit ≠ surgery address (exact H_node+node_id still required).
pub const CACHE_4404_CLAIM_BOUND: &str = "near_neq_hit_neq_surgery_address";

/// CACHE-4403 / PARK-C-447 catalog id.
pub const CACHE_4403_TICKET: &str = "CACHE-4403";
/// Honesty: wrap skipped while session packs stay RAM-only (no spill).
pub const CACHE_4403_CLAIM_BOUND: &str = "not_applicable_in_memory";

/// CACHE-4501 / ghost_completion_meter catalog id.
pub const CACHE_4501_TICKET: &str = "CACHE-4501";
/// Honesty: the meter never replays intents or ciphertext.
pub const CACHE_4501_CLAIM_BOUND: &str = "ghost serves nothing";
/// Named promote threshold (n). Below this, `gate_pass` stays false.
pub const CACHE_4501_PROMOTE_MIN_N: u64 = 50;
/// Named promote threshold (would-hit rate). Below this, stop at the meter.
pub const CACHE_4501_PROMOTE_MIN_WOULD_HIT_RATE: f64 = 0.25;
/// Private-plane default model id for production surgery stamps.
pub const GHOST_DEFAULT_MODEL_ID: &str = "private-plane";
/// Private-plane default policy id for production surgery stamps.
pub const GHOST_DEFAULT_POLICY_ID: &str = "private-plane";
/// AGENT-3735: unit-test / MockBackend cohort (default).
pub const GHOST_METER_SOURCE_MOCK: &str = "mock";
/// AGENT-3735: opt-in live private-plane turns. Never the default evidence file.
pub const GHOST_METER_SOURCE_LIVE: &str = "live";
/// Fail-closed. Unset / 0 / false = mock. `1` / true / on / yes = live label only.
pub const LIVE_MODEL_ENV: &str = "SYMBOTREE_LIVE_MODEL";

/// CTXPACK-4303 / CACHE-4404 wire values. Exact reuse stays `hit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPackReuseKind {
    Hit,
    Miss,
    Near,
}

impl SessionPackReuseKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Miss => "miss",
            Self::Near => "near",
        }
    }
}

/// CTXPACK-4304 / PARK-S1-5 catalog id.
pub const CTXPACK_4304_TICKET: &str = "CTXPACK-4304";
/// Honesty: one monotone integer of uncompressed coverage including dropped.
pub const CTXPACK_4304_CLAIM_BOUND: &str =
    "would_have_raw_tokens_one_monotone_integer_includes_dropped";

/// CTXPACK-4305 / PARK-S1-4 catalog id.
pub const CTXPACK_4305_TICKET: &str = "CTXPACK-4305";
/// Honesty: flag-off until 4301 fire-rate is known; armed refuse aliases capability_denied.
pub const CTXPACK_4305_CLAIM_BOUND: &str =
    "use_pack_context_refuse_flag_off_aliases_capability_denied_no_21st_error_id";
/// Production arming switch. Unset / 0 / false = shadow only (4301).
pub const USE_PACK_CONTEXT_REFUSE_ENV: &str = "SYMBOTREE_USE_PACK_CONTEXT_REFUSE";

thread_local! {
    /// 0 = consult env (default off); 1 = force off; 2 = force on. Per-test.
    static TEST_REFUSE_ARMED: Cell<u8> = const { Cell::new(0) };
    /// 0 = consult `SYMBOTREE_LIVE_MODEL`; 1 = force mock; 2 = force live.
    static TEST_LIVE_MODEL: Cell<u8> = const { Cell::new(0) };
}

const LEDGER_CAP: usize = 256;
const PATH_CAP: usize = 256;

/// `(file, contract, epoch, digest)` — digest is the masked source hash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParseEpochKey {
    pub file: String,
    pub contract: String,
    pub epoch: String,
    pub digest: String,
}

impl ParseEpochKey {
    pub fn new(
        file: impl Into<String>,
        contract: impl Into<String>,
        epoch: impl Into<String>,
        digest: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            contract: contract.into(),
            epoch: epoch.into(),
            digest: digest.into(),
        }
    }
}

/// Observation contract for `pack_context` (mode is the context kind).
pub fn contract_pack(mode: &str) -> String {
    format!("pack:{mode}")
}

/// Observation contract for `query_ast_node`.
pub fn contract_query() -> String {
    "query".to_string()
}

/// Observation contract for `execute_ast_surgery`.
pub fn contract_surgery() -> String {
    "surgery".to_string()
}

/// Epoch id: session + schema + threshold (threshold change ⇒ new epoch).
pub fn epoch_id(session: &str, schema: &str, threshold: f64) -> String {
    format!("{session}|{schema}|t={threshold}")
}

/// Query has no pack threshold; use a stable slot so two locates share an epoch.
pub fn epoch_id_query(session: &str, schema: &str) -> String {
    format!("{session}|{schema}|t=query")
}

fn ledger() -> &'static Mutex<HashMap<ParseEpochKey, u32>> {
    static LEDGER: OnceLock<Mutex<HashMap<ParseEpochKey, u32>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

fn epoch_path_map() -> &'static Mutex<HashMap<String, HashSet<String>>> {
    static PATHS: OnceLock<Mutex<HashMap<String, HashSet<String>>>> = OnceLock::new();
    PATHS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Increment exactly once per real Tree-sitter parse. Returns the new count.
pub fn record_parse(key: &ParseEpochKey) -> u32 {
    let mut g = ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP && !g.contains_key(key) {
        g.clear();
    }
    let entry = g.entry(key.clone()).or_insert(0);
    *entry = entry.saturating_add(1);
    *entry
}

/// Current parse count for the triple+digest (0 if never parsed).
pub fn parse_count(key: &ParseEpochKey) -> u32 {
    ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(key)
        .copied()
        .unwrap_or(0)
}

/// Remember a path observed in this epoch (factory input for KERNEL-4202).
pub fn note_epoch_path(epoch: &str, path: &str) {
    let mut g = epoch_path_map()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= PATH_CAP && !g.contains_key(epoch) {
        g.clear();
    }
    g.entry(epoch.to_string())
        .or_default()
        .insert(path.to_string());
}

/// Paths seen in `epoch`, sorted. Empty if the epoch was never noted.
pub fn epoch_paths(epoch: &str) -> Vec<String> {
    let mut out: Vec<String> = epoch_path_map()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(epoch)
        .map(|s| s.iter().cloned().collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// Union of every noted epoch path, sorted. Factory input when the apply
/// call does not name a single epoch (MCP node_id/hash resolution).
pub fn all_epoch_paths() -> Vec<String> {
    let g = epoch_path_map()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut out: Vec<String> = g.values().flat_map(|s| s.iter().cloned()).collect();
    out.sort();
    out.dedup();
    out
}

/// True iff `path` was noted on at least one epoch.
pub fn path_noted_in_epoch(path: &str) -> bool {
    epoch_path_map()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .values()
        .any(|s| s.contains(path))
}

/// Why a BoundPath mint failed. Not a KERNEL-4204 frozen id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundPathError {
    /// `path` is not in [`epoch_paths`] for the named epoch.
    NotInEpoch { epoch: String, path: String },
    /// `path` is not in [`all_epoch_paths`].
    NotNoted { path: String },
}

impl std::fmt::Display for BoundPathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInEpoch { epoch, path } => {
                write!(f, "path `{path}` not in epoch `{epoch}` list")
            }
            Self::NotNoted { path } => {
                write!(f, "path `{path}` was never noted on an epoch list")
            }
        }
    }
}

impl std::error::Error for BoundPathError {}

/// Filesystem path capability minted only from the epoch observe list.
///
/// KERNEL-4202 / Set 5 §496–§498 / Set 4 §297–§301: the constructor is
/// crate-private. There is no `From<String>` / `From<&str>`. External crates
/// mint only via [`BoundPath::try_from_epoch`] or [`BoundPath::try_from_noted`]
/// after a pack/query (or test) called [`note_epoch_path`].
///
/// ```compile_fail
/// use symbotree_daemon::parse_epoch::BoundPath;
/// let _ = BoundPath::from(String::from("/etc/passwd"));
/// ```
///
/// ```compile_fail
/// use symbotree_daemon::parse_epoch::BoundPath;
/// let _ = BoundPath { inner: "x".into() };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BoundPath {
    inner: String,
}

impl BoundPath {
    /// Mint from `path` only when it is listed on `epoch`.
    pub fn try_from_epoch(epoch: &str, path: &str) -> Result<Self, BoundPathError> {
        if epoch_paths(epoch).iter().any(|p| p == path) {
            Ok(Self {
                inner: path.to_string(),
            })
        } else {
            Err(BoundPathError::NotInEpoch {
                epoch: epoch.to_string(),
                path: path.to_string(),
            })
        }
    }

    /// Mint from `path` only when it appears in any epoch list.
    pub fn try_from_noted(path: &str) -> Result<Self, BoundPathError> {
        if path_noted_in_epoch(path) {
            Ok(Self {
                inner: path.to_string(),
            })
        } else {
            Err(BoundPathError::NotNoted {
                path: path.to_string(),
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.inner
    }

    pub fn as_path(&self) -> &std::path::Path {
        std::path::Path::new(&self.inner)
    }
}

/// Note `path` on [`KERNEL_4202_APPLY_EPOCH`] then mint. In-process observe
/// ladder for tests / greenfield — **not** `From<String>` (that still fails
/// to compile). MCP wire cannot call this.
pub fn note_and_bind_for_apply(path: &str) -> BoundPath {
    note_epoch_path(KERNEL_4202_APPLY_EPOCH, path);
    BoundPath::try_from_epoch(KERNEL_4202_APPLY_EPOCH, path)
        .expect("KERNEL-4202: path just noted on apply epoch")
}

/// Stamp KERNEL-4201 honesty fields onto a tool reply.
pub fn stamp_parse_epoch(payload: &mut Value, key: &ParseEpochKey) {
    let count = parse_count(key);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("parse_count".into(), json!(count));
        obj.insert("one_parse_per_epoch".into(), json!(count <= 1));
        obj.insert("parse_epoch_ticket".into(), json!(KERNEL_4201_TICKET));
        obj.insert(
            "parse_epoch_claim_bound".into(),
            json!(KERNEL_4201_CLAIM_BOUND),
        );
    }
    stamp_digest_id(payload, key);
}

/// Sketch of the omitted horizon (Set 5 §496 / 4205 notes).
///
/// Ponytail ceiling: first-file honesty fields stand in for a Merkle of
/// dropped NodeHash values. CTXPACK-4302 stamps kinds+counts on the pack
/// reply; this sketch stays digest-stable (do not fold the histogram in —
/// that would switch the 4205 input). Upgrade = 4303 reuse key.
pub fn omitted_horizon_sketch(payload: &Value) -> String {
    let context_loss = payload
        .get("context_loss")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let reduction = payload
        .get("reduction_ratio")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let file0 = payload
        .get("files")
        .and_then(Value::as_array)
        .and_then(|files| files.first());
    let pre = file0
        .and_then(|f| f.get("pre_threshold_symbols"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let retained = file0
        .and_then(|f| f.get("retained_symbols"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    format!("cl={context_loss}|rr={reduction:.6}|pre={pre}|ret={retained}")
}

/// True when a histogram kind slot is a security / CVE / smell claim.
/// Tree-sitter kinds never match; CI goes red if a slot is inverted.
pub fn omitted_kind_slot_is_security_claim(kind: &str) -> bool {
    let k = kind.to_ascii_lowercase();
    k.contains("cve")
        || k.contains("cwe")
        || k.contains("vulnerab")
        || k.contains("insecure")
        || k.contains("smell")
        || k.contains("exploit")
}

/// Bound omitted-kind counts to top-5 + `other_count` (Set 1 §470).
/// Sort by count desc, then kind asc so replay cannot flap.
pub fn bound_omitted_kinds(
    counts: impl IntoIterator<Item = (String, u32)>,
) -> (Vec<(String, u32)>, u32) {
    let mut rows: Vec<(String, u32)> = counts
        .into_iter()
        .filter(|(kind, n)| *n > 0 && !omitted_kind_slot_is_security_claim(kind))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let other_count = if rows.len() > OMITTED_KINDS_TOP_N {
        rows.drain(OMITTED_KINDS_TOP_N..).map(|(_, n)| n).sum()
    } else {
        0
    };
    (rows, other_count)
}

/// Merge per-file omitted-kind maps (in-memory; reply stays bounded).
pub fn merge_omitted_kind_counts(
    dest: &mut HashMap<String, u32>,
    src: impl IntoIterator<Item = (String, u32)>,
) {
    for (kind, n) in src {
        if n == 0 || omitted_kind_slot_is_security_claim(&kind) {
            continue;
        }
        let slot = dest.entry(kind).or_insert(0);
        *slot = slot.saturating_add(n);
    }
}

/// Stamp CTXPACK-4302 honesty. Empty-silent when nothing was omitted.
pub fn stamp_omitted_kinds_histogram(
    payload: &mut Value,
    counts: impl IntoIterator<Item = (String, u32)>,
    cutoff: f64,
    schema: &str,
) {
    let (kinds, other_count) = bound_omitted_kinds(counts);
    if kinds.is_empty() && other_count == 0 {
        return;
    }
    let kinds_json: Vec<Value> = kinds
        .iter()
        .map(|(kind, n)| json!({"kind": kind, "n": n}))
        .collect();
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "omitted_kinds_histogram".into(),
            json!({
                "kinds": kinds_json,
                "other_count": other_count,
                "cutoff": cutoff,
                "schema": schema,
                "ticket": CTXPACK_4302_TICKET,
                "claim_bound": CTXPACK_4302_CLAIM_BOUND,
            }),
        );
    }
}

/// Observation `digest_id`: schema + threshold (in epoch) + context kind
/// (`contract`) + source digest + omitted-horizon sketch.
pub fn observation_digest_id(key: &ParseEpochKey, omitted_horizon: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.epoch.as_bytes());
    hasher.update(b"\0");
    hasher.update(key.contract.as_bytes());
    hasher.update(b"\0");
    hasher.update(key.digest.as_bytes());
    hasher.update(b"\0");
    hasher.update(omitted_horizon.as_bytes());
    hex::encode(hasher.finalize())
}

fn get_session_registry() -> &'static Mutex<HashSet<String>> {
    static REGISTRY: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashSet::new()))
}

fn claim_get_session(session: &str) -> bool {
    let mut sessions = get_session_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    sessions.insert(session.to_string())
}

fn session_from_epoch(epoch: &str) -> &str {
    epoch.split('|').next().unwrap_or(epoch)
}

fn threshold_from_epoch(epoch: &str) -> Option<f64> {
    epoch
        .split('|')
        .find_map(|part| part.strip_prefix("t=")?.parse().ok())
}

fn schema_from_epoch(epoch: &str) -> &str {
    epoch
        .split('|')
        .nth(1)
        .unwrap_or("symbotree-stream-schema-v1")
}

/// Stamp required `digest_id`. Emit `get_session` once per session (Set 3 §301–§304).
pub fn stamp_digest_id(payload: &mut Value, key: &ParseEpochKey) {
    let sketch = omitted_horizon_sketch(payload);
    let digest_id = observation_digest_id(key, &sketch);
    let session = session_from_epoch(&key.epoch);
    let emit_session = claim_get_session(session);
    let threshold = threshold_from_epoch(&key.epoch);
    let schema_ref = schema_from_epoch(&key.epoch).to_string();
    let budget = payload.get("budget_tokens").cloned();
    let completeness = !payload
        .get("context_loss")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let last_skip = payload
        .get("parse_skipped")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("digest_id".into(), json!(digest_id));
        obj.insert("digest_id_ticket".into(), json!(KERNEL_4205_TICKET));
        obj.insert(
            "digest_id_claim_bound".into(),
            json!(KERNEL_4205_CLAIM_BOUND),
        );
        if emit_session {
            obj.insert(
                "get_session".into(),
                json!({
                    "epoch": key.epoch,
                    "threshold": threshold,
                    "schema_ref": schema_ref,
                    "budget": budget,
                    "completeness": completeness,
                    "last_skip": last_skip,
                }),
            );
        }
    }
    stamp_first_tool_telemetry(payload, session);
}

#[derive(Debug, Clone, Default)]
struct FirstToolState {
    first_tool: Option<String>,
    tokens_per_goal: u64,
    would_have_raw_tokens: u64,
    would_refuse: bool,
    would_refuse_count: u64,
}

fn first_tool_ledger() -> &'static Mutex<HashMap<String, FirstToolState>> {
    static LEDGER: OnceLock<Mutex<HashMap<String, FirstToolState>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_first_tool<R>(session: &str, f: impl FnOnce(&mut FirstToolState) -> R) -> R {
    let mut g = first_tool_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP && !g.contains_key(session) {
        g.clear();
    }
    let entry = g.entry(session.to_string()).or_default();
    f(entry)
}

/// Record the first MCP tool for `session`. Later tools do not overwrite.
pub fn note_first_tool(session: &str, tool: &str) {
    if tool.is_empty() {
        return;
    }
    with_first_tool(session, |state| {
        if state.first_tool.is_none() {
            state.first_tool = Some(tool.to_string());
        }
    });
}

/// Accumulate billed tokens for the goal. Monotone.
pub fn add_tokens_per_goal(session: &str, n: u64) {
    if n == 0 {
        return;
    }
    with_first_tool(session, |state| {
        state.tokens_per_goal = state.tokens_per_goal.saturating_add(n);
    });
}

/// Accumulate uncompressed coverage (including dropped / refused raw). Monotone.
pub fn add_would_have_raw_tokens(session: &str, n: u64) {
    if n == 0 {
        return;
    }
    with_first_tool(session, |state| {
        state.would_have_raw_tokens = state.would_have_raw_tokens.saturating_add(n);
    });
}

/// Shadow fire: set the bit and increment. Never changes reply `ok`.
pub fn note_would_refuse(session: &str, fired: bool) {
    if !fired {
        return;
    }
    with_first_tool(session, |state| {
        state.would_refuse = true;
        state.would_refuse_count = state.would_refuse_count.saturating_add(1);
    });
}

/// Catechism §498 predicate. Ticket 5 refuses when armed; ticket 1 only measures.
pub fn shadow_would_refuse_raw(
    language: Option<&str>,
    byte_len: u64,
    explicit_verbatim: bool,
    pack_context_available: bool,
) -> bool {
    packable_language(language)
        && byte_len > RAW_REFUSE_BYTE_FLOOR
        && !explicit_verbatim
        && pack_context_available
}

fn env_use_pack_context_refuse_armed() -> bool {
    match std::env::var(USE_PACK_CONTEXT_REFUSE_ENV) {
        Ok(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "on" | "yes"
        ),
        Err(_) => false,
    }
}

/// CTXPACK-4305: default off. Env or test guard may arm extreme-tail refuse.
pub fn use_pack_context_refuse_armed() -> bool {
    match TEST_REFUSE_ARMED.with(Cell::get) {
        1 => false,
        2 => true,
        _ => env_use_pack_context_refuse_armed(),
    }
}

/// Holds the 4305 arming override on this thread so parallel soaks stay flag-off.
pub struct UsePackContextRefuseArmedGuard {
    prev: u8,
}

impl UsePackContextRefuseArmedGuard {
    pub fn enter(armed: bool) -> Self {
        let prev = TEST_REFUSE_ARMED.with(|cell| {
            let prev = cell.get();
            cell.set(if armed { 2 } else { 1 });
            prev
        });
        Self { prev }
    }
}

impl Drop for UsePackContextRefuseArmedGuard {
    fn drop(&mut self) {
        TEST_REFUSE_ARMED.with(|cell| cell.set(self.prev));
    }
}

/// Packable iff the language is a recognized (non-unknown) Tree-sitter row.
pub fn packable_language(language: Option<&str>) -> bool {
    match language.map(str::trim).filter(|s| !s.is_empty()) {
        None => false,
        Some(lang) => !lang.eq_ignore_ascii_case("unknown"),
    }
}

pub fn peek_first_tool(session: &str) -> Option<String> {
    with_first_tool(session, |state| state.first_tool.clone())
}

pub fn peek_tokens_per_goal(session: &str) -> u64 {
    with_first_tool(session, |state| state.tokens_per_goal)
}

pub fn peek_would_have_raw_tokens(session: &str) -> u64 {
    with_first_tool(session, |state| state.would_have_raw_tokens)
}

pub fn peek_would_refuse(session: &str) -> bool {
    with_first_tool(session, |state| state.would_refuse)
}

pub fn peek_would_refuse_count(session: &str) -> u64 {
    with_first_tool(session, |state| state.would_refuse_count)
}

fn write_first_tool_fields(payload: &mut Value, session: &str) {
    let (first_tool, tokens, would_have_raw, would_refuse, would_refuse_count) =
        with_first_tool(session, |state| {
            (
                state.first_tool.clone(),
                state.tokens_per_goal,
                state.would_have_raw_tokens,
                state.would_refuse,
                state.would_refuse_count,
            )
        });
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "first_tool".into(),
            json!(first_tool.as_deref().unwrap_or("")),
        );
        obj.insert("tokens_per_goal".into(), json!(tokens));
        obj.insert("would_have_raw_tokens".into(), json!(would_have_raw));
        obj.insert("would_refuse".into(), json!(would_refuse));
        obj.insert("would_refuse_count".into(), json!(would_refuse_count));
        obj.insert("first_tool_ticket".into(), json!(CTXPACK_4301_TICKET));
        obj.insert(
            "first_tool_claim_bound".into(),
            json!(CTXPACK_4301_CLAIM_BOUND),
        );
        obj.insert(
            "would_have_raw_tokens_ticket".into(),
            json!(CTXPACK_4304_TICKET),
        );
        obj.insert(
            "would_have_raw_tokens_claim_bound".into(),
            json!(CTXPACK_4304_CLAIM_BOUND),
        );
        if let Some(gs) = obj.get_mut("get_session").and_then(Value::as_object_mut) {
            gs.insert(
                "first_tool".into(),
                json!(first_tool.as_deref().unwrap_or("")),
            );
            gs.insert("tokens_per_goal".into(), json!(tokens));
            gs.insert("would_have_raw_tokens".into(), json!(would_have_raw));
            gs.insert("would_refuse".into(), json!(would_refuse));
            gs.insert("would_refuse_count".into(), json!(would_refuse_count));
        }
    }
}

/// Stamp CTXPACK-4301 honesty. Adds this reply's tokens once; never refuses.
/// CTXPACK-4304: also accumulate uncompressed `raw_tokens` (dropped included).
pub fn stamp_first_tool_telemetry(payload: &mut Value, session: &str) {
    if payload.get("first_tool_ticket").is_none() {
        let tokens = payload
            .get("stream_tokens")
            .and_then(Value::as_u64)
            .or_else(|| payload.get("raw_tokens").and_then(Value::as_u64))
            .unwrap_or(0);
        add_tokens_per_goal(session, tokens);
        let raw = payload
            .get("raw_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        add_would_have_raw_tokens(session, raw);
    }
    write_first_tool_fields(payload, session);
}

/// CTXPACK-4303 reuse identity: session ‖ 4205 content digest ‖ cutoff ‖ schema.
/// Digest is the Sha256 content hash already computed for 4205; cutoff and
/// schema are extra key fields. Session namespaces the ledger so parallel
/// `pack_context` callers (and `cargo test` threads) cannot cite-omit another
/// session's STREAM body. Does **not** fold the 4302 histogram or the
/// 4205 omitted-horizon sketch. Not a second algorithm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PackReuseKey {
    session: String,
    digest: String,
    cutoff_bits: u64,
    schema: String,
}

impl PackReuseKey {
    fn new(session: &str, digest: &str, cutoff: f64, schema: &str) -> Self {
        Self {
            session: session.to_string(),
            digest: digest.to_string(),
            cutoff_bits: cutoff.to_bits(),
            schema: schema.to_string(),
        }
    }
}

/// Cached STREAM pack for one reuse key. Ceiling: in-process only (cap 256).
/// CACHE-4403 does not AEAD-wrap these entries (`not_applicable_in_memory`):
/// there is no spill file; the leftover-blob threat does not apply to RAM.
/// Upgrade = CTXPACK-4304 one monotone integer of uncompressed coverage.
#[derive(Debug, Clone)]
pub struct CachedSessionPack {
    pub language: String,
    pub body: String,
    pub stream_tokens: usize,
    pub context_loss: bool,
    pub threshold_floor_applied: bool,
    pub retained_symbols: usize,
    pub pre_threshold_symbols: usize,
    pub anchor_count: usize,
    pub omitted_kind_counts: HashMap<String, u32>,
    pub serialize_count: u32,
}

fn pack_reuse_ledger() -> &'static Mutex<HashMap<PackReuseKey, CachedSessionPack>> {
    static LEDGER: OnceLock<Mutex<HashMap<PackReuseKey, CachedSessionPack>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_pack_reuse<R>(
    session: &str,
    digest: &str,
    cutoff: f64,
    schema: &str,
    f: impl FnOnce(&mut HashMap<PackReuseKey, CachedSessionPack>, PackReuseKey) -> R,
) -> R {
    let key = PackReuseKey::new(session, digest, cutoff, schema);
    let mut g = pack_reuse_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP && !g.contains_key(&key) {
        g.clear();
    }
    f(&mut g, key)
}

/// Hit when the same session ‖ 4205 content digest ‖ cutoff ‖ schema was already packed.
pub fn lookup_session_pack(
    session: &str,
    digest: &str,
    cutoff: f64,
    schema: &str,
) -> Option<CachedSessionPack> {
    with_pack_reuse(session, digest, cutoff, schema, |g, key| {
        g.get(&key).cloned()
    })
}

/// Remember a miss so the next identical session-triple is a hit.
/// Returns the serialize count for this key (1 on first store).
pub fn store_session_pack(
    session: &str,
    digest: &str,
    cutoff: f64,
    schema: &str,
    mut pack: CachedSessionPack,
) -> u32 {
    with_pack_reuse(session, digest, cutoff, schema, |g, key| {
        let next = g
            .get(&key)
            .map(|prev| prev.serialize_count.saturating_add(1))
            .unwrap_or(1);
        pack.serialize_count = next;
        g.insert(key, pack);
        next
    })
}

/// Serialize count for the session-triple (0 if never packed).
pub fn pack_serialize_count(session: &str, digest: &str, cutoff: f64, schema: &str) -> u32 {
    lookup_session_pack(session, digest, cutoff, schema)
        .map(|p| p.serialize_count)
        .unwrap_or(0)
}

/// Stamp CTXPACK-4303 / CACHE-4404 honesty. Does not refuse; does not add an ErrorId.
pub fn stamp_session_pack_reuse(
    payload: &mut Value,
    kind: SessionPackReuseKind,
    serialize_count: u32,
) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("session_pack_reuse".into(), json!(kind.as_str()));
        obj.insert("pack_serialize_count".into(), json!(serialize_count));
        let (ticket, bound) = match kind {
            SessionPackReuseKind::Near => (CACHE_4404_TICKET, CACHE_4404_CLAIM_BOUND),
            SessionPackReuseKind::Hit | SessionPackReuseKind::Miss => {
                (CTXPACK_4303_TICKET, CTXPACK_4303_CLAIM_BOUND)
            }
        };
        obj.insert("session_pack_reuse_ticket".into(), json!(ticket));
        obj.insert("session_pack_reuse_claim_bound".into(), json!(bound));
    }
}

/// CACHE-4402 retrieval key: 3509 op-set prefix ‖ cutoff ‖ schema ‖ path.
/// Path isolates parallel tests; signature is never written to `nodes.hash`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct NearReuseKey {
    signature: String,
    cutoff_bits: u64,
    schema: String,
    path: String,
}

impl NearReuseKey {
    fn new(signature: &str, cutoff: f64, schema: &str, path: &str) -> Self {
        Self {
            signature: signature.to_string(),
            cutoff_bits: cutoff.to_bits(),
            schema: schema.to_string(),
            path: path.to_string(),
        }
    }
}

/// Retrieval candidate. `digest` is KERNEL-4205 content digest, not H_node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearReuseCandidate {
    pub digest: String,
    pub root_h_node: String,
}

fn near_reuse_ledger() -> &'static Mutex<HashMap<NearReuseKey, NearReuseCandidate>> {
    static LEDGER: OnceLock<Mutex<HashMap<NearReuseKey, NearReuseCandidate>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_near_reuse<R>(
    signature: &str,
    cutoff: f64,
    schema: &str,
    path: &str,
    f: impl FnOnce(&mut HashMap<NearReuseKey, NearReuseCandidate>, NearReuseKey) -> R,
) -> R {
    let key = NearReuseKey::new(signature, cutoff, schema, path);
    let mut g = near_reuse_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP && !g.contains_key(&key) {
        g.clear();
    }
    f(&mut g, key)
}

/// Lookup a retrieval neighbor. Never a surgery address.
pub fn lookup_near_session_pack(
    signature: &str,
    cutoff: f64,
    schema: &str,
    path: &str,
) -> Option<NearReuseCandidate> {
    with_near_reuse(signature, cutoff, schema, path, |g, key| {
        g.get(&key).cloned()
    })
}

/// First writer wins. Later packs of the same signature/path keep the original
/// digest_id so reorder retrieval stays stable. Does not touch `nodes.hash`.
pub fn store_near_session_pack(
    signature: &str,
    cutoff: f64,
    schema: &str,
    path: &str,
    digest: &str,
    root_h_node: &str,
) {
    with_near_reuse(signature, cutoff, schema, path, |g, key| {
        g.entry(key).or_insert(NearReuseCandidate {
            digest: digest.to_string(),
            root_h_node: root_h_node.to_string(),
        });
    });
}

/// Composite completion-cache key. Code component is KERNEL-4205 `digest_id`.
pub fn ghost_completion_key(
    code_digest: &str,
    prompt_digest: &str,
    model_id: &str,
    policy_id: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(code_digest.as_bytes());
    hasher.update(b"\0");
    hasher.update(prompt_digest.as_bytes());
    hasher.update(b"\0");
    hasher.update(model_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(policy_id.as_bytes());
    hex::encode(hasher.finalize())
}

/// Canonical prompt digest for an `execute_ast_surgery` turn (not STREAM).
pub fn surgery_ghost_prompt_digest(
    target_name: &str,
    replacement_kind: &str,
    hash: Option<&str>,
    node_id: Option<u64>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"execute_ast_surgery\0");
    hasher.update(target_name.as_bytes());
    hasher.update(b"\0");
    hasher.update(replacement_kind.as_bytes());
    hasher.update(b"\0");
    hasher.update(hash.unwrap_or("").as_bytes());
    hasher.update(b"\0");
    if let Some(id) = node_id {
        hasher.update(id.to_le_bytes());
    }
    hex::encode(hasher.finalize())
}

/// One ghost-meter observation. `applied` is always 0 from this path.
#[derive(Debug, Clone, PartialEq)]
pub struct GhostMeterSample {
    pub would_hit: bool,
    pub n: u64,
    pub would_hit_rate: f64,
    pub model_id: String,
    pub policy_id: String,
    pub applied: u32,
    pub key: String,
    /// AGENT-3735: `mock` (default) or `live` (opt-in).
    pub source: &'static str,
}

#[derive(Debug, Clone, Default)]
struct GhostCohort {
    seen: HashSet<String>,
    n: u64,
    hits: u64,
}

fn ghost_ledger() -> &'static Mutex<HashMap<(String, String), GhostCohort>> {
    static LEDGER: OnceLock<Mutex<HashMap<(String, String), GhostCohort>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Log a would-be completion-cache lookup. Serve nothing. Never ciphertext.
pub fn observe_ghost_completion(
    code_digest: &str,
    prompt_digest: &str,
    model_id: &str,
    policy_id: &str,
) -> GhostMeterSample {
    let key = ghost_completion_key(code_digest, prompt_digest, model_id, policy_id);
    let cohort_key = (model_id.to_string(), policy_id.to_string());
    let mut g = ghost_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP && !g.contains_key(&cohort_key) {
        g.clear();
    }
    let cohort = g.entry(cohort_key).or_default();
    if cohort.seen.len() >= LEDGER_CAP && !cohort.seen.contains(&key) {
        cohort.seen.clear();
    }
    let would_hit = cohort.seen.contains(&key);
    cohort.n = cohort.n.saturating_add(1);
    if would_hit {
        cohort.hits = cohort.hits.saturating_add(1);
    } else {
        cohort.seen.insert(key.clone());
    }
    let n = cohort.n;
    let hits = cohort.hits;
    let would_hit_rate = if n == 0 { 0.0 } else { hits as f64 / n as f64 };
    GhostMeterSample {
        would_hit,
        n,
        would_hit_rate,
        model_id: model_id.to_string(),
        policy_id: policy_id.to_string(),
        applied: 0,
        key,
        source: ghost_meter_source(),
    }
}

fn env_live_model() -> bool {
    match std::env::var(LIVE_MODEL_ENV) {
        Ok(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "on" | "yes"
        ),
        Err(_) => false,
    }
}

/// AGENT-3735: default mock. `SYMBOTREE_LIVE_MODEL=1` labels live without serving.
pub fn ghost_meter_source() -> &'static str {
    match TEST_LIVE_MODEL.with(Cell::get) {
        1 => GHOST_METER_SOURCE_MOCK,
        2 => GHOST_METER_SOURCE_LIVE,
        _ => {
            if env_live_model() {
                GHOST_METER_SOURCE_LIVE
            } else {
                GHOST_METER_SOURCE_MOCK
            }
        }
    }
}

/// Holds the live-model label override on this thread so parallel soaks stay mock.
pub struct GhostMeterSourceGuard {
    prev: u8,
}

impl GhostMeterSourceGuard {
    pub fn enter(live: bool) -> Self {
        let prev = TEST_LIVE_MODEL.with(|cell| {
            let prev = cell.get();
            cell.set(if live { 2 } else { 1 });
            prev
        });
        Self { prev }
    }
}

impl Drop for GhostMeterSourceGuard {
    fn drop(&mut self) {
        TEST_LIVE_MODEL.with(|cell| cell.set(self.prev));
    }
}

/// Named promote rule. Default is stop (`false`) unless both floors clear.
pub fn ghost_gate_pass(n: u64, would_hit_rate: f64) -> bool {
    n >= CACHE_4501_PROMOTE_MIN_N && would_hit_rate >= CACHE_4501_PROMOTE_MIN_WOULD_HIT_RATE
}

/// Stamp ghost honesty. Never writes `applied` (surgery owns that field).
pub fn stamp_ghost_completion(payload: &mut Value, sample: &GhostMeterSample) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "ghost_completion".into(),
            json!({
                "would_hit": sample.would_hit,
                "would_hit_rate": sample.would_hit_rate,
                "n": sample.n,
                "model_id": sample.model_id,
                "policy_id": sample.policy_id,
                "applied": 0,
                "ticket": CACHE_4501_TICKET,
                "claim_bound": CACHE_4501_CLAIM_BOUND,
                "source": sample.source,
            }),
        );
        obj.insert("would_hit_rate".into(), json!(sample.would_hit_rate));
        obj.insert("n".into(), json!(sample.n));
        obj.insert("model_id".into(), json!(sample.model_id));
        obj.insert("policy_id".into(), json!(sample.policy_id));
        obj.insert("ghost_applied".into(), json!(0));
        obj.insert("ghost_completion_ticket".into(), json!(CACHE_4501_TICKET));
        obj.insert(
            "ghost_completion_claim_bound".into(),
            json!(CACHE_4501_CLAIM_BOUND),
        );
        obj.insert("ghost_completion_source".into(), json!(sample.source));
    }
}

/// Private-plane surgery hook: KERNEL-4205 `digest_id` is the code component.
pub fn stamp_ghost_completion_from_digest(payload: &mut Value, prompt_digest: &str) {
    let code_digest = payload
        .get("digest_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let sample = observe_ghost_completion(
        &code_digest,
        prompt_digest,
        GHOST_DEFAULT_MODEL_ID,
        GHOST_DEFAULT_POLICY_ID,
    );
    stamp_ghost_completion(payload, &sample);
}

/// Test isolation: drop the BoundPath epoch path set.
///
/// Ponytail: do **not** clear parse / get_session / first_tool / pack-reuse
/// / near-reuse / ghost-completion maps. Parallel 4201/4205/4301/4303/4402
/// /4501 tests share this process; a full wipe drops in-flight `parse_count`
/// and reuse hits. Those maps isolate on unique keys. Upgrade = per-test
/// ledger if a weekly KPI goes yellow.
pub fn reset_parse_epoch_ledger() {
    // No-op. Callers remain for 4201/4202 soaks; maps isolate on unique keys.
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

    fn unique_session(prefix: &str) -> String {
        format!(
            "{prefix}-{}",
            TEST_SESSION_SEQ.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn isolated_key(digest: &str) -> ParseEpochKey {
        // No process-wide reset: parallel tests sharing reset_parse_epoch_ledger
        // would drop in-flight parse_count slots. Unique file+epoch isolate.
        let session = unique_session("kernel-4201-unit");
        ParseEpochKey::new(
            format!("samples/hello/{session}.py"),
            contract_query(),
            epoch_id_query(&session, "symbotree-stream-schema-v1"),
            digest,
        )
    }

    #[test]
    fn first_parse_is_one_second_same_digest_is_regression() {
        let key = isolated_key("digest-a");
        assert_eq!(record_parse(&key), 1);
        assert_eq!(parse_count(&key), 1);
        assert!(parse_count(&key) <= 1);
        assert_eq!(record_parse(&key), 2, "same digest re-parse must increment");
        assert_eq!(parse_count(&key), 2);
    }

    #[test]
    fn touch_miss_new_digest_starts_at_one() {
        let a = isolated_key("digest-a");
        assert_eq!(record_parse(&a), 1);
        let b = ParseEpochKey::new(&a.file, &a.contract, &a.epoch, "digest-b");
        assert_eq!(record_parse(&b), 1, "new bytes are a new digest slot");
        assert_eq!(parse_count(&a), 1);
        assert_eq!(parse_count(&b), 1);
    }

    #[test]
    fn threshold_change_is_a_new_epoch() {
        let file = format!("samples/hello/{}.py", unique_session("thr"));
        let contract = contract_pack("comprehend");
        let session = unique_session("thr-s");
        let e80 = epoch_id(&session, "symbotree-stream-schema-v1", 80.0);
        let e40 = epoch_id(&session, "symbotree-stream-schema-v1", 40.0);
        let k80 = ParseEpochKey::new(&file, &contract, &e80, "d");
        let k40 = ParseEpochKey::new(&file, &contract, &e40, "d");
        assert_eq!(record_parse(&k80), 1);
        assert_eq!(record_parse(&k40), 1);
        assert_ne!(e80, e40);
    }

    #[test]
    fn epoch_paths_are_the_boundpath_factory_input() {
        let epoch = epoch_id(&unique_session("paths"), "symbotree-stream-schema-v1", 80.0);
        note_epoch_path(&epoch, "b.rs");
        note_epoch_path(&epoch, "a.rs");
        note_epoch_path(&epoch, "a.rs");
        assert_eq!(
            epoch_paths(&epoch),
            vec!["a.rs".to_string(), "b.rs".to_string()]
        );
    }

    #[test]
    fn bound_path_mints_only_from_epoch_list() {
        let epoch = epoch_id(&unique_session("bound"), "symbotree-stream-schema-v1", 80.0);
        let path = format!("samples/intent/{}.rs", unique_session("raw_sql"));
        note_epoch_path(&epoch, &path);
        let bound = BoundPath::try_from_epoch(&epoch, &path).expect("noted");
        assert_eq!(bound.as_str(), path);
        assert!(
            BoundPath::try_from_noted(&path).is_ok(),
            "union factory must see the path just noted"
        );
        assert_eq!(
            BoundPath::try_from_epoch(&epoch, "/etc/passwd"),
            Err(BoundPathError::NotInEpoch {
                epoch: epoch.clone(),
                path: "/etc/passwd".into(),
            })
        );
        let absent = format!("/tmp/{}.rs", unique_session("absent"));
        assert_eq!(
            BoundPath::try_from_noted(&absent),
            Err(BoundPathError::NotNoted { path: absent })
        );
    }

    #[test]
    fn bound_path_missing_epoch_list_refuses() {
        let path = format!("{}.rs", unique_session("missing"));
        assert_eq!(
            BoundPath::try_from_epoch(KERNEL_4202_APPLY_EPOCH, &path),
            Err(BoundPathError::NotInEpoch {
                epoch: KERNEL_4202_APPLY_EPOCH.into(),
                path: path.clone(),
            })
        );
    }

    #[test]
    fn stamp_sets_kpi_fields() {
        let key = isolated_key("digest-stamp");
        record_parse(&key);
        let mut payload = json!({"ok": true});
        stamp_parse_epoch(&mut payload, &key);
        assert_eq!(payload["parse_count"], 1);
        assert_eq!(payload["one_parse_per_epoch"], true);
        assert_eq!(payload["parse_epoch_ticket"], KERNEL_4201_TICKET);
        assert!(
            payload["digest_id"]
                .as_str()
                .map(|s| s.len() == 64)
                .unwrap_or(false),
            "KERNEL-4205: stamp must emit digest_id: {payload}"
        );
        assert!(payload.get("get_session").is_some(), "{payload}");
    }

    #[test]
    fn kernel_4205_same_contract_same_digest_id() {
        reset_parse_epoch_ledger();
        let key = ParseEpochKey::new(
            "samples/hello/hello.py",
            contract_pack("comprehend"),
            epoch_id("s", "symbotree-stream-schema-v1", 80.0),
            "src-a",
        );
        let sketch = "cl=false|rr=0.900000|pre=100|ret=10";
        let a = observation_digest_id(&key, sketch);
        let b = observation_digest_id(&key, sketch);
        assert_eq!(a, b, "same contract must be deterministic");
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn kernel_4205_threshold_change_changes_digest_id() {
        reset_parse_epoch_ledger();
        let file = "samples/hello/hello.py";
        let contract = contract_pack("comprehend");
        let k80 = ParseEpochKey::new(
            file,
            &contract,
            epoch_id("s", "symbotree-stream-schema-v1", 80.0),
            "src-a",
        );
        let k40 = ParseEpochKey::new(
            file,
            &contract,
            epoch_id("s", "symbotree-stream-schema-v1", 40.0),
            "src-a",
        );
        let sketch = omitted_horizon_sketch(&json!({"ok": true}));
        assert_ne!(
            observation_digest_id(&k80, &sketch),
            observation_digest_id(&k40, &sketch),
            "threshold change must fail closed (no silent equality)"
        );
    }

    #[test]
    fn kernel_4205_get_session_paid_once() {
        // Unique session, no shared reset — parallel isolated_key() must not
        // clear get_session between the two stamps.
        let key = ParseEpochKey::new(
            "samples/hello/hello.py",
            contract_query(),
            epoch_id_query(
                &unique_session("kernel-4205-gs"),
                "symbotree-stream-schema-v1",
            ),
            "digest-session",
        );
        let mut first = json!({"ok": true});
        stamp_digest_id(&mut first, &key);
        let mut second = json!({"ok": true});
        stamp_digest_id(&mut second, &key);
        assert!(first.get("get_session").is_some(), "{first}");
        assert!(
            second.get("get_session").is_none(),
            "control plane paid once: {second}"
        );
        assert_eq!(first["digest_id"], second["digest_id"]);
    }

    #[test]
    fn ctxpack_4301_first_tool_not_overwritten() {
        let session = unique_session("habit-4301-first");
        note_first_tool(&session, "pack_context");
        note_first_tool(&session, "query_ast_node");
        assert_eq!(peek_first_tool(&session).as_deref(), Some("pack_context"));
    }

    #[test]
    fn ctxpack_4301_tokens_per_goal_is_monotone() {
        let session = unique_session("habit-4301-tokens");
        add_tokens_per_goal(&session, 10);
        add_tokens_per_goal(&session, 7);
        assert_eq!(peek_tokens_per_goal(&session), 17);
        add_tokens_per_goal(&session, 0);
        assert_eq!(peek_tokens_per_goal(&session), 17);
    }

    #[test]
    fn ctxpack_4301_would_refuse_shadow_does_not_refuse() {
        let session = unique_session("habit-4301-shadow");
        assert!(shadow_would_refuse_raw(
            Some("rust"),
            RAW_REFUSE_BYTE_FLOOR + 1,
            false,
            true
        ));
        assert!(!shadow_would_refuse_raw(
            Some("rust"),
            RAW_REFUSE_BYTE_FLOOR,
            false,
            true
        ));
        assert!(!shadow_would_refuse_raw(
            Some("rust"),
            RAW_REFUSE_BYTE_FLOOR + 1,
            true,
            true
        ));
        assert!(!shadow_would_refuse_raw(
            Some("unknown"),
            RAW_REFUSE_BYTE_FLOOR + 1,
            false,
            true
        ));
        assert!(!shadow_would_refuse_raw(
            Some("rust"),
            RAW_REFUSE_BYTE_FLOOR + 1,
            false,
            false
        ));
        note_would_refuse(&session, true);
        let mut payload = json!({"ok": true, "stream_tokens": 12});
        note_first_tool(&session, "pack_context");
        stamp_first_tool_telemetry(&mut payload, &session);
        assert_eq!(payload["ok"], true, "shadow must not refuse: {payload}");
        assert_eq!(payload["would_refuse"], true, "{payload}");
        assert_eq!(payload["would_refuse_count"], 1, "{payload}");
        assert_eq!(payload["first_tool"], "pack_context");
        assert_eq!(payload["tokens_per_goal"], 12);
        assert_eq!(payload["first_tool_ticket"], CTXPACK_4301_TICKET);
        assert!(
            !payload.to_string().contains("CVE"),
            "kinds+counts only; no security-name claims: {payload}"
        );
        assert!(
            !payload
                .to_string()
                .to_ascii_lowercase()
                .contains("vulnerab"),
            "no vulnerability claims: {payload}"
        );
    }

    #[test]
    fn ctxpack_4302_bound_is_top5_plus_other() {
        let counts = [
            ("call_expression".into(), 14u32),
            ("comment".into(), 9),
            ("identifier".into(), 7),
            ("string".into(), 5),
            ("if_statement".into(), 4),
            ("block".into(), 3),
            ("else_clause".into(), 1),
        ];
        let (kinds, other) = bound_omitted_kinds(counts);
        assert_eq!(kinds.len(), OMITTED_KINDS_TOP_N);
        assert_eq!(kinds[0], ("call_expression".into(), 14));
        assert_eq!(kinds[4], ("if_statement".into(), 4));
        assert_eq!(other, 4, "block+else must fold into other_count");
        assert!(kinds
            .iter()
            .all(|(k, _)| !omitted_kind_slot_is_security_claim(k)));
    }

    #[test]
    fn ctxpack_4302_empty_silent_and_security_name_goes_red() {
        assert!(omitted_kind_slot_is_security_claim("CVE-2024-1234"));
        assert!(omitted_kind_slot_is_security_claim("vulnerability"));
        assert!(omitted_kind_slot_is_security_claim("insecure_name_dropped"));
        assert!(!omitted_kind_slot_is_security_claim("call_expression"));
        let (kinds, other) =
            bound_omitted_kinds([("CVE-2024-1234".into(), 9u32), ("vulnerability".into(), 2)]);
        assert!(
            kinds.is_empty(),
            "security-name slots must not emit: {kinds:?}"
        );
        assert_eq!(other, 0);
        let mut payload = json!({"ok": true});
        stamp_omitted_kinds_histogram(
            &mut payload,
            Vec::<(String, u32)>::new(),
            80.0,
            "symbotree-stream-schema-v1",
        );
        assert!(
            payload.get("omitted_kinds_histogram").is_none(),
            "empty-silent: {payload}"
        );
        stamp_omitted_kinds_histogram(
            &mut payload,
            [("call_expression".into(), 3u32)],
            80.0,
            "symbotree-stream-schema-v1",
        );
        let hist = &payload["omitted_kinds_histogram"];
        assert_eq!(hist["other_count"], 0);
        assert_eq!(hist["cutoff"], 80.0);
        assert_eq!(hist["schema"], "symbotree-stream-schema-v1");
        assert_eq!(hist["kinds"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(hist["ticket"], CTXPACK_4302_TICKET);
        let dumped = payload.to_string();
        assert!(!dumped.contains("CVE"), "{payload}");
        assert!(
            !dumped.to_ascii_lowercase().contains("vulnerab"),
            "{payload}"
        );
    }

    fn dummy_cached_pack(body: &str) -> CachedSessionPack {
        CachedSessionPack {
            language: "python".into(),
            body: body.into(),
            stream_tokens: 4,
            context_loss: false,
            threshold_floor_applied: false,
            retained_symbols: 2,
            pre_threshold_symbols: 2,
            anchor_count: 0,
            omitted_kind_counts: HashMap::new(),
            serialize_count: 0,
        }
    }

    #[test]
    fn ctxpack_4303_same_bytes_is_hit() {
        let session = unique_session("habit-4303-hit");
        let digest = format!("{session}-digest");
        let schema = "symbotree-stream-schema-v1";
        assert!(
            lookup_session_pack(&session, &digest, 80.0, schema).is_none(),
            "cold key must miss"
        );
        let n = store_session_pack(
            &session,
            &digest,
            80.0,
            schema,
            dummy_cached_pack("op greet"),
        );
        assert_eq!(n, 1);
        let hit =
            lookup_session_pack(&session, &digest, 80.0, schema).expect("same triple must hit");
        assert_eq!(hit.body, "op greet");
        assert_eq!(hit.serialize_count, 1);
        assert_eq!(pack_serialize_count(&session, &digest, 80.0, schema), 1);
        assert_eq!(
            PackReuseKey::new(&session, &digest, 80.0, schema).digest,
            digest,
            "reuse key keeps the 4205 content digest; no second algorithm"
        );
    }

    #[test]
    fn ctxpack_4303_touch_cutoff_schema_miss() {
        let session = unique_session("habit-4303-miss");
        let digest = format!("{session}-digest");
        let schema = "symbotree-stream-schema-v1";
        store_session_pack(
            &session,
            &digest,
            80.0,
            schema,
            dummy_cached_pack("op keep"),
        );
        assert!(
            lookup_session_pack(&session, &format!("{digest}-touch"), 80.0, schema).is_none(),
            "one-byte digest touch must miss"
        );
        assert!(
            lookup_session_pack(&session, &digest, 40.0, schema).is_none(),
            "cutoff change must miss"
        );
        assert!(
            lookup_session_pack(&session, &digest, 80.0, "other-schema").is_none(),
            "schema change must miss"
        );
        assert!(
            lookup_session_pack(&session, &digest, 80.0, schema).is_some(),
            "original triple must still hit"
        );
        let mut payload = json!({"ok": true});
        stamp_session_pack_reuse(&mut payload, SessionPackReuseKind::Hit, 1);
        assert_eq!(payload["session_pack_reuse"], "hit");
        assert_eq!(payload["pack_serialize_count"], 1);
        assert_eq!(payload["session_pack_reuse_ticket"], CTXPACK_4303_TICKET);
        let mut miss = json!({"ok": true});
        stamp_session_pack_reuse(&mut miss, SessionPackReuseKind::Miss, 1);
        assert_eq!(miss["session_pack_reuse"], "miss");
    }

    #[test]
    fn ctxpack_4310_reuse_ledger_is_per_session() {
        let digest = unique_session("habit-4310-session-ns");
        let schema = "symbotree-stream-schema-v1";
        store_session_pack(
            "sess-a",
            &digest,
            80.0,
            schema,
            dummy_cached_pack("op greet"),
        );
        assert!(
            lookup_session_pack("sess-b", &digest, 80.0, schema).is_none(),
            "another session must not cite-omit this digest"
        );
        assert!(
            lookup_session_pack("sess-a", &digest, 80.0, schema).is_some(),
            "own session still hits"
        );
    }

    #[test]
    fn cache_4402_near_index_is_signature_not_nodes_hash() {
        let path = format!("samples/near/{}.py", unique_session("cache-4402"));
        let schema = "symbotree-stream-schema-v1";
        let body_ab = "func\nblock\nreturn\n";
        let body_ba = "return\nblock\nfunc\n";
        let sig_ab = crate::quotient::archetype_key("", body_ab);
        let sig_ba = crate::quotient::archetype_key("", body_ba);
        assert_eq!(sig_ab, sig_ba, "3509 op-set is order-insensitive");
        assert_eq!(sig_ab.len(), crate::quotient::ARCHETYPE_PREFIX_LEN);
        let digest_a = unique_session("near-digest-a");
        let digest_b = unique_session("near-digest-b");
        assert_ne!(digest_a, digest_b);
        store_near_session_pack(&sig_ab, 80.0, schema, &path, &digest_a, "h-node-a");
        store_near_session_pack(&sig_ba, 80.0, schema, &path, &digest_b, "h-node-b");
        let hit = lookup_near_session_pack(&sig_ab, 80.0, schema, &path).expect("near candidate");
        assert_eq!(hit.digest, digest_a, "first writer wins; not identity");
        assert_eq!(hit.root_h_node, "h-node-a");
        assert_ne!(hit.digest, "h-node-a", "digest_id is not H_node");
        let other_path = format!("samples/near/{}.py", unique_session("cache-4402-other"));
        assert!(
            lookup_near_session_pack(&sig_ab, 80.0, schema, &other_path).is_none(),
            "path isolates parallel tests"
        );
        assert!(
            lookup_near_session_pack(&sig_ab, 40.0, schema, &path).is_none(),
            "cutoff change must not retrieve"
        );
    }

    #[test]
    fn cache_4404_stamp_near_is_not_hit() {
        let mut payload = json!({"ok": true});
        stamp_session_pack_reuse(&mut payload, SessionPackReuseKind::Near, 1);
        assert_eq!(payload["session_pack_reuse"], "near");
        assert_ne!(payload["session_pack_reuse"], "hit");
        assert_eq!(payload["session_pack_reuse_ticket"], CACHE_4404_TICKET);
        assert_eq!(
            payload["session_pack_reuse_claim_bound"],
            CACHE_4404_CLAIM_BOUND
        );
        assert_eq!(payload["pack_serialize_count"], 1);
    }

    #[test]
    fn cache_4403_vault_wrap_not_applicable_in_memory() {
        assert_eq!(CACHE_4403_TICKET, "CACHE-4403");
        assert_eq!(CACHE_4403_CLAIM_BOUND, "not_applicable_in_memory");
        let session = unique_session("cache-4403-ram-sess");
        let digest = unique_session("cache-4403-ram");
        let schema = "symbotree-stream-schema-v1";
        store_session_pack(
            &session,
            &digest,
            80.0,
            schema,
            dummy_cached_pack("op greet"),
        );
        let hit = lookup_session_pack(&session, &digest, 80.0, schema).expect("ram ledger hit");
        assert_eq!(
            hit.body, "op greet",
            "in-memory STREAM stays plaintext; no ChaCha frame"
        );
    }

    #[test]
    fn ctxpack_4304_would_have_raw_tokens_is_monotone() {
        let session = unique_session("habit-4304-mono");
        add_would_have_raw_tokens(&session, 10);
        add_would_have_raw_tokens(&session, 7);
        assert_eq!(peek_would_have_raw_tokens(&session), 17);
        add_would_have_raw_tokens(&session, 0);
        assert_eq!(
            peek_would_have_raw_tokens(&session),
            17,
            "inverted decrease must go red"
        );
    }

    #[test]
    fn ctxpack_4304_includes_dropped_not_stream() {
        let session = unique_session("habit-4304-dropped");
        let mut payload = json!({"ok": true, "stream_tokens": 20, "raw_tokens": 100});
        stamp_first_tool_telemetry(&mut payload, &session);
        assert_eq!(
            payload["would_have_raw_tokens"], 100,
            "dropped coverage must ride raw_tokens, not stream: {payload}"
        );
        assert_eq!(payload["tokens_per_goal"], 20, "{payload}");
        assert_eq!(peek_would_have_raw_tokens(&session), 100);
        let mut second = json!({"ok": true, "stream_tokens": 20, "raw_tokens": 100});
        stamp_first_tool_telemetry(&mut second, &session);
        assert_eq!(
            second["would_have_raw_tokens"], 200,
            "inverted decrease must go red: {second}"
        );
        assert_eq!(second["would_have_raw_tokens_ticket"], CTXPACK_4304_TICKET);
        assert_eq!(
            second["would_have_raw_tokens_claim_bound"],
            CTXPACK_4304_CLAIM_BOUND
        );
    }

    #[test]
    fn ctxpack_4304_refused_raw_still_counts_and_does_not_refuse() {
        let session = unique_session("habit-4304-refused");
        note_would_refuse(&session, true);
        let mut payload = json!({"ok": true, "raw_tokens": 50});
        stamp_first_tool_telemetry(&mut payload, &session);
        assert_eq!(payload["ok"], true, "shadow must not refuse: {payload}");
        assert_eq!(payload["would_refuse"], true, "{payload}");
        assert_eq!(
            payload["would_have_raw_tokens"], 50,
            "refused raw must still count: {payload}"
        );
        assert!(
            !payload.to_string().contains("CVE"),
            "no security-name claims: {payload}"
        );
    }

    #[test]
    fn ctxpack_4305_flag_off_by_default_and_armed_guard_toggles() {
        assert!(
            !use_pack_context_refuse_armed(),
            "4305 must stay flag-off until 4301 fire-rate is known"
        );
        {
            let _off = UsePackContextRefuseArmedGuard::enter(false);
            assert!(!use_pack_context_refuse_armed());
        }
        {
            let _on = UsePackContextRefuseArmedGuard::enter(true);
            assert!(use_pack_context_refuse_armed());
        }
        assert!(
            !use_pack_context_refuse_armed(),
            "guard drop must restore default off"
        );
        assert_eq!(crate::structured_refuse::ERROR_ID_CAP, 20);
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
        assert!(crate::structured_refuse::canonical_error_id("raw_too_large").is_none());
        assert_eq!(
            crate::structured_refuse::canonical_error_id("capability_denied"),
            Some(crate::structured_refuse::ErrorId::CapabilityDenied)
        );
    }

    #[test]
    fn cache_4501_ghost_meter_serves_nothing_and_gate_stays_closed() {
        let _src = GhostMeterSourceGuard::enter(false);
        let model = unique_session("cache-4501-model");
        let policy = unique_session("cache-4501-policy");
        // KERNEL-4205 digest_ids from this private-plane session (query + pack).
        let code_a = "9d2f1f919270d01b87ab42f81c1e993ab10a025f471edcf19ef18a56d379b034";
        let code_b = "1c8d8388fd50583cab0b8e3111d73c35ee799977c62fa93050deba5d54f0d57b";
        let mut hits = 0u64;
        let mut last = None;
        // 20 unique first-seens (miss) + 2 keys observed 3× (2 miss + 4 hit).
        for i in 0..20 {
            let prompt = format!("prompt-{i}");
            let code = if i % 2 == 0 { code_a } else { code_b };
            let sample = observe_ghost_completion(code, &prompt, &model, &policy);
            assert_eq!(sample.applied, 0, "ghost path must never apply");
            assert!(!sample.would_hit, "first-seen must miss: {i}");
            last = Some(sample);
        }
        let repeat_prompt = "repeat-prompt";
        for k in 0..3 {
            let sample = observe_ghost_completion(code_a, repeat_prompt, &model, &policy);
            assert_eq!(sample.applied, 0);
            if k == 0 {
                assert!(!sample.would_hit);
            } else {
                assert!(sample.would_hit);
                hits += 1;
            }
            last = Some(sample);
        }
        for k in 0..3 {
            let sample = observe_ghost_completion(code_b, repeat_prompt, &model, &policy);
            assert_eq!(sample.applied, 0);
            if k == 0 {
                assert!(!sample.would_hit);
            } else {
                assert!(sample.would_hit);
                hits += 1;
            }
            last = Some(sample);
        }
        let sample = last.expect("soak produced a sample");
        assert_eq!(sample.n, 26);
        assert_eq!(hits, 4);
        let expected_rate = 4.0 / 26.0;
        assert!(
            (sample.would_hit_rate - expected_rate).abs() < 1e-12,
            "would_hit_rate={} expected={expected_rate}",
            sample.would_hit_rate
        );
        assert_eq!(sample.model_id, model);
        assert_eq!(sample.policy_id, policy);
        assert_eq!(CACHE_4501_CLAIM_BOUND, "ghost serves nothing");
        assert!(
            !ghost_gate_pass(sample.n, sample.would_hit_rate),
            "n=26 rate≈0.154 must not promote 4502"
        );
        assert!(
            !ghost_gate_pass(CACHE_4501_PROMOTE_MIN_N, 0.24),
            "named rate floor is exclusive"
        );
        assert!(ghost_gate_pass(
            CACHE_4501_PROMOTE_MIN_N,
            CACHE_4501_PROMOTE_MIN_WOULD_HIT_RATE
        ));

        let session = unique_session("cache-4501-pack-sess");
        let digest = unique_session("cache-4501-pack");
        let schema = "symbotree-stream-schema-v1";
        store_session_pack(
            &session,
            &digest,
            80.0,
            schema,
            dummy_cached_pack("op ghost"),
        );
        let _ = observe_ghost_completion(&digest, "other-prompt", &model, &policy);
        let pack =
            lookup_session_pack(&session, &digest, 80.0, schema).expect("STREAM table untouched");
        assert_eq!(pack.body, "op ghost");

        let mut payload = json!({"ok": true, "applied": 3, "digest_id": code_a});
        stamp_ghost_completion(&mut payload, &sample);
        assert_eq!(
            payload["applied"], 3,
            "ghost must not clobber surgery applied"
        );
        assert_eq!(payload["ghost_applied"], 0);
        assert_eq!(payload["ghost_completion"]["applied"], 0);
        assert_eq!(payload["ghost_completion"]["n"], sample.n);
        assert_eq!(sample.source, GHOST_METER_SOURCE_MOCK);
        assert_eq!(
            payload["ghost_completion"]["source"],
            GHOST_METER_SOURCE_MOCK
        );
        assert_eq!(payload["ghost_completion_source"], GHOST_METER_SOURCE_MOCK);
        assert_eq!(payload["ghost_completion_ticket"], CACHE_4501_TICKET);
        assert_eq!(
            payload["ghost_completion_claim_bound"],
            CACHE_4501_CLAIM_BOUND
        );
        assert_eq!(payload["model_id"], model);
        assert_eq!(payload["policy_id"], policy);
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
    }

    #[test]
    fn agent_3735_unset_live_model_is_fail_closed_mock() {
        let _mock = GhostMeterSourceGuard::enter(false);
        assert_eq!(ghost_meter_source(), GHOST_METER_SOURCE_MOCK);
        assert_eq!(LIVE_MODEL_ENV, "SYMBOTREE_LIVE_MODEL");
        assert!(!ghost_gate_pass(26, 4.0 / 26.0));
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
    }

    #[test]
    fn agent_3735_live_label_is_opt_in_and_does_not_rewrite_mock_n() {
        let _live = GhostMeterSourceGuard::enter(true);
        assert_eq!(ghost_meter_source(), GHOST_METER_SOURCE_LIVE);
        let model = unique_session("agent-3735-live-model");
        let policy = unique_session("agent-3735-live-policy");
        let sample = observe_ghost_completion("code", "prompt", &model, &policy);
        assert_eq!(sample.source, GHOST_METER_SOURCE_LIVE);
        assert_eq!(sample.applied, 0);
        let mut payload = json!({"ok": true, "applied": 1});
        stamp_ghost_completion(&mut payload, &sample);
        assert_eq!(
            payload["ghost_completion"]["source"],
            GHOST_METER_SOURCE_LIVE
        );
        assert_eq!(payload["ghost_completion_source"], GHOST_METER_SOURCE_LIVE);
        assert_eq!(payload["ghost_applied"], 0);
        assert_eq!(
            payload["applied"], 1,
            "ghost must not clobber surgery applied"
        );
        drop(_live);
        let _mock = GhostMeterSourceGuard::enter(false);
        assert_eq!(ghost_meter_source(), GHOST_METER_SOURCE_MOCK);
        // Committed mock soak (n=26, hits=4) stays below the named floor.
        assert!(!ghost_gate_pass(26, 4.0 / 26.0));
        assert_eq!(crate::structured_refuse::ErrorId::ALL.len(), 20);
    }

    #[test]
    fn cache_4501_composite_key_changes_with_any_component() {
        let a = ghost_completion_key("code", "prompt", "model", "policy");
        let b = ghost_completion_key("codeX", "prompt", "model", "policy");
        let c = ghost_completion_key("code", "promptX", "model", "policy");
        let d = ghost_completion_key("code", "prompt", "modelX", "policy");
        let e = ghost_completion_key("code", "prompt", "model", "policyX");
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
        assert_ne!(a, e);
        assert_eq!(a, ghost_completion_key("code", "prompt", "model", "policy"));
        let p1 = surgery_ghost_prompt_digest("RawSQLExecution", "parameterized_query", None, None);
        let p2 = surgery_ghost_prompt_digest(
            "RawSQLExecution",
            "parameterized_query",
            Some("h"),
            Some(1),
        );
        assert_ne!(p1, p2);
    }
}
