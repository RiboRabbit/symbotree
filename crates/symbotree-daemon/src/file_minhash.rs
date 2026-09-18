//! CACHE-4406 — file-level MinHash as **retrieval only**.
//!
//! WORLD-4010 §3.14 / §5 and CACHE-4400/4401: Graphify MinHash+band-LSH is
//! file-dedup without scipy. Steal the **job**, not the crate. `H_node` stays
//! ordered Merkle (CACHE-202). This sketch sits **beside** CACHE-4402 op-set
//! `aid`, never as `nodes.hash`, never as `execute_ast_surgery` address.
//!
//! Opt-in / fail-closed: `SYMBOTREE_FILE_MINHASH_RETRIEVAL=1`. CI default is
//! unset, so detect/rank return empty. Exact CTXPACK-4303 `hit` is unchanged.
//! `mcp_tools_new=0`. No SQLite table. No LSH crate.

use crate::structured_refuse::{tool_refuse, ErrorId, STRUCTURED_REFUSE_CLAIM_BOUND};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock};

pub const TICKET: &str = "CACHE-4406";
pub const EPIC: &str = "CACHE-4400";
pub const ROLE_RETRIEVAL_ONLY: &str = "retrieval_only";
pub const SKETCH_PREFIX: &str = "file_minhash_v1:";
pub const CLAIM_BOUND: &str = "minhash_retrieval_not_h_node_identity";
pub const RETRIEVAL_FLAG: &str = "SYMBOTREE_FILE_MINHASH_RETRIEVAL";
pub const NUM_HASHES: usize = 32;
pub const BANDS: usize = 8;
pub const ROWS_PER_BAND: usize = 4;
pub const JACCARD_FLOOR: f64 = 0.5;
const LEDGER_CAP: usize = 256;
const DOMAIN: &[u8] = b"symbotree/cache-4406/file-minhash/v1";

pub const FIXTURE_REL: &str =
    "docs/project-files/20-semcache/CACHE-4406-file-dedup-fixture-corpus.jsonl";
pub const SCHEMA_REL: &str = "docs/project-files/20-semcache/CACHE-4406-file-minhash-schema.json";

/// File sketch. Distinct type from [`symbotree_core::NodeHash`] — no conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMinHashSketch {
    signature: [u64; NUM_HASHES],
}

impl FileMinHashSketch {
    pub fn from_source(source: &str) -> Self {
        let toks = unique_tokens(source);
        let mut signature = [u64::MAX; NUM_HASHES];
        if toks.is_empty() {
            return Self { signature };
        }
        for (perm, slot) in signature.iter_mut().enumerate() {
            let perm_i = perm as u32;
            let mut best = u64::MAX;
            for token in &toks {
                let hashed = hash_token(perm_i, token);
                if hashed < best {
                    best = hashed;
                }
            }
            *slot = best;
        }
        Self { signature }
    }

    /// Wire form. Never a 64-char Merkle `H_node`.
    pub fn encode(&self) -> String {
        let mut hex_out = String::with_capacity(SKETCH_PREFIX.len() + NUM_HASHES * 16);
        hex_out.push_str(SKETCH_PREFIX);
        for slot in self.signature {
            hex_out.push_str(&format!("{slot:016x}"));
        }
        hex_out
    }

    pub fn band_keys(&self) -> Vec<String> {
        let mut keys = Vec::with_capacity(BANDS);
        for band in 0..BANDS {
            let start = band * ROWS_PER_BAND;
            let mut hasher = Sha256::new();
            hasher.update(DOMAIN);
            hasher.update(b"band");
            hasher.update([band as u8]);
            for slot in &self.signature[start..start + ROWS_PER_BAND] {
                hasher.update(slot.to_le_bytes());
            }
            let digest = hasher.finalize();
            keys.push(format!("band:{band}:{}", hex::encode(&digest[..8])));
        }
        keys
    }

    pub fn shares_band(&self, other: &Self) -> bool {
        let left_keys = self.band_keys();
        let right_keys = other.band_keys();
        left_keys
            .iter()
            .zip(right_keys.iter())
            .any(|(left, right)| left == right)
    }

    pub fn estimated_jaccard(&self, other: &Self) -> f64 {
        let matched = self
            .signature
            .iter()
            .zip(other.signature.iter())
            .filter(|(a, b)| a == b)
            .count();
        matched as f64 / NUM_HASHES as f64
    }

