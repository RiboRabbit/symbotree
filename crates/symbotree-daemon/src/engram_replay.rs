//! WORLD-4003 — Quotient hot set \(\Lambda_{\mathrm{hot}}\) + replay into Evict\(_B\).
//!
//! On `mode=evolve`, consolidate a bounded hot set of recent site engrams
//! (WORLD-4002 `load_last`) onto the live E2 quotient (COGARCH-3509, \(m=8\)
//! archetypes) as an extra \(\Delta\) source, then Evict\(_B\) so
//! \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\). Never re-land. Never pack
//! the whole repo. No new MCP tool / `pack_context` mode.
//!
//! [Cognitive Neuroscientist]: mechanism = **sharp-wave-ripple / systems
//! consolidation** (compressed replay of recent traces into a neocortex-analogue
//! \(S\), then prune). Borrowed property: **working-memory capacity**. We do
//! **not** claim a hippocampus. Engineering: keep \(m\cdot d\) STREAM summaries
//! in the evolve working set; disk already has per-locus history.
//!
//! [Out-of-the-Box / ADR D3]: hub-complete hot set \(13\cdot 8\cdot 80=8320>B\)
//! is illegal under \(B=8000\). Quotient \(m=8\): \(8\cdot 8\cdot 80=5120\le B\).
//! Disk may store more; Evict\(_B\) must not.
//!
//! Complexity (frozen):
//! - select \(\Lambda_{\mathrm{hot}}\): \(O(|H|)\) via E2 buckets (not \(O(N)\) corpus)
//! - `load_last` per selected locus: \(O(d)\) after \(O(1)\) path resolve
//! - replay inject: \(O(md)\) STREAM tokens into evolve \(\Delta\)
//! - Evict\(_B\): existing \(O(n\log n)\) (3701 \(\ge\tfrac12\) OPT fractional if no item \(>B\))
//! - working-set RAM: \(O(md)=O(1)\) for frozen \(m=8,d=8\); disk remains \(O(E)\)
//!
//! Mapping \(H_{\mathrm{node}}\) / file \(\to\) archetype: `quotient::archetype_key`
//! on land-horizon bodies (`role=arch|inst`, `aid`). Representative locus = first
//! member of each selected bucket (arch analogue). Instance hubs share that chain.
//! Lean-floor omit / missing aid → structured miss + empty \(\Lambda\) contribution
//! (not panic, not silent skip).

use crate::e3_crdt::tenant_partition;
use crate::engram_ledger::{
    count_summary_tokens, load_last, EngramHonesty, EngramRecord, DEFAULT_LOAD_LAST_D,
    SUMMARY_TOKEN_CAP, TOKENIZER_ID,
};
use crate::quotient::{archetype_key, build_buckets, QuotientInstance};
use crate::world_commit::WORLD_COMMIT_SCHEMA;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const REPLAY_TICKET: &str = "WORLD-4003";
pub const REPLAY_CLAIM_BOUND: &str =
    "lambda_hot_leq_B_hub_hot_exceeds_B_evolve_never_reland_working_set_O_md";
/// Live E2 atlas cardinality (COGARCH-3509 / WORLD-4001).
pub const QUOTIENT_M: usize = 8;
/// Last-\(d\) depth (WORLD-4002 `DEFAULT_LOAD_LAST_D`).
pub const REPLAY_D: usize = DEFAULT_LOAD_LAST_D;
/// Per-engram STREAM cap (B3 / WORLD-4002).
pub const ENGRAM_E: usize = SUMMARY_TOKEN_CAP;
/// Response budget \(B\) (CTXPACK / WORLD-3302).
pub const RESPONSE_BUDGET_B: usize = 8000;
/// Live land hub count used for the hub-hot counterfactual.
pub const HUBS_LIVE: usize = 13;
/// \(\|\Lambda_{\mathrm{hot}}\|_c = m\cdot d\cdot e = 5120\le B\).
pub const LAMBDA_HOT_BUDGET: usize = QUOTIENT_M * REPLAY_D * ENGRAM_E;
/// Hub-complete hot set \(|H|\cdot d\cdot e = 8320>B\) — illegal as working set.
pub const HUB_HOT_BUDGET: usize = HUBS_LIVE * REPLAY_D * ENGRAM_E;

