//! WORLD-4004 — Prediction-Error Gossip (PEG), not chat.
//!
//! On evolve/merge, each agent emits a site-addressed surprise residue
//! \(\varepsilon\) (or a pointer to one already on the WORLD-4002 ledger)
//! iff the live \(H_v\) diverges from its predictor \(\hat H_v\) by more
//! than a frozen \(\tau\), or a new \(\varepsilon\) just landed. Peers pull
//! by roaming that FILE. Overlapping writes still refuse under WORLD-3605.
//!
//! [Cognitive Neuroscientist]: mechanism = **predictive processing** (cortex
//! transmits prediction error, not the full sensory stream) + **stigmergy**
//! (coordination via environment traces, not messages). Borrowed property:
//! **bandwidth**. Engineering: write \(O(1)\) STREAM summaries at surprising
//! loci; peers `roam(focus=file)`. We did **not** implement cortex.
//!
//! [Out-of-the-Box / ADR D4]: the constraint is the feature. Chat
//! \(C=K(K-1)m\) is quadratic and at \(K=8\) fails W6 (\(T=56.8>16.67\)).
//! PEG \(\mathbb{E}C=Kpse\) is linear and at default \(p=0.25\) meets W6
//! (\(T=13.28\le 16.67\)). Do not put a chat bus next to Fluency.
//!
//! Distance (this ticket; Hess/NLI is WORLD-4006):
//! \[
//! d(H_v,\hat H_v)=\mathbf{1}[H_{\mathrm{node}}\ne\hat H]
//! +\mathbf{1}[c\ne\hat c]
//! +\mathbf{1}[H(\varepsilon)\ne\hat H(\varepsilon)]
//! \in\{0,1,2,3\}
//! \]
//! Frozen \(\tau=0\): any coordinate mismatch is surprise. First observation
//! with no predictor **sets the prior** (\(d=0\)) and does not gossip the
//! full state. Independent of COGARCH-3511 adaptive \(\tau\).
//!
//! Complexity:
//! - decide emit: \(O(1)\) after \(O(1)\) expected predictor lookup
//! - watch scan: \(O(|\mathrm{watch}|)\); \(|\mathrm{watch}|\le md=64\)
//! - PEG write: \(O(1)\) amortized (4002 append)
//! - chat (forbidden): \(\Theta(K^2 m)\)
//! - RAM: \(O(|\mathrm{watch}|)\) predictors; disk remains \(O(E)\)
//!
//! No new MCP tool / `pack_context` mode (`mcp_tools_new=0`).

use crate::agent_leases::{admit_write, locus_covered, AdmitDecision, LeaseRefuseReason};
use crate::e3_crdt::tenant_partition;
use crate::engram_ledger::{
    append_engram, count_summary_tokens, load_last, EngramAppendRequest, TOKENIZER_ID,
};
use crate::engram_replay::{select_archetype_loci, AtlasLocus, ENGRAM_E, QUOTIENT_M, REPLAY_D};
use crate::world_commit::{LeaseRecord, WORLD_COMMIT_SCHEMA};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PEG_TICKET: &str = "WORLD-4004";
pub const PEG_CLAIM_BOUND: &str = "peg_linear_not_chat_quadratic_lease_gated_tau_frozen_watch_O_md";
/// Frozen surprise threshold. Hamming on the \((H_{\mathrm{node}},c,H(\varepsilon))\)
/// triple; any mismatch is surprise. Not fitted online. Not 3511 adaptive \(\tau\).
pub const PEG_TAU: u32 = 0;
/// Stated surprise rate (WORLD-4001 estimator; not fitted here).
pub const PEG_SURPRISE_P: f64 = 0.25;
/// Stated touched sites per agent per round.
pub const TOUCHED_SITES: usize = 4;
/// All-to-all chat message size (forbidden as the team protocol).
pub const CHAT_MSG_TOKENS: usize = 400;
/// Stated communication bandwidth (token-units per work-unit).
pub const COMM_BANDWIDTH: f64 = 500.0;
/// WORLD-3606 work-unit model (estimator; not live wall-clock).
pub const WORK_UNITS_PER_AGENT: f64 = 10.0;
pub const STRAGGLER_OVERHEAD: f64 = 2.0;
pub const W6_EFFICIENCY: f64 = 0.6;
/// Watch-set cap: reuse \(\Lambda_{\mathrm{hot}}\) bound \(m\cdot d=64\). Never \(O(E)\).
pub const WATCH_CAP: usize = QUOTIENT_M * REPLAY_D;
/// MC reconfirm (WORLD-4001 seed; do not retune).
pub const MC_ROUNDS: usize = 2000;
pub const MC_SEED: u64 = 4000;
/// Slack on MC vs closed form (WORLD-4001: rel < 8%).
pub const B4_MC_REL_SLACK: f64 = 0.08;

