//! KERNEL-4201 `one_parse_per_epoch` + KERNEL-4202 `bound_path_private`.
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
//! Ponytail: process-local `Mutex<HashMap>` like the existing warm-tree LRU.
//! Ceiling: not durable across processes; upgrade = 4205 `digest_id` +
//! `get_session` control plane. KERNEL-4204 froze Fluency apply `next_call`
//! as `node_id`+`hash` (never `path`); `apply_path_forbidden` /
//! `bound_path_unresolved` alias `capability_denied` / `epoch_mismatch`.

use serde_json::{json, Value};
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
}

/// Test isolation: drop process-local counters.
pub fn reset_parse_epoch_ledger() {
    if let Ok(mut g) = ledger().lock() {
        g.clear();
    }
    if let Ok(mut g) = epoch_path_map().lock() {
        g.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated_key(digest: &str) -> ParseEpochKey {
        reset_parse_epoch_ledger();
        ParseEpochKey::new(
            "samples/hello/hello.py",
            contract_query(),
            epoch_id_query("kernel-4201-unit", "symbotree-stream-schema-v1"),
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
        reset_parse_epoch_ledger();
        let file = "samples/hello/hello.py";
        let contract = contract_pack("comprehend");
        let e80 = epoch_id("s", "symbotree-stream-schema-v1", 80.0);
        let e40 = epoch_id("s", "symbotree-stream-schema-v1", 40.0);
        let k80 = ParseEpochKey::new(file, &contract, &e80, "d");
        let k40 = ParseEpochKey::new(file, &contract, &e40, "d");
        assert_eq!(record_parse(&k80), 1);
        assert_eq!(record_parse(&k40), 1);
        assert_ne!(e80, e40);
    }

    #[test]
    fn epoch_paths_are_the_boundpath_factory_input() {
        reset_parse_epoch_ledger();
        let epoch = epoch_id("s", "symbotree-stream-schema-v1", 80.0);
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
        reset_parse_epoch_ledger();
        let epoch = epoch_id("s", "symbotree-stream-schema-v1", 80.0);
        note_epoch_path(&epoch, "samples/intent/raw_sql.rs");
        let bound = BoundPath::try_from_epoch(&epoch, "samples/intent/raw_sql.rs").expect("noted");
        assert_eq!(bound.as_str(), "samples/intent/raw_sql.rs");
        assert!(
            BoundPath::try_from_noted("samples/intent/raw_sql.rs").is_ok(),
            "union factory must see the path just noted"
        );
        assert_eq!(
            BoundPath::try_from_epoch(&epoch, "/etc/passwd"),
            Err(BoundPathError::NotInEpoch {
                epoch: epoch.clone(),
                path: "/etc/passwd".into(),
            })
        );
        assert_eq!(
            BoundPath::try_from_noted("/etc/passwd"),
            Err(BoundPathError::NotNoted {
                path: "/etc/passwd".into(),
            })
        );
    }

    #[test]
    fn bound_path_missing_epoch_list_refuses() {
        reset_parse_epoch_ledger();
        assert!(all_epoch_paths().is_empty());
        assert_eq!(
            BoundPath::try_from_epoch(KERNEL_4202_APPLY_EPOCH, "a.rs"),
            Err(BoundPathError::NotInEpoch {
                epoch: KERNEL_4202_APPLY_EPOCH.into(),
                path: "a.rs".into(),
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
    }
}
