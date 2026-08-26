//! SYMBODOC-3903 feature C: session-local FIFO of the last 8 successful
//! `pack_context` bodies, rewindable via `since=turn:N`.
//!
//! Distinct from `roam(since=H(S))`, docs `since`, `empty_delta_pack`, and
//! `docs_hs_registry`. Never stores `schema_prefix` (R4 / STREAM-304).
//!
//! Complexity: push/pop \(O(1)\); lookup \(O(K)=O(1)\) with \(K=8\);
//! space \(O(8\cdot|body|)\le 64\mathrm{k}\) tokens under the 8000 dispatch clamp.
//! Give up: infinite rewind, cross-session persistence.
//!
//! \(K=8\) is the acceptance window (\(T=9\) miss turn 1), not a Miller-proven
//! optimum. \(H(S)\) is the Merkle horizon digest, not Shannon entropy.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use crate::platform::{PackContextRequest, PlatformError, PACK_SCHEMA_PREFIX_REF};
use crate::structured_refuse::tool_refuse;

pub const RING_K: usize = 8;
const TURN_SINCE_MAX: u64 = 1_000_000;

#[derive(Debug, Clone)]
struct JournalEntry {
    turn_seq: u64,
    body: Value,
    stored_h_s: String,
    schema_ref: String,
}

struct SessionJournal {
    /// Next turn number to assign (1-based). Increments only on ok=true packs.
    next_seq: u64,
    ring: VecDeque<JournalEntry>,
}

impl SessionJournal {
    fn new() -> Self {
        Self {
            next_seq: 1,
            ring: VecDeque::with_capacity(RING_K),
        }
    }
}

fn registry() -> &'static Mutex<HashMap<String, SessionJournal>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, SessionJournal>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn session_key(req: &PackContextRequest) -> String {
    req.session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            req.world_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("default")
        .to_string()
}

/// D24: `turn:<unsigned>` or an all-digit token with \(1\le N\le 10^6\).
/// A 64-hex \(H(S)\) never matches (letters, or integer overflow / \(N>10^6\)).
pub fn parse_turn_since(since: Option<&str>) -> Option<u64> {
    let raw = since?.trim();
    if raw.is_empty() {
        return None;
    }
    let digits = if let Some(rest) = raw.strip_prefix("turn:") {
        rest
    } else if raw.chars().all(|c| c.is_ascii_digit()) {
        raw
    } else {
        return None;
    };
    if digits.is_empty() {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    (1..=TURN_SINCE_MAX).contains(&n).then_some(n)
}

pub fn live_h_s(req: &PackContextRequest) -> String {
    let key = session_key(req);
    if let Some(h) = crate::world::peek_live_h_s(&key) {
        return h;
    }
    if let Some(sid) = req
        .session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(h) = crate::world::peek_live_h_s(sid) {
            return h;
        }
        if let Some(h) = crate::symbodoc::peek_docs_h_s(sid) {
            return h;
        }
    }
    if let Some(wid) = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(h) = crate::world::peek_live_h_s(wid) {
            return h;
        }
        if let Some(h) = crate::symbodoc::peek_docs_h_s(wid) {
            return h;
        }
    }
    crate::symbodoc::peek_docs_h_s(&key).unwrap_or_default()
}

pub fn rewind(req: &PackContextRequest, n: u64) -> Result<Value, PlatformError> {
    let key = session_key(req);
    let hit = {
        let map = registry().lock().unwrap_or_else(|p| p.into_inner());
        map.get(&key)
            .and_then(|j| j.ring.iter().find(|e| e.turn_seq == n).cloned())
    };
    let Some(entry) = hit else {
        return Ok(turn_journal_miss(n));
    };
    let live = live_h_s(req);
    let stale = live != entry.stored_h_s;
    let mut body = entry.body;
    if let Some(obj) = body.as_object_mut() {
        obj.remove("schema_prefix");
        obj.insert("ok".into(), json!(true));
        obj.insert("turn_seq".into(), json!(n));
        obj.insert("stale".into(), json!(stale));
        obj.insert("stored_H_S".into(), json!(entry.stored_h_s));
        obj.insert("live_H_S".into(), json!(live));
        obj.insert("schema_ref".into(), json!(entry.schema_ref));
        obj.insert("turn_journal_hit".into(), json!(true));
    }
    Ok(body)
}