const _: () = {
    assert!(WATCH_CAP == 64);
    assert!(PEG_TAU == 0);
    assert!(ENGRAM_E == 80);
    assert!(CHAT_MSG_TOKENS == 400);
};

/// Locus key: \(H_{\mathrm{node}}\) **and** `node_id` (4002 A12 non-regress).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LocusKey {
    pub h_node: String,
    pub node_id: Option<u64>,
}

/// Compact last-seen predictor \(\hat H_v\) (outside write lease; read may be wider).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Predictor {
    pub h_node: String,
    pub content_hash: String,
    pub h_eps: String,
    pub seq: u64,
}

/// Live observation at a watched locus (no source bytes).
#[derive(Debug, Clone)]
pub struct LiveObservation {
    pub key: LocusKey,
    pub path: String,
    pub h_node: String,
    pub content_hash: String,
    pub h_eps: String,
    pub seq: u64,
    pub summary_tokens: usize,
}

/// \(O(|\mathrm{watch}|)\) predictor map. Lookup \(O(1)\) expected. No `predict_all`.
#[derive(Debug, Clone, Default)]
pub struct PredictorMap {
    inner: HashMap<LocusKey, Predictor>,
}

impl PredictorMap {
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn get(&self, key: &LocusKey) -> Option<&Predictor> {
        self.inner.get(key)
    }

    /// Insert with watch-cap. Refuses growth past [`WATCH_CAP`] (not \(O(E)\)).
    #[allow(clippy::result_large_err)]
    pub fn insert(&mut self, key: LocusKey, pred: Predictor) -> Result<(), PegHonesty> {
        if !self.inner.contains_key(&key) && self.inner.len() >= WATCH_CAP {
            return Err(PegHonesty::refuse(
                "watch_cap_exceeded",
                format!("predictor map cap {WATCH_CAP}; refuse unbounded RAM"),
            ));
        }
        self.inner.insert(key, pred);
        Ok(())
    }
}

fn predictor_store() -> &'static Mutex<HashMap<String, PredictorMap>> {
    static STORE: OnceLock<Mutex<HashMap<String, PredictorMap>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn store_key(world_id: &str, agent_id: &str) -> String {
    format!("{world_id}::{agent_id}")
}

/// Test helper: drop predictors for a world (does not load the ledger).
pub fn reset_predictors_for_test(world_id: &str) {
    let mut g = predictor_store().lock().unwrap_or_else(|p| p.into_inner());
    g.retain(|k, _| !k.starts_with(&format!("{world_id}::")));
}

/// Additive evolve/merge honesty. Old replies without `peg_*` still parse.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PegHonesty {
    pub ok: bool,
    pub ticket: String,
    pub claim_bound: String,
    pub schema: String,
    pub mcp_tools_new: u32,
    pub peg_emitted: usize,
    pub peg_tokens: usize,
    pub peg_surprise_p: f64,
    pub peg_tau: u32,
    pub peg_refused_out_of_lease: usize,
    pub peg_cross_tenant_refused: usize,
    pub peg_appended: usize,
    pub peg_pointer_only: usize,
    pub never_reland: bool,
    #[serde(rename = "chat_used")]
    pub chat_used: bool,
    pub watch_len: usize,
    pub watch_cap: usize,
    pub watch_capped: bool,
    pub peg_focus_hints: Vec<String>,
    pub refuse_code: Option<String>,
    pub reason: String,
    pub tokenizer: String,
    pub cross_tenant_leakage: u64,
    pub peg_fits_linear: bool,
}