    pub fn role(&self) -> &'static str {
        ROLE_RETRIEVAL_ONLY
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearDupHit {
    pub left_path: String,
    pub right_path: String,
    pub estimated_jaccard: f64,
    pub shared_bands: usize,
    pub role: &'static str,
}

fn unique_tokens(source: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let chars: Vec<char> = source.chars().collect();
    let mut idx = 0usize;
    while idx < chars.len() {
        let ch = chars[idx];
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = idx;
            idx += 1;
            while idx < chars.len() {
                let nxt = chars[idx];
                if nxt.is_ascii_alphanumeric() || nxt == '_' {
                    idx += 1;
                } else {
                    break;
                }
            }
            tokens.insert(chars[start..idx].iter().collect());
        } else {
            idx += 1;
        }
    }
    tokens
}

fn hash_token(perm: u32, token: &str) -> u64 {
    let mut hasher = Sha256::new();
    hasher.update(DOMAIN);
    hasher.update(perm.to_le_bytes());
    hasher.update(token.as_bytes());
    let digest = hasher.finalize();
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(buf)
}

pub fn retrieval_enabled() -> bool {
    matches!(std::env::var(RETRIEVAL_FLAG), Ok(v) if v == "1")
}

pub fn is_file_minhash_sketch(hash: &str) -> bool {
    hash.trim().starts_with(SKETCH_PREFIX)
}

/// Asserted refuse: a MinHash sketch is not a surgery `hash`.
pub fn refuse_as_surgery_hash(hash: &str) -> Option<Value> {
    if is_file_minhash_sketch(hash) {
        Some(surgery_refuse(hash))
    } else {
        None
    }
}

pub fn surgery_refuse(hash: &str) -> Value {
    let mut extras = Map::new();
    extras.insert("applied".into(), json!(0));
    extras.insert("persisted".into(), json!(false));
    extras.insert("file_minhash_role".into(), json!(ROLE_RETRIEVAL_ONLY));
    extras.insert("file_minhash_claim_bound".into(), json!(CLAIM_BOUND));
    extras.insert("file_minhash_ticket".into(), json!(TICKET));
    extras.insert(
        "hash_preview".into(),
        json!(hash.chars().take(32).collect::<String>()),
    );
    extras.insert(
        "structured_claim_bound".into(),
        json!(STRUCTURED_REFUSE_CLAIM_BOUND),
    );
    tool_refuse(
        "execute_ast_surgery",
        ErrorId::StaleHash.as_str(),
        TICKET,
        "CACHE-4406: file MinHash is retrieval only; not H_node / nodes.hash / surgery address",
        json!({
            "action": "observe_then_bind_h_node_and_node_id",
            "next_call": {
                "tool": "query_ast_node",
                "note": "CACHE-4406 / CACHE-4401 D1: identity is H_node+node_id. MinHash/LSH/SimHash must not type-pun into execute_ast_surgery hash."
            }
        }),
        extras,
    )
}

/// Fail-closed detect. Empty unless `SYMBOTREE_FILE_MINHASH_RETRIEVAL=1`.
pub fn detect_near_duplicate_files(files: &[(String, String)]) -> Vec<NearDupHit> {
    if !retrieval_enabled() {
        return Vec::new();
    }
    detect_near_duplicate_files_unchecked(files)
}

/// Algorithm body (lockstep / tests). Does not stamp `session_pack_reuse`.
pub fn detect_near_duplicate_files_unchecked(files: &[(String, String)]) -> Vec<NearDupHit> {
    let sketches: Vec<(String, FileMinHashSketch)> = files
        .iter()
        .map(|(path, source)| (path.clone(), FileMinHashSketch::from_source(source)))
        .collect();
    let mut hits = Vec::new();
    for i in 0..sketches.len() {
        for j in (i + 1)..sketches.len() {
            let left = &sketches[i];
            let right = &sketches[j];
            if left.0 == right.0 {
                continue;
            }
            let jac = left.1.estimated_jaccard(&right.1);
            if jac < JACCARD_FLOOR {
                continue;
            }
            let left_keys = left.1.band_keys();
            let right_keys = right.1.band_keys();
            let shared = left_keys
                .iter()
                .zip(right_keys.iter())
                .filter(|(a, b)| a == b)
                .count();
            if shared == 0 {
                continue;
            }
            hits.push(NearDupHit {
                left_path: left.0.clone(),
                right_path: right.0.clone(),
                estimated_jaccard: jac,
                shared_bands: shared,
                role: ROLE_RETRIEVAL_ONLY,
            });
        }
    }
    hits
}