const _: () = {
    assert!(LAMBDA_HOT_BUDGET == 5120);
    assert!(HUB_HOT_BUDGET == 8320);
    assert!(LAMBDA_HOT_BUDGET <= RESPONSE_BUDGET_B);
    assert!(HUB_HOT_BUDGET > RESPONSE_BUDGET_B);
};

/// Land-horizon locus used as the E2 atlas (no source bytes).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AtlasLocus {
    pub path: String,
    pub continent: String,
    pub stream_tokens: usize,
    pub body: String,
    #[serde(rename = "H_node")]
    pub h_node: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u64>,
    #[serde(default)]
    pub value: f64,
}

impl AtlasLocus {
    pub fn to_instance(&self) -> QuotientInstance {
        QuotientInstance {
            path: self.path.clone(),
            continent: self.continent.clone(),
            stream_tokens: self.stream_tokens,
            body: self.body.clone(),
            h_node: self.h_node.clone(),
            value: self.value,
        }
    }
}

/// One selected archetype representative + last-\(d\) engrams at that locus.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArchetypeHot {
    pub aid: String,
    pub role: String,
    pub path: String,
    #[serde(rename = "H_node")]
    pub h_node: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u64>,
    pub records: Vec<EngramRecord>,
    pub miss: Option<String>,
}

/// Additive evolve / WorldCommit-reply honesty (serde default; old replies parse).
/// Wire names keep ticket tokens `lambda_hot_fits_B` / `hub_hot_fits_B`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LambdaHotHonesty {
    pub ok: bool,
    pub ticket: String,
    pub claim_bound: String,
    pub schema: String,
    pub mcp_tools_new: u32,
    pub tokenizer: String,
    pub lambda_hot_tokens: usize,
    pub lambda_hot_budget_tokens: usize,
    pub lambda_hot_archetypes: usize,
    #[serde(rename = "lambda_hot_fits_B")]
    pub lambda_hot_fits_b: bool,
    pub hub_hot_tokens: usize,
    #[serde(rename = "hub_hot_fits_B")]
    pub hub_hot_fits_b: bool,
    pub engrams_replayed: usize,
    pub records_loaded: usize,
    pub never_reland: bool,
    pub land_invoked: bool,
    pub hub_hot_used: bool,
    pub working_set_bound: usize,
    pub cross_tenant_leakage: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refuse_code: Option<String>,
    pub misses: Vec<String>,
    pub locus_refuses: Vec<String>,
    pub s_plus_lambda_tokens: usize,
    #[serde(rename = "s_plus_lambda_fits_B")]
    pub s_plus_lambda_fits_b: bool,
}

impl LambdaHotHonesty {
    fn base() -> Self {
        Self {
            ok: true,
            ticket: REPLAY_TICKET.into(),
            claim_bound: REPLAY_CLAIM_BOUND.into(),
            schema: WORLD_COMMIT_SCHEMA.into(),
            mcp_tools_new: 0,
            tokenizer: TOKENIZER_ID.into(),
            lambda_hot_tokens: 0,
            lambda_hot_budget_tokens: LAMBDA_HOT_BUDGET,
            lambda_hot_archetypes: 0,
            lambda_hot_fits_b: true,
            hub_hot_tokens: HUB_HOT_BUDGET,
            hub_hot_fits_b: false,
            engrams_replayed: 0,
            records_loaded: 0,
            never_reland: true,
            land_invoked: false,
            hub_hot_used: false,
            working_set_bound: QUOTIENT_M * REPLAY_D,
            cross_tenant_leakage: 0,
            refuse_code: None,
            misses: vec![],
            locus_refuses: vec![],
            s_plus_lambda_tokens: 0,
            s_plus_lambda_fits_b: true,
        }
    }
}

impl LambdaHotHonesty {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

impl Default for LambdaHotHonesty {
    fn default() -> Self {
        Self::base()
    }
}

/// Full replay report: honesty + selected chains (capped at \(m\cdot d\)).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LambdaHotReport {
    pub honesty: LambdaHotHonesty,
    pub archetypes: Vec<ArchetypeHot>,
}

impl LambdaHotReport {
    pub fn records(&self) -> impl Iterator<Item = &EngramRecord> {
        self.archetypes.iter().flat_map(|a| a.records.iter())
    }