impl Default for PegHonesty {
    fn default() -> Self {
        Self {
            ok: true,
            ticket: PEG_TICKET.into(),
            claim_bound: PEG_CLAIM_BOUND.into(),
            schema: WORLD_COMMIT_SCHEMA.into(),
            mcp_tools_new: 0,
            peg_emitted: 0,
            peg_tokens: 0,
            peg_surprise_p: PEG_SURPRISE_P,
            peg_tau: PEG_TAU,
            peg_refused_out_of_lease: 0,
            peg_cross_tenant_refused: 0,
            peg_appended: 0,
            peg_pointer_only: 0,
            never_reland: true,
            chat_used: false,
            watch_len: 0,
            watch_cap: WATCH_CAP,
            watch_capped: false,
            peg_focus_hints: vec![],
            refuse_code: None,
            reason: String::new(),
            tokenizer: TOKENIZER_ID.into(),
            cross_tenant_leakage: 0,
            peg_fits_linear: true,
        }
    }
}

impl PegHonesty {
    pub fn refuse(code: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            ok: false,
            refuse_code: Some(code.into()),
            reason: reason.into(),
            chat_used: false,
            never_reland: true,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone)]
pub struct PegReport {
    pub honesty: PegHonesty,
}

pub struct PegRequest<'a> {
    pub root: &'a Path,
    pub world_id: &'a str,
    pub agent_id: &'a str,
    pub caller_tenant_world: Option<&'a str>,
    pub atlas: &'a [AtlasLocus],
    pub leases: &'a [LeaseRecord],
    pub git_sha: &'a str,
    pub h_s: &'a str,
    pub now: u64,
    pub dry_run: bool,
}

/// Closed form \(C_{\mathrm{chat}}(K)=K(K-1)m\).
pub fn c_chat(k: usize, m: usize) -> usize {
    k.saturating_mul(k.saturating_sub(1)).saturating_mul(m)
}

/// Closed form \(\mathbb{E}[C_{\mathrm{PEG}}]=K\cdot p\cdot s\cdot e\).
pub fn c_peg_expected(k: usize, p: f64, s: usize, e: usize) -> f64 {
    (k as f64) * p * (s as f64) * (e as f64)
}

/// Amdahl + communication (WORLD-4001 estimator; not live Cursor swarm).
pub fn wall_clock_with_comm(k: usize, comm_tokens: f64) -> (f64, f64, bool) {
    let solo = (k as f64) * WORK_UNITS_PER_AGENT;
    let compute = WORK_UNITS_PER_AGENT + STRAGGLER_OVERHEAD;
    let t = compute + comm_tokens / COMM_BANDWIDTH;
    let bound = if k == 0 {
        f64::INFINITY
    } else {
        solo / (W6_EFFICIENCY * k as f64)
    };
    (t, bound, t <= bound + 1e-9)
}

/// Chat as a team protocol is refused. Never used.
pub fn refuse_chat_protocol() -> PegHonesty {
    let mut h = PegHonesty::refuse(
        "chat_protocol_forbidden",
        "ADR D4: PEG not chat; all-to-all transcript is not the team protocol",
    );
    h.chat_used = false;
    h
}

/// Unbounded "predict every hub trail" API — refused (4003 forbade unbounded \(\Lambda\)).
pub fn predict_all(_root: &Path, _world_id: &str) -> PegHonesty {
    PegHonesty::refuse(
        "predict_all_refused",
        "predictor map is O(|watch|) not O(E); refuse predict_all",
    )
}

/// STREAM residue of exactly `e` `approx_cl100k_offline` tokens (B4 fixture).
pub fn residue_stream(tag: &str, e: usize) -> String {
    let mut parts: Vec<String> = vec!["op[peg]".into(), format!("ident[{tag}]")];
    let mut i = 0usize;
    loop {
        let s = parts.join(" ");
        let n = count_summary_tokens(&s);
        if n == e {
            return s;
        }
        if n > e {
            parts.pop();
            let s = parts.join(" ");
            if count_summary_tokens(&s) <= e {
                // pad with one-char tokens
                let mut s = s;
                while count_summary_tokens(&s) < e {
                    s.push_str(" x");
                }
                return s;
            }
            return s;
        }
        parts.push(format!("tok{i}"));
        i += 1;
        if i > e.saturating_mul(4) {
            return s;
        }
    }
}