fn turn_journal_miss(n: u64) -> Value {
    let mut extras = Map::new();
    extras.insert("mcp_tools_new".into(), json!(0));
    extras.insert("turn_seq".into(), json!(n));
    extras.insert("turn_journal_hit".into(), json!(false));
    extras.insert("empty_delta".into(), json!(false));
    tool_refuse(
        "pack_context",
        "turn_journal_miss",
        "SYMBODOC-3903",
        format!("pack-reply journal has no turn {n} in the last {RING_K} successful packs"),
        json!({
            "action": "rewind_in_window",
            "next_call": {
                "tool": "pack_context",
                "since": format!("turn:{}", n.saturating_add(1).min(TURN_SINCE_MAX)),
                "note": "ring keeps the last 8 ok=true packs; out-of-window is a miss, not empty_delta"
            }
        }),
        extras,
    )
}

pub fn record_if_ok(req: &PackContextRequest, payload: &Value) {
    let ok = payload.get("ok").and_then(Value::as_bool).unwrap_or(true);
    if !ok {
        return;
    }
    let mut stored = payload.clone();
    let schema_ref = stored
        .get("schema_ref")
        .and_then(Value::as_str)
        .unwrap_or(PACK_SCHEMA_PREFIX_REF)
        .to_string();
    if let Some(obj) = stored.as_object_mut() {
        obj.remove("schema_prefix");
    }
    let stored_h_s = payload
        .get("H(S)")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| live_h_s(req));
    let key = session_key(req);
    let mut map = registry().lock().unwrap_or_else(|p| p.into_inner());
    let journal = map.entry(key).or_insert_with(SessionJournal::new);
    let turn_seq = journal.next_seq;
    journal.next_seq = journal.next_seq.saturating_add(1);
    journal.ring.push_back(JournalEntry {
        turn_seq,
        body: stored,
        stored_h_s,
        schema_ref,
    });
    while journal.ring.len() > RING_K {
        journal.ring.pop_front();
    }
}

#[cfg(test)]
pub(crate) fn peek_next_seq(session: &str) -> u64 {
    registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(session)
        .map(|j| j.next_seq)
        .unwrap_or(1)
}

#[cfg(test)]
pub(crate) fn peek_entry_has_schema_prefix(session: &str, turn: u64) -> Option<bool> {
    registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(session)
        .and_then(|j| j.ring.iter().find(|e| e.turn_seq == turn))
        .map(|e| e.body.get("schema_prefix").is_some())
}