    pub fn records_preview(&self) -> Vec<Value> {
        self.records()
            .map(|r| {
                json!({
                    "H_node": r.h_node,
                    "node_id": r.node_id,
                    "seq": r.seq,
                    "summary_stream": r.summary_stream,
                    "summary_tokens": r.summary_tokens,
                    "aid": self.archetypes.iter().find(|a| a.h_node == r.h_node && a.node_id == r.node_id).map(|a| a.aid.clone()),
                })
            })
            .collect()
    }
}

/// Inputs for quotient-hot replay. `use_hub_hot=true` is **refused** (8320>B).
#[derive(Debug, Clone)]
pub struct ReplayRequest<'a> {
    pub root: &'a Path,
    pub world_id: &'a str,
    pub caller_tenant_world: Option<&'a str>,
    pub atlas: &'a [AtlasLocus],
    pub budget: usize,
    pub d: usize,
    pub m: usize,
    pub e: usize,
    /// Lean-floor omit at B=3600: empty \(\Lambda\), structured miss.
    pub quotient_omitted: bool,
    /// Illegal working-set selector; always refused when true.
    pub use_hub_hot: bool,
}

impl<'a> ReplayRequest<'a> {
    pub fn d_cap(&self) -> usize {
        let d = if self.d == 0 { REPLAY_D } else { self.d };
        d.min(REPLAY_D)
    }

    pub fn m_cap(&self) -> usize {
        let m = if self.m == 0 { QUOTIENT_M } else { self.m };
        m.min(QUOTIENT_M)
    }

    pub fn e_cap(&self) -> usize {
        let e = if self.e == 0 { ENGRAM_E } else { self.e };
        e.min(ENGRAM_E)
    }
}

/// Closed-form hub-hot tokens for \(n\) hubs: \(n\cdot d\cdot e\).
pub fn hub_hot_tokens(n_hubs: usize, d: usize, e: usize) -> usize {
    n_hubs.saturating_mul(d).saturating_mul(e)
}

fn hub_hot_closed_form(n_hubs: usize, d: usize, e: usize) -> usize {
    hub_hot_tokens(n_hubs, d, e)
}

/// Closed-form \(\Lambda_{\mathrm{hot}}\) budget: \(m\cdot d\cdot e\).
pub fn lambda_hot_budget_tokens(m: usize, d: usize, e: usize) -> usize {
    m.saturating_mul(d).saturating_mul(e)
}

fn tenant_ok(world_id: &str, caller: Option<&str>) -> Result<(), String> {
    let Some(caller) = caller.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if tenant_partition(world_id) != tenant_partition(caller) {
        return Err("cross_tenant".into());
    }
    Ok(())
}

/// Select at most \(m\) archetype representative loci from the land atlas.
///
/// [Algorithmic Master]: \(O(|H|)\) bucket build; no corpus rescan.
/// Returns `(selected, misses)` where misses are structured (not silent).
pub fn select_archetype_loci(
    atlas: &[AtlasLocus],
    m: usize,
    quotient_omitted: bool,
) -> (Vec<ArchetypeHot>, Vec<String>) {
    let mut misses = Vec::new();
    if quotient_omitted {
        misses.push("quotient_omit_lean_floor".into());
        return (vec![], misses);
    }
    if atlas.is_empty() {
        misses.push("quotient_atlas_absent".into());
        return (vec![], misses);
    }
    let m = m.clamp(1, QUOTIENT_M);
    let instances: Vec<QuotientInstance> = atlas.iter().map(AtlasLocus::to_instance).collect();
    let buckets = build_buckets(&instances);
    let mut selected = Vec::new();
    for bucket in buckets.iter().take(m) {
        let Some(&idx) = bucket.members.first() else {
            misses.push(format!("archetype_empty:{}", bucket.id));
            continue;
        };
        let locus = &atlas[idx];
        if locus.h_node.trim().is_empty() {
            misses.push(format!("archetype_no_h_node:{}", bucket.id));
            continue;
        }
        selected.push(ArchetypeHot {
            aid: bucket.id.clone(),
            role: "arch".into(),
            path: locus.path.clone(),
            h_node: locus.h_node.clone(),
            node_id: locus.node_id,
            records: vec![],
            miss: None,
        });
    }
    // Loci whose signature is not among the selected m archetypes: structured miss.
    let selected_aids: std::collections::HashSet<&str> =
        selected.iter().map(|a| a.aid.as_str()).collect();
    for locus in atlas {
        let aid = archetype_key(&locus.h_node, &locus.body);
        if !selected_aids.contains(aid.as_str()) {
            misses.push(format!(
                "quotient_miss:{}:{}",
                locus.path,
                if locus.h_node.is_empty() {
                    "no_h_node"
                } else {
                    &locus.h_node[..locus.h_node.len().min(12)]
                }
            ));
        }
    }
    if selected.is_empty() && misses.is_empty() {
        misses.push("quotient_atlas_empty_selection".into());
    }
    (selected, misses)
}