fn stream_digest(body: &str) -> String {
    hex::encode(Sha256::digest(body.as_bytes()))
}

/// Hamming distance on \((H_{\mathrm{node}}, c, H(\varepsilon))\). Valid \(d\)
/// for surprise: it is a metric on the discrete identity triple, and \(d=0\)
/// iff the predictor matches the live site. Hess/NLI is WORLD-4006.
pub fn surprise_distance(live: &LiveObservation, pred: Option<&Predictor>) -> u32 {
    let Some(pred) = pred else {
        return 0;
    };
    let mut d = 0u32;
    if live.h_node != pred.h_node {
        d += 1;
    }
    if live.content_hash != pred.content_hash {
        d += 1;
    }
    if live.h_eps != pred.h_eps {
        d += 1;
    }
    d
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1)
}

#[allow(clippy::result_large_err)]
fn tenant_ok(world_id: &str, caller: Option<&str>) -> Result<(), PegHonesty> {
    let Some(caller) = caller.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if tenant_partition(world_id) != tenant_partition(caller) {
        let mut h = PegHonesty::refuse(
            "cross_tenant",
            "PEG write/pull refused: caller tenant ≠ world tenant",
        );
        h.peg_cross_tenant_refused = 1;
        h.cross_tenant_leakage = 0;
        return Err(h);
    }
    Ok(())
}

/// Watch set = this agent's lease neighborhoods ∪ \(\Lambda_{\mathrm{hot}}\)
/// archetypes already in the envelope. Capped at [`WATCH_CAP`]. Never \(O(N)\).
pub fn build_watch_set(
    atlas: &[AtlasLocus],
    leases: &[LeaseRecord],
    agent_id: &str,
) -> (Vec<AtlasLocus>, bool) {
    let mut out: Vec<AtlasLocus> = Vec::new();
    let mut seen: HashSet<LocusKey> = HashSet::new();
    let push = |out: &mut Vec<AtlasLocus>, seen: &mut HashSet<LocusKey>, loc: &AtlasLocus| {
        if loc.h_node.trim().is_empty() {
            return false;
        }
        let key = LocusKey {
            h_node: loc.h_node.clone(),
            node_id: loc.node_id,
        };
        if seen.contains(&key) {
            return false;
        }
        if out.len() >= WATCH_CAP {
            return true; // capped
        }
        seen.insert(key);
        out.push(loc.clone());
        false
    };
    let mut capped = false;
    for lease in leases.iter().filter(|l| l.agent_id == agent_id) {
        for loc in atlas {
            if locus_covered(&loc.path, &lease.scope, &lease.target)
                && push(&mut out, &mut seen, loc)
            {
                capped = true;
                break;
            }
        }
        if capped {
            break;
        }
    }
    if !capped {
        let (selected, _) = select_archetype_loci(atlas, QUOTIENT_M, false);
        for arch in &selected {
            if let Some(loc) = atlas.iter().find(|l| {
                l.h_node == arch.h_node && l.node_id == arch.node_id || l.path == arch.path
            }) {
                if push(&mut out, &mut seen, loc) {
                    capped = true;
                    break;
                }
            }
        }
    }
    if !capped {
        for loc in atlas {
            if push(&mut out, &mut seen, loc) {
                capped = true;
                break;
            }
        }
    }
    let capped_out = capped || out.len() >= WATCH_CAP && atlas.len() > out.len();
    (out, capped_out)
}

fn observe(root: &Path, world_id: &str, loc: &AtlasLocus) -> LiveObservation {
    let loaded = load_last(root, world_id, &loc.h_node, loc.node_id, 1);
    let (h_eps, seq, summary_tokens) = loaded
        .records
        .last()
        .map(|r| (r.h_eps.clone(), r.seq, r.summary_tokens))
        .unwrap_or_else(|| (String::new(), 0, 0));
    LiveObservation {
        key: LocusKey {
            h_node: loc.h_node.clone(),
            node_id: loc.node_id,
        },
        path: loc.path.clone(),
        h_node: loc.h_node.clone(),
        content_hash: stream_digest(&loc.body),
        h_eps,
        seq,
        summary_tokens,
    }
}