#[cfg(test)]
mod parse_tests {
    use super::*;
    use crate::platform::{pack_context, PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS};
    use std::path::PathBuf;

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn docs_req(mode: &str, path: &str, session: &str) -> PackContextRequest {
        PackContextRequest {
            paths: vec![path.to_string()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: mode.into(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some(session.into()),
            cache: None,
            world_id: None,
            since: None,
            h_s: None,
            focus: vec!["docs:".into()],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    fn rewind(session: &str, since: &str) -> Value {
        let path = workspace_root()
            .join("samples/symbodoc/openapi-only.json")
            .to_string_lossy()
            .into_owned();
        let mut req = docs_req("comprehend", &path, session);
        req.since = Some(since.into());
        pack_context(req).expect("rewind")
    }

    #[test]
    fn parse_turn_colon_and_all_digit() {
        assert_eq!(parse_turn_since(Some("turn:3")), Some(3));
        assert_eq!(parse_turn_since(Some("8")), Some(8));
        assert_eq!(parse_turn_since(Some("1")), Some(1));
        assert_eq!(parse_turn_since(Some("1000000")), Some(1_000_000));
    }

    #[test]
    fn parse_rejects_hex_hs_and_out_of_range() {
        assert_eq!(parse_turn_since(Some("turn:0")), None);
        assert_eq!(parse_turn_since(Some("0")), None);
        assert_eq!(parse_turn_since(Some("1000001")), None);
        assert_eq!(parse_turn_since(Some("H(S)")), None);
        let hex64 = "a".repeat(64);
        assert_eq!(parse_turn_since(Some(&hex64)), None);
        let digits64 = "0".repeat(64);
        assert_eq!(parse_turn_since(Some(&digits64)), None);
        assert_eq!(parse_turn_since(None), None);
        assert_eq!(parse_turn_since(Some("turn:")), None);
    }

    #[test]
    fn turn_window_after_nine_packs() {
        let session = format!("symbodoc-3903-window-{}", std::process::id());
        let path = workspace_root()
            .join("samples/symbodoc/openapi-only.json")
            .to_string_lossy()
            .into_owned();
        for _ in 0..9 {
            let reply = pack_context(docs_req("comprehend", &path, &session)).expect("pack");
            assert_eq!(reply["ok"], true);
        }
        let miss = rewind(&session, "turn:1");
        assert_eq!(miss["ok"], false);
        assert_eq!(miss["refuse_code"], "turn_journal_miss");
        assert_ne!(miss["empty_delta"], true);
        for k in 2..=9 {
            let hit = rewind(&session, &format!("turn:{k}"));
            assert_eq!(hit["ok"], true, "turn {k}");
            assert_eq!(hit["turn_seq"], k);
            assert_eq!(hit["turn_journal_hit"], true);
            assert!(
                hit.get("schema_prefix").is_none(),
                "turn {k} must not replay schema_prefix"
            );
            assert!(hit["schema_ref"].as_str().is_some());
        }
        let digit = rewind(&session, "2");
        assert_eq!(digit["ok"], true);
        assert_eq!(digit["turn_seq"], 2);
    }

    #[test]
    fn rewind_does_not_increment_turn_seq() {
        let session = format!("symbodoc-3903-noinc-{}", std::process::id());
        let path = workspace_root()
            .join("samples/symbodoc/openapi-only.json")
            .to_string_lossy()
            .into_owned();
        pack_context(docs_req("comprehend", &path, &session)).expect("t1");
        let before = peek_next_seq(&session);
        let _ = rewind(&session, "turn:1");
        let after = peek_next_seq(&session);
        assert_eq!(before, after, "rewind must not increment turn_seq");
    }

    #[test]
    fn ok_false_is_not_journaled() {
        let session = format!("symbodoc-3903-refuse-{}", std::process::id());
        let path = workspace_root()
            .join("samples/symbodoc/openapi-only.json")
            .to_string_lossy()
            .into_owned();
        let mut req = docs_req("land", &path, &session);
        req.budget_tokens = Some(240);
        let refuse = pack_context(req).expect("forbidden");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "docs_forbidden_primitive");
        let miss = rewind(&session, "turn:1");
        assert_eq!(miss["ok"], false);
        assert_eq!(miss["refuse_code"], "turn_journal_miss");
    }

    #[test]
    fn docs_cite_ok_true_is_journaled() {
        use crate::symbodoc::extract_corpus;
        let session = format!("symbodoc-3903-cite-{}", std::process::id());
        let path = workspace_root()
            .join("samples/symbodoc/openapi-only.json")
            .to_string_lossy()
            .into_owned();
        let seed = pack_context(docs_req("comprehend", &path, &session)).expect("seed");
        assert_eq!(seed["ok"], true);
        let corpus = extract_corpus(std::slice::from_ref(&path)).expect("extract");
        let claim = corpus.claims.first().expect("claim");
        let mut req = docs_req("edit", &path, &session);
        req.hash = Some(claim.h_claim.clone());
        req.node_id = Some(claim.id);
        let cited = pack_context(req).expect("cite");
        assert_eq!(cited["ok"], true);
        assert_eq!(cited["docs_cite"], true);
        let hit = rewind(&session, "turn:2");
        assert_eq!(hit["ok"], true, "{hit}");
        assert_eq!(hit["docs_cite"], true);
    }

    #[test]
    fn first_pack_schema_prefix_not_stored() {
        let session = format!("symbodoc-3903-prefix-{}", std::process::id());
        let path = workspace_root()
            .join("samples/hello/hello.rs")
            .to_string_lossy()
            .into_owned();
        let mut req = docs_req("comprehend", &path, &session);
        req.focus.clear();
        let first = pack_context(req).expect("first");
        assert_eq!(first["ok"], true);
        assert!(
            first.get("schema_prefix").is_some(),
            "first pack emits prefix"
        );
        assert_eq!(peek_entry_has_schema_prefix(&session, 1), Some(false));
        let hit = rewind(&session, "turn:1");
        assert_eq!(hit["ok"], true);
        assert!(hit.get("schema_prefix").is_none());
        assert!(hit["schema_ref"].as_str().unwrap().contains("schema"));
    }

    #[test]
    fn hex_since_is_not_intercepted() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = cache_dir.path().join("3903-hex.db");
        let world_id = format!("symbodoc-3903-hex-{}", std::process::id());
        let root = workspace_root();
        let land = pack_context(PackContextRequest {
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
        })
        .expect("land");
        assert_eq!(land["ok"], true);
        assert_eq!(land["mode"], "land");
        let h_s = land["H(S)"].as_str().expect("H(S)").to_string();
        assert_eq!(h_s.len(), 64);
        let focus = land["hubs"][0]["path"].as_str().unwrap().to_string();
        let roam = pack_context(PackContextRequest {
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
            since: Some(h_s.clone()),
            h_s: None,
            focus: vec![focus],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        })
        .expect("roam");
        assert_eq!(roam["ok"], true);
        assert_eq!(roam["mode"], "roam");
        assert_ne!(
            roam.get("refuse_code").and_then(|v| v.as_str()),
            Some("turn_journal_miss")
        );
        assert!(h_s.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn rewind_after_evolve_delta_is_stale() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = cache_dir.path().join("3903-stale.db");
        let fixture_dir = tempfile::tempdir().unwrap();
        let world_id = format!("symbodoc-3903-stale-{}", std::process::id());
        let root = workspace_root();
        let land = pack_context(PackContextRequest {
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
        })
        .expect("land");
        assert_eq!(land["ok"], true);
        let mut focus = Vec::new();
        for i in 0..3 {
            let p = fixture_dir.path().join(format!("evolve_fix_{i}.rs"));
            std::fs::write(
                &p,
                format!("// evolve fixture {i}\npub fn f{i}() {{ let x = 1; }}\n"),
            )
            .unwrap();
            focus.push(p.to_string_lossy().into_owned());
        }
        let mut h_s = land["H(S)"].as_str().unwrap().to_string();
        let roam = pack_context(PackContextRequest {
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
            world_id: Some(world_id.clone()),
            since: Some(h_s.clone()),
            h_s: None,
            focus: focus.clone(),
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        })
        .expect("roam warm");
        assert_eq!(roam["ok"], true);
        if let Some(h) = roam["H(S)"].as_str() {
            h_s = h.to_string();
        }
        for (i, path) in focus.iter().enumerate() {
            std::fs::write(
                path,
                format!("// evolve fixture {i}\npub fn f{i}() {{ let x = 2; let y = 3; }}\n"),
            )
            .unwrap();
        }
        let changed = pack_context(PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "evolve".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: Some(h_s.clone()),
            h_s: None,
            focus,
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        })
        .expect("evolve");
        assert_eq!(changed["ok"], true);
        let h_s2 = changed["H(S)"].as_str().unwrap().to_string();
        assert_ne!(h_s2, land["H(S)"].as_str().unwrap());
        let evict_before_rewind = crate::world::peek_evict_b_snapshot(&world_id);
        let hit = rewind(&world_id, "turn:1");
        assert_eq!(hit["ok"], true, "{hit}");
        assert_eq!(hit["stale"], true, "live H(S) moved after evolve: {hit}");
        assert_eq!(hit["stored_H_S"], land["H(S)"]);
        assert_eq!(hit["live_H_S"], h_s2);
        let evict_after = crate::world::peek_evict_b_snapshot(&world_id);
        assert_eq!(evict_after, evict_before_rewind, "rewind must not Evict_B");
    }
}