fn empty_report(honesty: LambdaHotHonesty) -> LambdaHotReport {
    LambdaHotReport {
        honesty,
        archetypes: vec![],
    }
}

/// Load last-\(d\) engrams at selected archetype loci. Never loads \(O(E)\).
pub fn replay_lambda_hot(req: &ReplayRequest<'_>) -> LambdaHotReport {
    let d = req.d_cap();
    let m = req.m_cap();
    let e = req.e_cap();
    let budget = if req.budget == 0 {
        RESPONSE_BUDGET_B
    } else {
        req.budget
    };
    // Counterfactual hub-hot: use |atlas| when the caller constructed all |H|
    // hubs (test 2: n=13 → 8320); otherwise report the live 13-hub illegal set.
    let hub_n = if req.atlas.len() >= HUBS_LIVE {
        req.atlas.len()
    } else {
        HUBS_LIVE
    };
    let hub_tokens = hub_hot_closed_form(hub_n, d, e);

    let mut honesty = LambdaHotHonesty {
        ok: true,
        ticket: REPLAY_TICKET.into(),
        claim_bound: REPLAY_CLAIM_BOUND.into(),
        schema: WORLD_COMMIT_SCHEMA.into(),
        mcp_tools_new: 0,
        tokenizer: TOKENIZER_ID.into(),
        lambda_hot_budget_tokens: lambda_hot_budget_tokens(m, d, e),
        hub_hot_tokens: hub_tokens,
        hub_hot_fits_b: hub_tokens <= budget,
        never_reland: true,
        land_invoked: false,
        hub_hot_used: false,
        working_set_bound: m.saturating_mul(d),
        ..LambdaHotHonesty::default()
    };

    if let Err(_code) = tenant_ok(req.world_id, req.caller_tenant_world) {
        honesty.ok = true; // evolve still proceeds
        honesty.refuse_code = Some("cross_tenant".into());
        honesty.misses.push("cross_tenant".into());
        honesty.cross_tenant_leakage = 0;
        honesty.lambda_hot_fits_b = true;
        honesty.hub_hot_fits_b = honesty.hub_hot_tokens <= budget;
        return empty_report(honesty);
    }

    if req.use_hub_hot {
        honesty.ok = true;
        honesty.refuse_code = Some("hub_hot_exceeds_B".into());
        honesty.misses.push("hub_hot_refused_working_set".into());
        honesty.hub_hot_used = false;
        honesty.lambda_hot_fits_b = honesty.lambda_hot_budget_tokens <= budget;
        honesty.hub_hot_fits_b = honesty.hub_hot_tokens <= budget;
        return empty_report(honesty);
    }

    let (mut selected, misses) = select_archetype_loci(req.atlas, m, req.quotient_omitted);
    honesty.misses = misses;
    honesty.lambda_hot_archetypes = selected.len();

    let mut loaded = 0usize;
    let cap = m.saturating_mul(d);
    for slot in selected.iter_mut() {
        if loaded >= cap {
            honesty.refuse_code = Some("working_set_O_md_cap".into());
            honesty.locus_refuses.push(format!(
                "ram_cap:{}:{}",
                slot.h_node, cap
            ));
            break;
        }
        let remaining = cap.saturating_sub(loaded);
        let want = d.min(remaining);
        let loaded_one = load_last(
            req.root,
            req.world_id,
            &slot.h_node,
            slot.node_id,
            want,
        );
        match classify_load(&loaded_one.honesty) {
            LoadClass::Ok => {
                let take = loaded_one.records.len().min(want);
                slot.records = loaded_one.records.into_iter().take(take).collect();
                loaded += slot.records.len();
            }
            LoadClass::Missing => {
                slot.miss = Some(
                    loaded_one
                        .honesty
                        .refuse_code
                        .clone()
                        .unwrap_or_else(|| loaded_one.honesty.reason.clone()),
                );
                honesty.misses.push(format!(
                    "ledger_miss:{}:{}",
                    slot.h_node,
                    slot.miss.clone().unwrap_or_default()
                ));
            }
            LoadClass::Corrupt => {
                // Fail this locus; keep records already parsed (if any); do not crash.
                let take = loaded_one.records.len().min(want);
                slot.records = loaded_one.records.into_iter().take(take).collect();
                loaded += slot.records.len();
                let code = loaded_one
                    .honesty
                    .refuse_code
                    .clone()
                    .unwrap_or_else(|| "engram_corrupt".into());
                slot.miss = Some(code.clone());
                honesty.locus_refuses.push(format!("{}:{}", slot.h_node, code));
            }
        }
    }

    let mut lambda_tokens = 0usize;
    let mut replayed = 0usize;
    for slot in &selected {
        for rec in &slot.records {
            let t = if rec.summary_tokens > 0 {
                rec.summary_tokens.min(e)
            } else {
                count_summary_tokens(&rec.summary_stream).min(e)
            };
            lambda_tokens = lambda_tokens.saturating_add(t);
            replayed += 1;
        }
    }
    // Hard working-set cap: never exceed m·d·e even if a summary lies.
    lambda_tokens = lambda_tokens.min(honesty.lambda_hot_budget_tokens);

    honesty.lambda_hot_tokens = lambda_tokens;
    honesty.lambda_hot_archetypes = selected.len();
    honesty.engrams_replayed = replayed;
    honesty.records_loaded = loaded;
    honesty.lambda_hot_fits_b = lambda_tokens <= budget
        && honesty.lambda_hot_budget_tokens <= RESPONSE_BUDGET_B;
    honesty.hub_hot_fits_b = honesty.hub_hot_tokens <= budget;
    honesty.s_plus_lambda_tokens = lambda_tokens; // caller adds retained S
    honesty.s_plus_lambda_fits_b = honesty.s_plus_lambda_tokens <= budget;
    honesty.never_reland = true;
    honesty.land_invoked = false;
    honesty.ok = true; // evolve continues even when loci miss/corrupt

    LambdaHotReport {
        honesty,
        archetypes: selected,
    }
}