fn to_predictor(live: &LiveObservation) -> Predictor {
    Predictor {
        h_node: live.h_node.clone(),
        content_hash: live.content_hash.clone(),
        h_eps: live.h_eps.clone(),
        seq: live.seq,
    }
}

/// Emit law: \(\mathrm{emit}(a,v)\iff d(H_v,\hat H_v)>\tau\) OR a new \(\varepsilon\) landed.
pub fn run_peg(req: &PegRequest<'_>) -> PegReport {
    if let Err(h) = tenant_ok(req.world_id, req.caller_tenant_world) {
        return PegReport { honesty: h };
    }
    let mut honesty = PegHonesty {
        never_reland: true,
        chat_used: false,
        mcp_tools_new: 0,
        peg_tau: PEG_TAU,
        peg_surprise_p: PEG_SURPRISE_P,
        ..PegHonesty::default()
    };

    let (watch, capped) = build_watch_set(req.atlas, req.leases, req.agent_id);
    honesty.watch_len = watch.len();
    honesty.watch_cap = WATCH_CAP;
    honesty.watch_capped = capped;

    let sk = store_key(req.world_id, req.agent_id);
    let mut store = predictor_store().lock().unwrap_or_else(|p| p.into_inner());
    let map = store.entry(sk).or_default();

    let now = if req.now == 0 { now_secs() } else { req.now };

    for loc in &watch {
        let live = observe(req.root, req.world_id, loc);
        let pred = map.get(&live.key).cloned();
        let dist = surprise_distance(&live, pred.as_ref());
        let new_eps = match pred.as_ref() {
            Some(p) => live.seq > p.seq,
            None => live.seq >= 1,
        };
        let should_emit = dist > PEG_TAU || new_eps;
        if should_emit {
            if new_eps && live.seq >= 1 {
                // Pointer-only: ε already on the 4002 ledger. Do not re-append.
                honesty.peg_emitted = honesty.peg_emitted.saturating_add(1);
                honesty.peg_pointer_only = honesty.peg_pointer_only.saturating_add(1);
                let t = if live.summary_tokens == 0 {
                    ENGRAM_E
                } else {
                    live.summary_tokens.min(ENGRAM_E)
                };
                honesty.peg_tokens = honesty.peg_tokens.saturating_add(t);
                if !honesty.peg_focus_hints.iter().any(|p| p == &live.path) {
                    honesty.peg_focus_hints.push(live.path.clone());
                }
            } else {
                let admit: AdmitDecision = admit_write(req.leases, req.agent_id, &live.path, now);
                if admit.admitted && !req.dry_run {
                    match append_engram(&EngramAppendRequest {
                        root: req.root,
                        world_id: req.world_id,
                        agent_id: req.agent_id,
                        caller_tenant_world: req.caller_tenant_world,
                        h_node: &live.h_node,
                        node_id: live.key.node_id,
                        git_sha: req.git_sha,
                        h_s: req.h_s,
                        j: 0,
                        kind: "peg_residue",
                        target_name: "PredictionError",
                        path: &live.path,
                        dry_run: false,
                        lease_admitted: true,
                        persisted: true,
                        applied: 1,
                    }) {
                        Ok(rec) => {
                            honesty.peg_emitted = honesty.peg_emitted.saturating_add(1);
                            honesty.peg_appended = honesty.peg_appended.saturating_add(1);
                            honesty.peg_tokens = honesty
                                .peg_tokens
                                .saturating_add(rec.summary_tokens.min(ENGRAM_E));
                            if !honesty.peg_focus_hints.iter().any(|p| p == &live.path) {
                                honesty.peg_focus_hints.push(live.path.clone());
                            }
                            // Keep Ĥ_v in lock-step with the residue we just wrote
                            // so the next scan does not pointer-emit the same ε.
                            let mut live = live;
                            live.seq = rec.seq;
                            live.h_eps = rec.h_eps.clone();
                            live.summary_tokens = rec.summary_tokens;
                            let _ = map.insert(live.key.clone(), to_predictor(&live));
                            continue;
                        }
                        Err(e) => {
                            if e.reason.contains("cross_tenant")
                                || e.refuse_code.as_deref() == Some("cross_tenant")
                            {
                                honesty.peg_cross_tenant_refused =
                                    honesty.peg_cross_tenant_refused.saturating_add(1);
                                honesty.cross_tenant_leakage = 0;
                            } else {
                                honesty.peg_refused_out_of_lease =
                                    honesty.peg_refused_out_of_lease.saturating_add(1);
                            }
                            honesty.chat_used = false;
                        }
                    }
                } else {
                    honesty.peg_refused_out_of_lease =
                        honesty.peg_refused_out_of_lease.saturating_add(1);
                    honesty.chat_used = false;
                    if matches!(admit.reason, Some(LeaseRefuseReason::CrossTenant)) {
                        honesty.peg_cross_tenant_refused =
                            honesty.peg_cross_tenant_refused.saturating_add(1);
                        honesty.cross_tenant_leakage = 0;
                    }
                }
            }
        }
        let _ = map.insert(live.key.clone(), to_predictor(&live));
    }
    honesty.watch_len = honesty.watch_len.max(map.len());
    drop(store);
    PegReport { honesty }
}