/// Pack-candidate ranking. Empty unless retrieval is opted in. Never a `hit`.
pub fn rank_pack_candidates(query_source: &str, files: &[(String, String)]) -> Vec<(String, f64)> {
    if !retrieval_enabled() {
        return Vec::new();
    }
    rank_pack_candidates_unchecked(query_source, files)
}

pub fn rank_pack_candidates_unchecked(
    query_source: &str,
    files: &[(String, String)],
) -> Vec<(String, f64)> {
    let query = FileMinHashSketch::from_source(query_source);
    let mut ranked: Vec<(String, f64)> = files
        .iter()
        .map(|(path, source)| {
            let sketch = FileMinHashSketch::from_source(source);
            (path.clone(), query.estimated_jaccard(&sketch))
        })
        .filter(|(_, jac)| *jac >= JACCARD_FLOOR)
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    ranked
}

fn band_ledger() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static LEDGER: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    LEDGER.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Band-LSH insert. No-op when retrieval is off. Never writes `nodes.hash`.
pub fn index_insert(path: &str, sketch: &FileMinHashSketch) {
    if !retrieval_enabled() {
        return;
    }
    let mut g = band_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if g.len() >= LEDGER_CAP {
        g.clear();
    }
    for key in sketch.band_keys() {
        let entry = g.entry(key).or_default();
        if !entry.iter().any(|p| p == path) {
            entry.push(path.to_string());
        }
    }
}