enum LoadClass {
    Ok,
    Missing,
    Corrupt,
}

fn classify_load(h: &EngramHonesty) -> LoadClass {
    if h.missing {
        return LoadClass::Missing;
    }
    if let Some(code) = h.refuse_code.as_deref() {
        if code.contains("corrupt") || code == "engram_corrupt" || !h.ok && !h.missing {
            return LoadClass::Corrupt;
        }
    }
    if !h.ok && !h.missing {
        return LoadClass::Corrupt;
    }
    LoadClass::Ok
}

/// Stamp additive \(\Lambda_{\mathrm{hot}}\) honesty onto an evolve payload.
/// Does not fork `symbotree-world-commit-v1`. Does not rewrite clamp/context_loss.
pub fn attach_lambda_hot(payload: &mut Value, report: &LambdaHotReport, retained_s: usize) {
    let mut h = report.honesty.clone();
    h.s_plus_lambda_tokens = retained_s.saturating_add(h.lambda_hot_tokens);
    h.s_plus_lambda_fits_b = h.s_plus_lambda_tokens <= RESPONSE_BUDGET_B;
    h.never_reland = true;
    h.land_invoked = false;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("lambda_hot_tokens".into(), json!(h.lambda_hot_tokens));
        obj.insert(
            "lambda_hot_budget_tokens".into(),
            json!(h.lambda_hot_budget_tokens),
        );
        obj.insert(
            "lambda_hot_archetypes".into(),
            json!(h.lambda_hot_archetypes),
        );
        obj.insert("lambda_hot_fits_B".into(), json!(h.lambda_hot_fits_b));
        obj.insert("hub_hot_tokens".into(), json!(h.hub_hot_tokens));
        obj.insert("hub_hot_fits_B".into(), json!(h.hub_hot_fits_b));
        obj.insert("engrams_replayed".into(), json!(h.engrams_replayed));
        obj.insert("never_reland".into(), json!(true));
        obj.insert("lambda_hot_land_invoked".into(), json!(false));
        obj.insert("lambda_hot_hub_hot_used".into(), json!(false));
        obj.insert(
            "lambda_hot_working_set".into(),
            json!(h.records_loaded),
        );
        obj.insert(
            "lambda_hot_working_set_bound".into(),
            json!(h.working_set_bound),
        );
        obj.insert(
            "s_plus_lambda_tokens".into(),
            json!(h.s_plus_lambda_tokens),
        );
        obj.insert(
            "s_plus_lambda_fits_B".into(),
            json!(h.s_plus_lambda_fits_b),
        );
        obj.insert("lambda_hot_tokenizer".into(), json!(h.tokenizer));
        obj.insert("lambda_hot_ticket".into(), json!(h.ticket));
        obj.insert("engram_replay".into(), json!(report.records_preview()));
        if !h.misses.is_empty() {
            obj.insert("lambda_hot_misses".into(), json!(h.misses));
        }
        if !h.locus_refuses.is_empty() {
            obj.insert("lambda_hot_locus_refuses".into(), json!(h.locus_refuses));
        }
        if let Some(code) = h.refuse_code.clone() {
            obj.insert("lambda_hot_refuse_code".into(), json!(code));
        }
        // Preserve existing clamp / context_loss honesty — never PackAvoid-rewrite.
        obj.entry("never_reland".to_string()).or_insert(json!(true));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.insert("never_reland".into(), json!(true));
            g.insert("lambda_hot_replay".into(), json!(true));
        }
    }
}