/// Stamp additive `peg_*` on evolve/merge replies. Never forks schema id.
/// Preserves `clamped` / `context_loss` / `never_reland`.
pub fn attach_peg(payload: &mut Value, report: &PegReport) {
    let h = &report.honesty;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("peg_emitted".into(), json!(h.peg_emitted));
        obj.insert("peg_tokens".into(), json!(h.peg_tokens));
        obj.insert("peg_surprise_p".into(), json!(h.peg_surprise_p));
        obj.insert("peg_tau".into(), json!(h.peg_tau));
        obj.insert(
            "peg_refused_out_of_lease".into(),
            json!(h.peg_refused_out_of_lease),
        );
        obj.insert(
            "peg_cross_tenant_refused".into(),
            json!(h.peg_cross_tenant_refused),
        );
        obj.insert("peg_appended".into(), json!(h.peg_appended));
        obj.insert("peg_pointer_only".into(), json!(h.peg_pointer_only));
        obj.insert("never_reland".into(), json!(true));
        obj.insert("chat_used".into(), json!(false));
        obj.insert("mcp_tools_new".into(), json!(0));
        obj.insert("meaning_refused".into(), json!(false));
        obj.insert("live_K_agent_cursor_swarm".into(), json!(false));
        obj.entry("eval_kind".to_string())
            .or_insert(json!("fixture"));
        obj.insert("peg_watch_len".into(), json!(h.watch_len));
        obj.insert("peg_watch_cap".into(), json!(h.watch_cap));
        obj.insert("peg_ticket".into(), json!(h.ticket));
        obj.insert("peg_tokenizer".into(), json!(h.tokenizer));
        if !h.peg_focus_hints.is_empty() {
            obj.insert("peg_focus_hints".into(), json!(h.peg_focus_hints));
        }
        if let Some(code) = h.refuse_code.clone() {
            obj.insert("peg_refuse_code".into(), json!(code));
        }
        obj.entry("never_reland".to_string()).or_insert(json!(true));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.insert("never_reland".into(), json!(true));
            g.insert("peg".into(), json!(true));
            g.insert("chat_used".into(), json!(false));
            g.insert("live_K_agent_cursor_swarm".into(), json!(false));
            g.entry("eval_kind".to_string()).or_insert(json!("fixture"));
        }
    }
}

/// Stamp 4006 meaning honesty onto an evolve/PEG JSON object.
/// Does **not** change `peg_emitted` / `peg_tau` / Hamming emit.
pub fn consume_meaning(payload: &mut Value, m: &crate::engram_meaning::MeaningHonesty) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("hess_ok".into(), json!(m.hess_ok));
        obj.insert("nli_ok".into(), json!(m.nli_ok));
        obj.insert("meaning_refused".into(), json!(m.meaning_refused));
        obj.insert("hess_score".into(), json!(m.score));
        obj.insert("chat_used".into(), json!(false));
        obj.insert("mcp_tools_new".into(), json!(0));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.insert("meaning_refused".into(), json!(m.meaning_refused));
            g.insert("chat_used".into(), json!(false));
        }
    }
}