pub fn index_query(sketch: &FileMinHashSketch) -> Vec<String> {
    if !retrieval_enabled() {
        return Vec::new();
    }
    let g = band_ledger()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut paths: Vec<String> = Vec::new();
    for key in sketch.band_keys() {
        if let Some(members) = g.get(&key) {
            for path in members {
                if !paths.iter().any(|p| p == path) {
                    paths.push(path.clone());
                }
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allowlist::AUTONOMY_EDGE_TOOLS;
    use crate::mcp::mcp_tools;
    use crate::mission_compiler::{
        compile_mission, playbook_fingerprints_match_sidecar, MissionGoal,
        MATURITY_CONTENT_HASH_PIN, MATURITY_SHA256_PIN, MAX_PLAYBOOKS,
        PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    };
    use crate::playbook_observation::repo_root_from_daemon;
    use serde_json::Value;
    use std::collections::BTreeSet;
    use std::sync::{Mutex, OnceLock};
    use symbotree_core::hash::{rehash_node, structural_hash_of};
    use symbotree_core::{AstNode, NodeHash};

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    struct RetrievalFlagGuard {
        prev: Option<String>,
    }

    impl RetrievalFlagGuard {
        fn set(value: Option<&str>) -> Self {
            let prev = std::env::var(RETRIEVAL_FLAG).ok();
            match value {
                Some(v) => std::env::set_var(RETRIEVAL_FLAG, v),
                None => std::env::remove_var(RETRIEVAL_FLAG),
            }
            Self { prev }
        }
    }

    impl Drop for RetrievalFlagGuard {
        fn drop(&mut self) {
            match self.prev.take() {
                Some(v) => std::env::set_var(RETRIEVAL_FLAG, v),
                None => std::env::remove_var(RETRIEVAL_FLAG),
            }
        }
    }

    fn fixture_rows() -> Vec<Value> {
        let text = std::fs::read_to_string(repo_root_from_daemon().join(FIXTURE_REL)).unwrap();
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).expect("fixture json"))
            .collect()
    }

    fn fixture_source(id: &str) -> String {
        fixture_rows()
            .into_iter()
            .find(|row| row["id"] == id)
            .and_then(|row| row["source"].as_str().map(str::to_string))
            .expect("fixture id")
    }

    fn leaf(kind: &str, text: &str) -> AstNode {
        let mut node = AstNode {
            id: 0,
            kind: kind.to_string(),
            start_byte: 0,
            end_byte: text.len(),
            start_row: 0,
            start_column: 0,
            end_row: 0,
            end_column: text.len(),
            named: true,
            children: Vec::new(),
            hash: NodeHash::default(),
            content_hash: NodeHash::default(),
        };
        rehash_node(&mut node, Some(text));
        node
    }

    fn parent(kind: &str, children: Vec<AstNode>) -> AstNode {
        let mut node = AstNode {
            id: 0,
            kind: kind.to_string(),
            start_byte: 0,
            end_byte: 0,
            start_row: 0,
            start_column: 0,
            end_row: 0,
            end_column: 0,
            named: true,
            children,
            hash: NodeHash::default(),
            content_hash: NodeHash::default(),
        };
        rehash_node(&mut node, None);
        node
    }

    #[test]
    fn cache_4406_sketch_is_tagged_retrieval_not_h_node() {
        let source = fixture_source("near-a");
        let sketch = FileMinHashSketch::from_source(&source);
        let encoded = sketch.encode();
        assert!(encoded.starts_with(SKETCH_PREFIX));
        assert_eq!(sketch.role(), ROLE_RETRIEVAL_ONLY);
        assert_ne!(encoded.len(), 64, "must not look like Merkle hex");
        assert!(is_file_minhash_sketch(&encoded));
        assert!(!is_file_minhash_sketch("deadbeef"));
        let merkle = NodeHash::from_bytes(source.as_bytes());
        assert_ne!(encoded, merkle.0);
        assert!(!encoded.starts_with(&merkle.0));
    }

    #[test]
    fn cache_4406_near_dup_fixture_shares_bands_not_identity() {
        let a = fixture_source("near-a");
        let b = fixture_source("near-b");
        assert_ne!(a, b);
        let sa = FileMinHashSketch::from_source(&a);
        let sb = FileMinHashSketch::from_source(&b);
        assert!(sa.shares_band(&sb));
        assert!(sa.estimated_jaccard(&sb) >= JACCARD_FLOOR);
        assert_ne!(sa.encode(), sb.encode());
        let ha = NodeHash::from_bytes(a.as_bytes());
        let hb = NodeHash::from_bytes(b.as_bytes());
        assert_ne!(ha, hb, "byte content differs so content digest differs");
        let hits = detect_near_duplicate_files_unchecked(&[("a.py".into(), a), ("b.py".into(), b)]);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].role, ROLE_RETRIEVAL_ONLY);
    }

    #[test]
    fn cache_4406_reorder_is_retrieval_not_minhash_identity() {
        let a = fixture_source("near-a");
        let reordered = fixture_source("reorder-ba");
        let sa = FileMinHashSketch::from_source(&a);
        let sr = FileMinHashSketch::from_source(&reordered);
        assert_eq!(
            sa.encode(),
            sr.encode(),
            "token-set MinHash is order-insensitive; still not H_node"
        );
        assert!(is_file_minhash_sketch(&sa.encode()));
        let ab = parent("expr", vec![leaf("identifier", "a"), leaf("integer", "1")]);
        let ba = parent("expr", vec![leaf("integer", "1"), leaf("identifier", "a")]);
        assert_ne!(
            ab.hash, ba.hash,
            "CACHE-202 H_node stays child-order sensitive"
        );
        assert_ne!(structural_hash_of("expr", &ab.children), ba.hash);
    }

    #[test]
    fn cache_4406_refuse_as_surgery_hash_check_exists() {
        let sketch = FileMinHashSketch::from_source(&fixture_source("near-a"));
        let encoded = sketch.encode();
        let refuse = refuse_as_surgery_hash(&encoded).expect("check must exist");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["applied"], 0);
        assert_eq!(refuse["refuse_code"], "stale_hash");
        assert_eq!(refuse["ticket"], TICKET);
        assert_eq!(refuse["file_minhash_role"], ROLE_RETRIEVAL_ONLY);
        assert_eq!(refuse["file_minhash_claim_bound"], CLAIM_BOUND);
        assert_eq!(refuse["mcp_tools_new"], 0);
        assert!(refuse_as_surgery_hash("cafebabe").is_none());
    }

    #[test]
    fn cache_4406_default_retrieval_is_fail_closed() {
        let _lock = env_lock().lock().unwrap_or_else(|p| p.into_inner());
        let _guard = RetrievalFlagGuard::set(None);
        assert!(!retrieval_enabled());
        let a = fixture_source("near-a");
        let b = fixture_source("near-b");
        let files = vec![("a.py".into(), a.clone()), ("b.py".into(), b)];
        assert!(detect_near_duplicate_files(&files).is_empty());
        assert!(rank_pack_candidates(&a, &files).is_empty());
        let sketch = FileMinHashSketch::from_source(&a);
        index_insert("a.py", &sketch);
        assert!(index_query(&sketch).is_empty());
    }

    #[test]
    fn cache_4406_opt_in_detect_and_rank_do_not_stamp_hit() {
        let _lock = env_lock().lock().unwrap_or_else(|p| p.into_inner());
        let _guard = RetrievalFlagGuard::set(Some("1"));
        assert!(retrieval_enabled());
        let a = fixture_source("near-a");
        let b = fixture_source("near-b");
        let files = vec![("a.py".into(), a.clone()), ("b.py".into(), b.clone())];
        let hits = detect_near_duplicate_files(&files);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].role, ROLE_RETRIEVAL_ONLY);
        let ranked = rank_pack_candidates(&a, &files);
        assert!(!ranked.is_empty());
        assert!(ranked.iter().all(|(p, _)| p == "a.py" || p == "b.py"));
        let sa = FileMinHashSketch::from_source(&a);
        index_insert("a.py", &sa);
        let found = index_query(&sa);
        assert!(found.iter().any(|p| p == "a.py"));
    }

    #[test]
    fn cache_4406_catalog_sidecar_rails_byte_stable() {
        assert!(playbook_catalog_len_local() <= MAX_PLAYBOOKS);
        assert_eq!(playbook_catalog_len_local(), 20);
        let sidecar_path = repo_root_from_daemon().join(PLAYBOOKS_FINGERPRINT_SIDECAR_REL);
        let committed: Value =
            serde_json::from_str(&std::fs::read_to_string(sidecar_path).unwrap()).unwrap();
        assert!(playbook_fingerprints_match_sidecar(&committed));
        assert_eq!(committed["catalog_size"], 20);
        assert_eq!(committed["ticket"], "AGENT-3742");
        let tools = mcp_tools();
        let names: BTreeSet<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert!(!names.contains("god_nodes"));
        assert!(!names.contains("query_graph"));
        assert!(!names.contains("fuzzy_cache"));
        assert!(!names.contains("semantic_search"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.next_calls[0].tool, "query_ast_node");
        assert_eq!(job_a.next_calls[1].arguments["mode"], "edit");
        assert!(!job_a.q.q_tiebreak_applied);
        assert_eq!(job_a.mcp_tools_new, 0);
        assert_eq!(job_a.maturity_sha256_pin, MATURITY_SHA256_PIN);
        assert_eq!(
            job_a.to_json()["maturity_pin_content_hash"],
            MATURITY_CONTENT_HASH_PIN
        );

        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_eq!(connect.playbook_id, Some("world_navigate"));
        assert_eq!(connect.next_calls[0].tool, "query_ast_node");
        assert_eq!(connect.next_calls[1].tool, "query_ast_node");
        assert_eq!(connect.next_calls[2].arguments["mode"], "travel");
    }

    fn playbook_catalog_len_local() -> usize {
        crate::mission_compiler::playbook_catalog_len()
    }

    #[cfg(not(feature = "public-edge"))]
    #[test]
    fn cache_4406_execute_ast_surgery_refuses_minhash_hash() {
        crate::parse_epoch::reset_parse_epoch_ledger();
        let sketch = FileMinHashSketch::from_source(&fixture_source("near-a"));
        let encoded = sketch.encode();
        assert!(refuse_as_surgery_hash(&encoded).is_some());
        let surgery =
            crate::platform::execute_ast_surgery(crate::platform::ExecuteAstSurgeryRequest {
                bound_path: None,
                node_id: None,
                hash: Some(encoded),
                intent_json: None,
                target_name: "alpha_cache4406".into(),
                replacement_kind: "parameterized_query".into(),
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
            })
            .expect("structured refuse");
        assert_eq!(surgery["ok"], false, "{surgery}");
        assert_eq!(surgery["applied"], 0, "{surgery}");
        assert_eq!(surgery["refuse_code"], "stale_hash", "{surgery}");
        assert_eq!(surgery["ticket"], TICKET, "{surgery}");
        assert_eq!(
            surgery["file_minhash_role"], ROLE_RETRIEVAL_ONLY,
            "{surgery}"
        );
        assert!(!surgery.to_string().contains("\"applied\":1"), "{surgery}");
    }
}