/// Distinct STREAM skeletons so E2 `archetype_key` yields unique aids.
pub fn distinct_archetype_body(i: usize) -> String {
    const OPS: [&str; 8] = [
        "module", "class", "func", "block", "call", "decl", "match", "if",
    ];
    let n = (i % QUOTIENT_M) + 1;
    let mut s = String::new();
    for op in OPS.iter().take(n) {
        s.push_str(op);
        s.push('\n');
    }
    s
}

/// Fixture atlas: `n` loci. First 8 have unique archetypes; extras collide.
pub fn fixture_atlas(n: usize) -> Vec<AtlasLocus> {
    (0..n)
        .map(|i| AtlasLocus {
            path: format!("crates/fixture_{i}.rs"),
            continent: "symbotree-daemon".into(),
            stream_tokens: 12,
            body: distinct_archetype_body(i),
            h_node: format!("{:02x}{}", i, "ab".repeat(31)),
            node_id: None,
            value: 12.0,
        })
        .collect()
}

#[cfg(test)]
mod closed_form_tests {
    use super::*;

    #[test]
    fn b1_closed_form_5120_leq_b_and_8320_gt_b() {
        // Module-level `const _: ()` already proves the closed form.
        assert_eq!(hub_hot_closed_form(HUBS_LIVE, REPLAY_D, ENGRAM_E), 8320);
        assert_eq!(lambda_hot_budget_tokens(QUOTIENT_M, REPLAY_D, ENGRAM_E), 5120);
        let live_hub = hub_hot_closed_form(HUBS_LIVE, REPLAY_D, ENGRAM_E);
        let live_lam = lambda_hot_budget_tokens(QUOTIENT_M, REPLAY_D, ENGRAM_E);
        assert!(live_lam <= RESPONSE_BUDGET_B);
        assert!(live_hub > RESPONSE_BUDGET_B);
    }

    #[test]
    fn old_evolve_reply_without_lambda_fields_still_parses() {
        let old = json!({
            "ok": true,
            "mode": "evolve",
            "never_reland": true,
        });
        let parsed: LambdaHotHonesty = serde_json::from_value(old).expect("additive default");
        assert_eq!(parsed.lambda_hot_tokens, 0);
        assert!(parsed.lambda_hot_fits_b);
        assert!(parsed.never_reland);
        assert_eq!(parsed.mcp_tools_new, 0);
    }

    #[test]
    fn no_load_all_symbol_in_this_module() {
        // RAM law: this crate must not grow a load_all API. Presence is a ticket fail.
        let src = include_str!("engram_replay.rs");
        let banned = ["load", "all"].join("_");
        assert!(
            !src.contains(&format!("fn {banned}(")),
            "unbounded load_all is forbidden"
        );
    }
}