/// Tiny xorshift64* (not Python's MT). Used only for a local MC reconfirm
/// against the closed form; WORLD-4001 keeps the canonical MT seed 4000.
fn xorshift64(state: &mut u64) -> f64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x as f64) / (u64::MAX as f64)
}

/// Monte Carlo \(\mathbb{E}C_{\mathrm{PEG}}\) under Bernoulli(\(p\)) per site.
pub fn mc_peg_tokens(k: usize, p: f64, s: usize, e: usize, rounds: usize, seed: u64) -> f64 {
    let mut st = seed.wrapping_add(k as u64).max(1);
    let mut acc = 0.0;
    for _ in 0..rounds {
        let mut total = 0.0;
        for _agent in 0..k {
            let mut surprising = 0usize;
            for _ in 0..s {
                if xorshift64(&mut st) < p {
                    surprising += 1;
                }
            }
            total += (surprising * e) as f64;
        }
        acc += total;
    }
    acc / (rounds as f64)
}

#[cfg(test)]
mod closed_form_tests {
    use super::*;

    #[test]
    fn b4_closed_form_k4_k8() {
        assert_eq!(c_chat(4, CHAT_MSG_TOKENS), 4800);
        assert_eq!(c_chat(8, CHAT_MSG_TOKENS), 22400);
        let peg4 = c_peg_expected(4, PEG_SURPRISE_P, TOUCHED_SITES, ENGRAM_E);
        let peg8 = c_peg_expected(8, PEG_SURPRISE_P, TOUCHED_SITES, ENGRAM_E);
        assert!((peg4 - 320.0).abs() < 1e-9);
        assert!((peg8 - 640.0).abs() < 1e-9);
        assert!(peg4 / 4800.0 <= 0.25 + 1e-12);
        assert!(peg8 / 22400.0 <= 0.125 + 1e-12);
    }

    #[test]
    fn w6_peg_k8_meets_chat_fails_p1_misses() {
        let (t_peg, bound, ok) = wall_clock_with_comm(8, c_peg_expected(8, 0.25, 4, 80));
        assert!((t_peg - 13.28).abs() < 1e-9, "t_peg={t_peg}");
        assert!((bound - 16.67).abs() < 0.01);
        assert!(ok);
        let (t_chat, _, chat_ok) = wall_clock_with_comm(8, c_chat(8, 400) as f64);
        assert!((t_chat - 56.8).abs() < 1e-9, "t_chat={t_chat}");
        assert!(!chat_ok);
        let (t_p1, _, p1_ok) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
        assert!((t_p1 - 17.12).abs() < 1e-9, "t_p1={t_p1}");
        assert!(!p1_ok);
    }

    #[test]
    fn old_evolve_without_peg_fields_still_parses() {
        let old = json!({
            "ok": true,
            "mode": "evolve",
            "never_reland": true,
        });
        let parsed: PegHonesty = serde_json::from_value(old).expect("additive serde default");
        assert_eq!(parsed.peg_emitted, 0);
        assert!(!parsed.chat_used);
        assert_eq!(parsed.peg_tau, PEG_TAU);
        assert!(parsed.never_reland);
    }

    #[test]
    fn predict_all_refused() {
        let h = predict_all(Path::new("."), "w");
        assert!(!h.ok);
        assert_eq!(h.refuse_code.as_deref(), Some("predict_all_refused"));
        assert!(!h.chat_used);
    }

    #[test]
    fn chat_protocol_refused() {
        let h = refuse_chat_protocol();
        assert!(!h.ok);
        assert!(!h.chat_used);
        assert_eq!(c_chat(8, 400), 22400);
    }

    #[test]
    fn residue_stream_is_e_tokens() {
        let s = residue_stream("site0", ENGRAM_E);
        assert_eq!(count_summary_tokens(&s), ENGRAM_E);
    }
}
