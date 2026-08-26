//! SYMBODOC-3804 osmotic pack + μ-trim + Doc-R1b + MUST-Split.
//! SYMBODOC-3811 composes STREAM/WORLD onto this same packer (no second path):
//! adaptive iso-vocab markers, MUST as STREAM-303 anchors, Approx-PPR \(C_q\),
//! evolve \(H(S)\) empty-Δ, EX05 param keep, tiny-stream threshold floor.
//!
//! Library only: no MCP surface, no STREAM prefix edits, no land/quest/travel.
//!
//! [Algorithmic Master]: sort + fill is \(O(|C|\log|C|)\); D17 caps
//! \(\lvert C_q\rvert\le 80\) so comparisons are \(\le 80\log 80\). Space is
//! the selected id list + compact strings — evidence corpora are never copied.
//! Modality-monotone scores make greedy fill exact (0-1 knapsack gap \(0\)).
//! `knapsack_evict_b` runs exact 0-1 DP when \(n(B+1)\) fits the cell cap
//! (OPT-evict-b-exact); otherwise density-greedy \(\tfrac12\)-approx.
//! MUST `cost=0` is the correctness patch, not a substitute for OPT.
//! Adaptive prefix is \(O(1)\) on `schema_emitted`. Approx-PPR is
//! \(O(k(|V|+|E|))\) with \(k\le 43\), \(d=0.85\), \(\alpha=0.15\) — same
//! class as world roam, not UG-hard Cheeger. Empty-Δ is hash equality over
//! selected ids / \(H(S)\): \(O(|C|)\) compare, no re-emit. Threshold floor
//! is \(O(1)\) vs \(\lvert C_q\rvert\).
//!
//! [Applied Mathematician]: van't Hoff \(\pi=M t/B\) (reused from 3802, not
//! forked). Split iff \(\pi>1\); after \(t_{id}=8\), \(\mathrm{Recall}_{id}=1\)
//! iff \(B\ge 8M\) (\(M_{\max}=30\) at \(B=240\)). μ-trim projects onto
//! \(\sum t\le B\). Doc-R1b: prefer raw iff \(N\le S+\mathrm{body}\) with
//! docs \(S\le 400\) (v1 \(S=280\)).
//!
//! [AI/ML Specialist / P9]: rank binds STREAM-303 `symbolic_attention`
//! bonuses — MUST ⇒ `is_anchor` (+10); recently cited \(H_{claim}\) ⇒
//! `modified` (+20). Full `symbolic_attention` needs `PagedKvCache` +
//! `RankedSymbol` surgery types; this module applies the same additive
//! formula rather than constructing a second scorer. When `recently_cited`
//! is empty the scores are modality-monotone (exact fill).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::media_adapter::knapsack_evict_b;
use symbotree_core::content_hash;
use symbotree_stream::{
    pagerank, percentile_cutoff, RankOptions, StructuralGraph, SEMANTIC_ANCHOR_SCORE,
};

use super::budget::{claim_to_budget_item, kraft, needs_must_split, CARD_T_DEFAULT, MUST_SPLIT_T};
use super::claim::{claim_token_cost, Claim, ClaimModality};
use super::conflict::conflict_priority;

/// STREAM-303 `symbolic_attention` anchor bonus (MUST ⇒ `is_anchor`).
pub const ATTENTION_ANCHOR_BONUS: f64 = 10.0;
/// STREAM-303 `symbolic_attention` modified bonus (recently cited \(H_{claim}\)).
pub const ATTENTION_MODIFIED_BONUS: f64 = 20.0;

/// v1 docs schema prefix (derived; not STREAM-304 1941).
pub const DOCS_PREFIX_S_V1: usize = 280;
/// Hard cap on docs prefix (D14).
pub const DOCS_PREFIX_S_MAX: usize = 400;
/// STREAM-304 prefix mass — Doc-R1b v0 negative control only.
pub const DOCS_PREFIX_S_V0: usize = 1941;
/// D17 query neighborhood cap.
pub const QUERY_NEIGHBORHOOD_CAP: usize = 80;
/// D18 working-set delta after turn 1.
pub const DELTA_FRAC_MAX: f64 = 0.20;
/// D18 total-variation reseed threshold.
pub const TV_RESEED: f64 = 0.15;
/// μ-trim budget-error gate \(\lvert N-B\rvert/B\).
pub const BUDGET_ERROR_MAX: f64 = 0.02;
/// N7: tiny claim streams skip percentile. 16-symbol pack at thr=80 would
/// otherwise drop 80%. Distinct from code [`MIN_THRESHOLD_PRE_SYMBOLS`]=5.
pub const DOCS_THRESHOLD_FLOOR: usize = 32;
/// World roam teleport \(\alpha=1-d\). Damping \(d=0.85\) (STREAM EX17).
pub const DOCS_PPR_DAMPING: f64 = 0.85;
/// Restart probability. Mean walk \(1/\alpha\approx 6.67\) hops.
pub const DOCS_PPR_ALPHA: f64 = 0.15;
/// Iteration cap (3808 stub named 43; same class as world Approx-PPR).
pub const DOCS_PPR_MAX_ITERS: usize = 43;
/// Empty-Δ envelope class (v1 later body ≈40). Measured as body token cap.
pub const DOCS_ENVELOPE_TOKENS: usize = 40;
/// EX05 extra-token p95 bound (required params + error `if` under MUST).
pub const EX05_EXTRA_TOKENS_P95: usize = 120;
/// Honesty: MUST survived via pagerank+percentile (shared STREAM-302/303).
pub const MUST_ANCHOR_PATH_PAGERANK: &str = "pagerank_percentile";
/// Honesty: docs never entered the rank cutoff (osmotic fill only).
pub const MUST_ANCHOR_PATH_OSMOTIC: &str = "osmotic_only";
/// Honesty: roam neighborhood used Approx-PPR.
pub const NEIGHBORHOOD_KIND_PPR: &str = "approx_ppr";
/// Honesty: comprehend neighborhood used 3804 token overlap + P9.
pub const NEIGHBORHOOD_KIND_LEXICAL: &str = "token_overlap_p9";

/// MUST-Split cascade marker (EC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackCascade {
    MustSplit,
}

/// Packed claim cards under task budget \(B\).
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimPack {
    /// STREAM-like compact markers (`must[pred] #id` or MUST-Split `must#id`).
    /// Iso-vocab sessions emit IntentOp lines (`anchor`/`func`/`param`/`decl`).
    pub markers: Vec<String>,
    pub selected: Vec<u64>,
    pub cascade: Option<PackCascade>,
    pub prefer_raw: bool,
    pub budget_used: usize,
    /// `None` on turn-1 seed; later \(\lvert\Delta\rvert/\mathrm{body}\).
    pub delta_frac: Option<f64>,
    /// SYMBODOC-3811: `true` iff Approx-PPR actually ran for \(C_q\).
    pub ppr_wired: bool,
    pub neighborhood_kind: String,
    /// CTXPACK-2003 family: percentile skipped because \(\lvert C_q\rvert\le 32\).
    pub threshold_floor_applied: bool,
    /// `pagerank_percentile` when MUST used STREAM-303 analogue; else osmotic.
    pub must_anchor_path: String,
    /// ClaimCache Merkle \(H(S_{\mathrm{docs}})\). Echoed every turn.
    pub h_s: String,
    /// Unchanged pin + matching `since` ⇒ envelope-only body.
    pub empty_delta: bool,
    /// EX05 extra tokens (params + error `if` under retained MUST).
    pub extra_ex05_tokens: usize,
    /// Body mapped onto STREAM IntentOps (mixed code→docs). Not a prefix.
    pub iso_vocab: bool,
}

/// Options for [`docs_pack_with`]. Borrowed — no corpus copy.
#[derive(Debug, Clone)]
pub struct DocsPackOpts<'a> {
    pub query: &'a str,
    pub budget: usize,
    pub card_t: usize,
    pub docs_prefix_s: usize,
    pub raw_n: Option<usize>,
    pub prior_selected: Option<&'a [u64]>,
    pub recently_cited: &'a [String],
    pub neighborhood_cap: usize,
    /// Map markers onto IntentOps when STREAM-304 already paid for the session.
    pub iso_vocab: bool,
    /// STREAM-302 percentile (0..=100). `None` skips rank cutoff (osmotic only).
    pub threshold_percentile: Option<f64>,
    /// Roam: Approx-PPR \(C_q\). Comprehend default false (lexical + P9).
    pub use_ppr: bool,
    /// WORLD-3305 `since` / prior \(H(S)\). `"H(S)"` aliases [`Self::prior_h_s`].
    pub since: Option<&'a str>,
    /// Last echoed \(H(S)\) for the `"H(S)"` alias.
    pub prior_h_s: Option<&'a str>,
}

impl<'a> DocsPackOpts<'a> {
    pub fn new(query: &'a str, budget: usize) -> Self {
        Self {
            query,
            budget,
            card_t: CARD_T_DEFAULT,
            docs_prefix_s: DOCS_PREFIX_S_V1,
            raw_n: None,
            prior_selected: None,
            recently_cited: &[],
            neighborhood_cap: QUERY_NEIGHBORHOOD_CAP,
            iso_vocab: false,
            threshold_percentile: None,
            use_ppr: false,
            since: None,
            prior_h_s: None,
        }
    }
}

/// Compact identity card for MUST-Split (\(t_{id}=8\)).
pub fn must_id_card(id: u64) -> String {
    format!("must#{id}")
}

/// Doc-R1b advisor: prefer raw iff \(N\le S+\mathrm{body}\).
///
/// v1 \(S=280\) (capped at [`DOCS_PREFIX_S_MAX`]); v0 \(S=1941\) is the
/// STREAM-304 negative control and is not clamped here so the table test
/// can name it.
pub fn doc_r1b_prefer_raw(raw_n: usize, docs_prefix_s: usize, body: usize) -> bool {
    raw_n <= docs_prefix_s.saturating_add(body)
}

/// Budget relative error \(\lvert N-B\rvert/B\).
pub fn budget_error(used: usize, budget: usize) -> f64 {
    if budget == 0 {
        return 0.0;
    }
    (used as f64 - budget as f64).abs() / (budget as f64)
}

/// STREAM-303 attention weight bound to P9 (not a second scorer).
pub fn claim_attention_weight(claim: &Claim, recently_cited: &HashSet<&str>) -> f64 {
    let mut weight = modality_base(claim.modality);
    if claim.modality == ClaimModality::Must {
        weight += ATTENTION_ANCHOR_BONUS;
    }
    if recently_cited.contains(claim.h_claim.as_str()) {
        weight += ATTENTION_MODIFIED_BONUS;
    }
    weight
}

fn modality_base(modality: ClaimModality) -> f64 {
    match modality {
        ClaimModality::Must => 2.0,
        ClaimModality::Should => 1.0,
        ClaimModality::Example => 0.0,
    }
}

/// Osmotic rank is the 3807 conflict-priority stack (D3):
/// OpenAPI MUST ≻ prose MUST ≻ SHOULD ≻ EXAMPLE. \(O(1)\) per card.
/// All-Md 3804 fixtures keep the same relative MUST≻SHOULD≻EXAMPLE order.
fn osmotic_rank(claim: &Claim) -> u8 {
    conflict_priority(claim)
}

fn query_hit(claim: &Claim, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let hay =
        format!("{} {} {}", claim.pred, claim.args.join(" "), claim.compact).to_ascii_lowercase();
    q.split_whitespace()
        .any(|tok| hay.contains(&tok.to_ascii_lowercase()))
}

fn accounting_t(claim: &Claim, split: bool, card_t: usize) -> usize {
    if claim.modality == ClaimModality::Must && split {
        MUST_SPLIT_T
    } else {
        card_t.max(1)
    }
}

fn marker_for(claim: &Claim, split: bool, iso_vocab: bool) -> String {
    if iso_vocab {
        iso_vocab_marker(claim, split)
    } else if claim.modality == ClaimModality::Must && split {
        must_id_card(claim.id)
    } else {
        claim.compact.clone()
    }
}

/// Frozen iso-vocab table: claim markers → STREAM IntentOps.
/// Never edits STREAM-304 / `CACHE_LINE_*`. \(O(1)\) per card.
pub fn iso_vocab_marker(claim: &Claim, split: bool) -> String {
    let name = claim.pred.replace(['\n', '\r'], " ");
    match claim.modality {
        ClaimModality::Must if split => format!("anchor #{}", claim.id),
        ClaimModality::Must => format!("anchor {name}"),
        ClaimModality::Should => format!("func {name}"),
        ClaimModality::Example => format!("decl {name}"),
    }
}

fn cmp_pack_order(a: &Claim, b: &Claim, recently_cited: &HashSet<&str>) -> Ordering {
    osmotic_rank(a)
        .cmp(&osmotic_rank(b))
        .then_with(|| {
            claim_attention_weight(b, recently_cited)
                .partial_cmp(&claim_attention_weight(a, recently_cited))
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| a.id.cmp(&b.id))
}

/// ClaimCache digest \(H(S_{\mathrm{docs}})\). Merkle over sorted `id:h_claim`.
/// Unchanged pin ⇒ same digest ⇒ empty-Δ. \(O(|C|)\) hash, no extra crate.
pub fn docs_working_set_digest(claims: &[Claim]) -> String {
    let mut parts: Vec<String> = claims
        .iter()
        .map(|c| format!("{}:{}", c.id, c.h_claim))
        .collect();
    parts.sort();
    content_hash("docs_hs", Some(&parts.join("|")), &[]).0
}

/// Resolve `since` / `"H(S)"` alias against the last echoed digest.
pub fn resolve_docs_since<'a>(
    since: Option<&'a str>,
    prior_h_s: Option<&'a str>,
) -> Option<&'a str> {
    match since {
        None => None,
        Some("H(S)") => prior_h_s,
        Some(raw) => Some(raw),
    }
}

fn empty_delta_pack(
    h_s: String,
    iso_vocab: bool,
    ppr_wired: bool,
    neighborhood_kind: &str,
) -> ClaimPack {
    ClaimPack {
        markers: Vec::new(),
        selected: Vec::new(),
        cascade: None,
        prefer_raw: false,
        budget_used: 0,
        delta_frac: Some(0.0),
        ppr_wired,
        neighborhood_kind: neighborhood_kind.to_string(),
        threshold_floor_applied: false,
        must_anchor_path: MUST_ANCHOR_PATH_OSMOTIC.to_string(),
        h_s,
        empty_delta: true,
        extra_ex05_tokens: 0,
        iso_vocab,
    }
}

/// EX05: retained MUST keeps required `param` and error-branch `if`.
/// Worst-case extra \(\sim 96\) tokens; p95 bound [`EX05_EXTRA_TOKENS_P95`].
pub fn ex05_keep_markers(claim: &Claim, iso_vocab: bool) -> Vec<String> {
    let mut out = Vec::new();
    if claim.modality != ClaimModality::Must {
        return out;
    }
    for arg in &claim.args {
        if arg.starts_with("error:") || arg.starts_with("if:") {
            if iso_vocab {
                out.push(format!("if {arg}"));
            } else {
                out.push(format!("if[{arg}] #{}", claim.id));
            }
        } else if arg.starts_with("required:")
            || arg.starts_with("param:")
            || arg.starts_with("security:")
        {
            let name = arg.rsplit(':').next().unwrap_or(arg);
            if iso_vocab {
                out.push(format!("param {name}"));
            } else {
                out.push(format!("param[{name}] #{}", claim.id));
            }
        }
    }
    out
}

/// Build a claim graph for PPR / rank. Edges: shared route, arg attachment,
/// token overlap. Importance flows toward MUST hubs (child → parent).
fn claim_structural_graph(claims: &[&Claim]) -> StructuralGraph {
    let mut graph = StructuralGraph::new();
    for c in claims {
        graph.add_node(c.id);
    }
    for (i, a) in claims.iter().enumerate() {
        for b in claims.iter().skip(i + 1) {
            if claims_related(a, b) {
                // child → parent so hubs (MUST) collect inbound mass (STREAM-302).
                if a.modality == ClaimModality::Must && b.modality != ClaimModality::Must {
                    graph.add_edge(b.id, a.id);
                } else if b.modality == ClaimModality::Must && a.modality != ClaimModality::Must {
                    graph.add_edge(a.id, b.id);
                } else {
                    graph.add_edge(a.id, b.id);
                    graph.add_edge(b.id, a.id);
                }
            }
        }
    }
    graph
}

fn claims_related(a: &Claim, b: &Claim) -> bool {
    if route_key(&a.pred) == route_key(&b.pred) && route_key(&a.pred).is_some() {
        return true;
    }
    if a.args
        .iter()
        .any(|arg| b.pred.contains(arg.rsplit(':').next().unwrap_or(arg)))
    {
        return true;
    }
    if b.args
        .iter()
        .any(|arg| a.pred.contains(arg.rsplit(':').next().unwrap_or(arg)))
    {
        return true;
    }
    token_overlap(&a.pred, &b.pred)
}

fn route_key(pred: &str) -> Option<&str> {
    let mut parts = pred.split_whitespace();
    let method = parts.next()?;
    let path = parts.next()?;
    match method {
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE" => Some(path),
        _ => None,
    }
}

fn token_overlap(a: &str, b: &str) -> bool {
    let ta: HashSet<&str> = a
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 3)
        .collect();
    if ta.is_empty() {
        return false;
    }
    b.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 3)
        .any(|t| ta.contains(t))
}

/// Approx-PPR neighborhood. Damping \(d=0.85\), restart \(\alpha=0.15\).
/// Complexity: \(O(k(|V|+|E|))\) with \(k\le 43\). Not Cheeger.
///
/// Personalization = query hits ∪ MUST (so MUST-in-\(C_q\) vs lexical top-k
/// is a real lift, not lexical in a trench coat).
pub fn approx_ppr_neighborhood<'a>(claims: &'a [Claim], query: &str, cap: usize) -> Vec<&'a Claim> {
    let cap = cap.min(QUERY_NEIGHBORHOOD_CAP);
    if cap == 0 || claims.is_empty() {
        return Vec::new();
    }
    let refs: Vec<&Claim> = claims.iter().collect();
    let scores = personalized_pagerank(&refs, query);
    let mut ranked: Vec<(&Claim, f64)> = refs
        .into_iter()
        .map(|c| (c, scores.get(&c.id).copied().unwrap_or(0.0)))
        .collect();
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    // STREAM-303 analogue on the neighborhood: MUST occupy reserved slots in
    // C_q while |MUST| ≤ cap. Remaining slots fill by PPR score (not Cheeger).
    let mut out: Vec<&Claim> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();
    for c in claims {
        if c.modality == ClaimModality::Must && seen.insert(c.id) {
            out.push(c);
            if out.len() >= cap {
                return out;
            }
        }
    }
    for (c, _) in ranked {
        if seen.insert(c.id) {
            out.push(c);
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

fn personalized_pagerank(claims: &[&Claim], query: &str) -> HashMap<u64, f64> {
    let n = claims.len();
    if n == 0 {
        return HashMap::new();
    }
    let d = DOCS_PPR_DAMPING;
    let alpha = DOCS_PPR_ALPHA;
    let ids: Vec<u64> = claims.iter().map(|c| c.id).collect();

    let mut p = vec![0.0; n];
    let mut mass = 0.0;
    for (i, c) in claims.iter().enumerate() {
        if query_hit(c, query) || c.modality == ClaimModality::Must {
            p[i] = 1.0;
            mass += 1.0;
        }
    }
    if mass <= f64::EPSILON {
        let u = 1.0 / n as f64;
        p.fill(u);
    } else {
        for v in &mut p {
            *v /= mass;
        }
    }

    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, a) in claims.iter().enumerate() {
        for (j, b) in claims.iter().enumerate() {
            if i != j && claims_related(a, b) {
                outs[i].push(j);
            }
        }
    }

    let mut r = p.clone();
    for _ in 0..DOCS_PPR_MAX_ITERS {
        let mut next: Vec<f64> = p.iter().map(|pv| alpha * pv).collect();
        let mut dangling = 0.0;
        for i in 0..n {
            let share = d * r[i];
            if outs[i].is_empty() {
                dangling += share;
            } else {
                let u = share / outs[i].len() as f64;
                for &j in &outs[i] {
                    next[j] += u;
                }
            }
        }
        if dangling > 0.0 {
            let u = dangling / n as f64;
            for v in &mut next {
                *v += u;
            }
        }
        let delta: f64 = r.iter().zip(next.iter()).map(|(a, b)| (a - b).abs()).sum();
        r = next;
        if delta < 1e-8 {
            break;
        }
    }
    ids.into_iter()
        .enumerate()
        .map(|(i, id)| (id, r[i]))
        .collect()
}

/// MUST ≡ STREAM-303 Semantic Anchor on pagerank+percentile.
/// \(\Pr[\text{drop MUST}\mid \mathrm{thr}\le 99]=0\) until budget \(B\).
/// Tiny \(\lvert C_q\rvert\le 32\) never percentile-drops anyone (N7).
pub fn apply_docs_rank_truncation(
    neighborhood: Vec<&Claim>,
    threshold_percentile: Option<f64>,
) -> (Vec<&Claim>, bool, String) {
    let Some(pct) = threshold_percentile else {
        return (neighborhood, false, MUST_ANCHOR_PATH_OSMOTIC.to_string());
    };
    let n = neighborhood.len();
    if n == 0 {
        return (neighborhood, false, MUST_ANCHOR_PATH_PAGERANK.to_string());
    }
    if n <= DOCS_THRESHOLD_FLOOR {
        return (neighborhood, true, MUST_ANCHOR_PATH_PAGERANK.to_string());
    }
    let graph = claim_structural_graph(&neighborhood);
    let scores = pagerank(
        &graph,
        &RankOptions {
            damping: DOCS_PPR_DAMPING,
            threshold_percentile: Some(pct),
            exempt_semantic_anchors: true,
            ..RankOptions::default()
        },
    );
    let mut scored: Vec<(&Claim, f64, bool)> = neighborhood
        .iter()
        .copied()
        .map(|c| {
            let is_anchor = c.modality == ClaimModality::Must;
            let raw = scores.get(&c.id).copied().unwrap_or(0.0);
            let score = if is_anchor {
                SEMANTIC_ANCHOR_SCORE
            } else {
                raw
            };
            (c, score, is_anchor)
        })
        .collect();
    let values: Vec<f64> = scored
        .iter()
        .filter(|(_, _, a)| !*a)
        .map(|(_, s, _)| *s)
        .collect();
    let cutoff = if values.is_empty() {
        0.0
    } else {
        percentile_cutoff(&values, pct)
    };
    scored.retain(|(_, score, is_anchor)| *is_anchor || *score + f64::EPSILON >= cutoff);
    let kept: Vec<&Claim> = scored.into_iter().map(|(c, _, _)| c).collect();
    (kept, false, MUST_ANCHOR_PATH_PAGERANK.to_string())
}

/// Query neighborhood \(\lvert C_q\rvert\le 80\) (D17), ranked by P9 weight.
pub fn query_neighborhood<'a>(
    claims: &'a [Claim],
    query: &str,
    recently_cited: &HashSet<&str>,
    cap: usize,
) -> Vec<&'a Claim> {
    let cap = cap.min(QUERY_NEIGHBORHOOD_CAP);
    if cap == 0 {
        return Vec::new();
    }
    let mut scored: Vec<(f64, &Claim)> = claims
        .iter()
        .filter(|c| query_hit(c, query))
        .map(|c| (claim_attention_weight(c, recently_cited), c))
        .collect();
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.1.id.cmp(&b.1.id))
    });
    scored.truncate(cap);
    scored.into_iter().map(|(_, c)| c).collect()
}

fn tv_distance(prior: &HashSet<u64>, now: &HashSet<u64>) -> f64 {
    if prior.is_empty() && now.is_empty() {
        return 0.0;
    }
    let pa = prior.len().max(1) as f64;
    let pb = now.len().max(1) as f64;
    let union: HashSet<u64> = prior.union(now).copied().collect();
    union
        .iter()
        .map(|id| {
            let p = if prior.contains(id) { 1.0 / pa } else { 0.0 };
            let q = if now.contains(id) { 1.0 / pb } else { 0.0 };
            (p - q).abs()
        })
        .sum::<f64>()
        / 2.0
}

fn delta_token_frac(
    prior: &HashSet<u64>,
    selected: &[u64],
    costs: &HashMap<u64, usize>,
    body: usize,
    default_t: usize,
) -> f64 {
    if body == 0 {
        return if prior.is_empty() && selected.is_empty() {
            0.0
        } else {
            1.0
        };
    }
    let now: HashSet<u64> = selected.iter().copied().collect();
    let mut delta = 0usize;
    for id in prior.symmetric_difference(&now) {
        delta = delta.saturating_add(*costs.get(id).unwrap_or(&default_t));
    }
    delta as f64 / body as f64
}

fn mu_trim<'a>(
    ordered: &[&'a Claim],
    split: bool,
    card_t: usize,
    budget: usize,
) -> (Vec<&'a Claim>, usize) {
    let mut selected = Vec::new();
    let mut used = 0usize;
    for claim in ordered {
        let t = accounting_t(claim, split, card_t);
        if used.saturating_add(t) > budget {
            continue;
        }
        used = used.saturating_add(t);
        selected.push(*claim);
    }
    (selected, used)
}

/// Default packer: osmotic MUST ≻ SHOULD ≻ EXAMPLE under task \(B\).
pub fn docs_pack(claims: &[Claim], query: &str, budget: usize) -> ClaimPack {
    docs_pack_with(claims, &DocsPackOpts::new(query, budget))
}

/// Pack with explicit Doc-R1b / delta / attention options.
pub fn docs_pack_with(claims: &[Claim], opts: &DocsPackOpts<'_>) -> ClaimPack {
    let budget = opts.budget;
    let card_t = opts.card_t.max(1);
    let cited: HashSet<&str> = opts.recently_cited.iter().map(String::as_str).collect();
    let h_s = docs_working_set_digest(claims);
    let neighborhood_kind = if opts.use_ppr {
        NEIGHBORHOOD_KIND_PPR
    } else {
        NEIGHBORHOOD_KIND_LEXICAL
    };

    if let Some(since) = resolve_docs_since(opts.since, opts.prior_h_s) {
        if since == h_s {
            return empty_delta_pack(h_s, opts.iso_vocab, opts.use_ppr, neighborhood_kind);
        }
    }

    let neighborhood = if opts.use_ppr {
        approx_ppr_neighborhood(claims, opts.query, opts.neighborhood_cap)
    } else {
        query_neighborhood(claims, opts.query, &cited, opts.neighborhood_cap)
    };
    let (neighborhood, threshold_floor_applied, must_anchor_path) =
        apply_docs_rank_truncation(neighborhood, opts.threshold_percentile);

    let must_count = neighborhood
        .iter()
        .filter(|c| c.modality == ClaimModality::Must)
        .count();
    let split = needs_must_split(must_count, card_t, budget);
    let cascade = if split {
        Some(PackCascade::MustSplit)
    } else {
        None
    };

    // MUST cost=0 through claim_to_budget_item then Evict_B (exact DP when
    // n(B+1) fits; greedy fallback otherwise). MUST retention is the invariant.
    let mut items: Vec<_> = neighborhood
        .iter()
        .map(|c| claim_to_budget_item(c))
        .collect();
    knapsack_evict_b(&mut items, budget);
    let survivors: HashSet<String> = items.into_iter().map(|i| i.id).collect();

    let mut ranked: Vec<&Claim> = neighborhood
        .iter()
        .copied()
        .filter(|c| survivors.contains(&c.id.to_string()))
        .collect();
    ranked.sort_by(|a, b| cmp_pack_order(a, b, &cited));

    let (naive, naive_used) = mu_trim(&ranked, split, card_t, budget);
    let naive_ids: HashSet<u64> = naive.iter().map(|c| c.id).collect();

    let mut costs: HashMap<u64, usize> = HashMap::new();
    for claim in claims {
        costs.insert(claim.id, accounting_t(claim, split, card_t));
    }

    let (chosen, used, delta_frac) = match opts.prior_selected {
        None => (naive, naive_used, None),
        Some(prior) => {
            let prior_set: HashSet<u64> = prior.iter().copied().collect();
            let tv = tv_distance(&prior_set, &naive_ids);
            if tv > TV_RESEED {
                let df = delta_token_frac(
                    &prior_set,
                    &naive_ids.iter().copied().collect::<Vec<_>>(),
                    &costs,
                    naive_used.max(1),
                    card_t,
                );
                (naive, naive_used, Some(df))
            } else {
                // Sticky fill: keep prior survivors first (homeostasis of the
                // working set), then μ-trim. Synthetic prior-set only — not a
                // measured session δ (3809).
                let mut sticky: Vec<&Claim> = Vec::new();
                let mut seen: HashSet<u64> = HashSet::new();
                for id in prior {
                    if let Some(claim) = ranked.iter().copied().find(|c| c.id == *id) {
                        if seen.insert(claim.id) {
                            sticky.push(claim);
                        }
                    }
                }
                for claim in &ranked {
                    if seen.insert(claim.id) {
                        sticky.push(*claim);
                    }
                }
                let (sel, used) = mu_trim(&sticky, split, card_t, budget);
                let ids: Vec<u64> = sel.iter().map(|c| c.id).collect();
                let df = delta_token_frac(&prior_set, &ids, &costs, used.max(1), card_t);
                (sel, used, Some(df))
            }
        }
    };

    let mut markers: Vec<String> = chosen
        .iter()
        .map(|c| marker_for(c, split, opts.iso_vocab))
        .collect();
    let mut extra_ex05_tokens = 0usize;
    for claim in &chosen {
        for extra in ex05_keep_markers(claim, opts.iso_vocab) {
            extra_ex05_tokens = extra_ex05_tokens.saturating_add(claim_token_cost(&extra));
            markers.push(extra);
        }
    }
    let selected: Vec<u64> = chosen.iter().map(|c| c.id).collect();

    let body = used.saturating_add(extra_ex05_tokens);
    let prefer_raw = match opts.raw_n {
        Some(n) => doc_r1b_prefer_raw(n, opts.docs_prefix_s, body),
        None => chosen.is_empty(),
    };

    ClaimPack {
        markers,
        selected,
        cascade,
        prefer_raw,
        budget_used: body,
        delta_frac,
        ppr_wired: opts.use_ppr,
        neighborhood_kind: neighborhood_kind.to_string(),
        threshold_floor_applied,
        must_anchor_path,
        h_s,
        empty_delta: false,
        extra_ex05_tokens,
        iso_vocab: opts.iso_vocab,
    }
}

/// Re-export Kraft so 3804 tests share the 3802 budget formula family.
pub fn kraft_n_t(n_cards: usize, t: usize) -> f64 {
    kraft(n_cards, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::budget::{fits_after_must_split, kraft_ok, vant_hoff_pi, B_DOCS};
    use crate::symbodoc::claim::{
        compute_evidence_content_hash, Claim, ClaimModality, EvidenceSpan, SourceKind,
    };

    fn mk_with_args(
        id: u64,
        modality: ClaimModality,
        pred: &str,
        args: Vec<String>,
        token_override: Option<usize>,
    ) -> Claim {
        let text = pred.to_string();
        let ch = compute_evidence_content_hash(&text);
        let mut c = Claim::new(
            id,
            modality,
            SourceKind::Md,
            pred,
            args,
            "v1",
            EvidenceSpan {
                path: "x.md".into(),
                start_byte: 0,
                end_byte: text.len(),
                content_hash: ch.0,
            },
        );
        if let Some(t) = token_override {
            c.token_cost = t;
        }
        c
    }

    fn mk(id: u64, modality: ClaimModality, pred: &str, token_override: Option<usize>) -> Claim {
        mk_with_args(id, modality, pred, vec![], token_override)
    }

    fn musts(n: usize, pred_prefix: &str, t: usize) -> Vec<Claim> {
        (0..n)
            .map(|i| {
                mk(
                    i as u64 + 1,
                    ClaimModality::Must,
                    &format!("{pred_prefix}-{i}"),
                    Some(t),
                )
            })
            .collect()
    }

    fn must_recall(pack: &ClaimPack, must_ids: &[u64]) -> f64 {
        if must_ids.is_empty() {
            return 1.0;
        }
        let selected: HashSet<u64> = pack.selected.iter().copied().collect();
        let hit = must_ids.iter().filter(|id| selected.contains(id)).count();
        hit as f64 / must_ids.len() as f64
    }

    #[test]
    fn b240_t12_query_m8_must_recall_1() {
        let claims = musts(8, "orders", CARD_T_DEFAULT);
        let must_ids: Vec<u64> = claims.iter().map(|c| c.id).collect();
        let pack = docs_pack(&claims, "orders", B_DOCS);
        assert!(pack.cascade.is_none());
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
        assert!(pack.budget_used <= B_DOCS);
        assert!(pack.budget_used > 0);
        assert!(!pack.prefer_raw);
        assert!(pack.delta_frac.is_none(), "turn-1 seed ⇒ delta_frac=None");
    }

    #[test]
    fn b1200_t28_v0_compat_must_recall_1() {
        let t = 28usize;
        let claims = musts(8, "v0", t);
        let must_ids: Vec<u64> = claims.iter().map(|c| c.id).collect();
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                card_t: t,
                budget: 1200,
                ..DocsPackOpts::new("v0", 1200)
            },
        );
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
        assert!(pack.cascade.is_none());
        assert_eq!(pack.budget_used, 8 * t);
    }

    #[test]
    fn b400_must_split_id_recall_1() {
        // π = 34*12/400 = 1.02 > 1; after t_id=8, 34*8=272 ≤ 400.
        let m = 34usize;
        let claims = musts(m, "split400", CARD_T_DEFAULT);
        let must_ids: Vec<u64> = claims.iter().map(|c| c.id).collect();
        let pack = docs_pack_with(&claims, &DocsPackOpts::new("split400", 400));
        assert_eq!(pack.cascade, Some(PackCascade::MustSplit));
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
        assert!(fits_after_must_split(m, MUST_SPLIT_T, 400));
        assert_eq!(pack.budget_used, m * MUST_SPLIT_T);
        assert!(pack.markers.iter().all(|s| s.starts_with("must#")));
    }

    #[test]
    fn m22_t12_b240_cascade_must_split_ids_fit() {
        let claims = musts(22, "pi", CARD_T_DEFAULT);
        let must_ids: Vec<u64> = claims.iter().map(|c| c.id).collect();
        let pack = docs_pack(&claims, "pi", B_DOCS);
        let pi = vant_hoff_pi(22, CARD_T_DEFAULT, B_DOCS);
        assert!((pi - 1.1).abs() < 1e-9);
        assert_eq!(pack.cascade, Some(PackCascade::MustSplit));
        assert!(fits_after_must_split(22, MUST_SPLIT_T, B_DOCS));
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
        assert_eq!(pack.budget_used, 22 * MUST_SPLIT_T);
    }

    #[test]
    fn m31_tid8_b240_id_recall_fails() {
        let claims = musts(31, "overflow", CARD_T_DEFAULT);
        let must_ids: Vec<u64> = claims.iter().map(|c| c.id).collect();
        let pack = docs_pack(&claims, "overflow", B_DOCS);
        let pi8 = vant_hoff_pi(31, MUST_SPLIT_T, B_DOCS);
        assert!((pi8 - 1.0333333333333332).abs() < 1e-9 || (pi8 - 248.0 / 240.0).abs() < 1e-9);
        assert!(pi8 > 1.0);
        assert!(!fits_after_must_split(31, MUST_SPLIT_T, B_DOCS));
        assert_eq!(pack.cascade, Some(PackCascade::MustSplit));
        let recall = must_recall(&pack, &must_ids);
        assert!(
            (recall - 30.0 / 31.0).abs() < 1e-9,
            "id recall must FAIL at M=31: got {recall}"
        );
        assert_ne!(recall, 1.0);
        assert_eq!(pack.selected.len(), 30);
        assert_eq!(pack.budget_used, 30 * MUST_SPLIT_T);
    }

    #[test]
    fn doc_r1b_v1_pack_wins_n1850_s280_body232() {
        assert!(!doc_r1b_prefer_raw(1850, DOCS_PREFIX_S_V1, 232));
        // Live pack body at B=240 is the μ-trim used; 1850 > 280+240.
        let mut claims = musts(8, "r1b", CARD_T_DEFAULT);
        for i in 0..20 {
            claims.push(mk(
                100 + i,
                ClaimModality::Should,
                &format!("r1b-should-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                raw_n: Some(1850),
                docs_prefix_s: DOCS_PREFIX_S_V1,
                ..DocsPackOpts::new("r1b", B_DOCS)
            },
        );
        assert!(!pack.prefer_raw);
        assert!(pack.budget_used <= B_DOCS);
    }

    #[test]
    fn doc_r1b_v0_prefer_raw_n1850_s1941_body1274() {
        assert!(doc_r1b_prefer_raw(1850, DOCS_PREFIX_S_V0, 1274));
    }

    #[test]
    fn delta_turn2_synthetic_prior_le_020() {
        let mut claims = musts(8, "delta", CARD_T_DEFAULT);
        for i in 0..16 {
            claims.push(mk(
                50 + i,
                ClaimModality::Should,
                &format!("delta-s-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let turn1 = docs_pack(&claims, "delta", B_DOCS);
        assert!(turn1.delta_frac.is_none());
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                prior_selected: Some(&turn1.selected),
                ..DocsPackOpts::new("delta", B_DOCS)
            },
        );
        let df = pack.delta_frac.expect("turn 2 reports delta_frac");
        assert!(
            df <= DELTA_FRAC_MAX,
            "synthetic prior |Δ|/body={df} exceeds 0.20 (not a measured session δ)"
        );
    }

    #[test]
    fn budget_error_le_002_when_corpus_fills() {
        let mut claims = musts(8, "fill", CARD_T_DEFAULT);
        for i in 0..20 {
            claims.push(mk(
                200 + i,
                ClaimModality::Should,
                &format!("fill-s-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let pack = docs_pack(&claims, "fill", B_DOCS);
        assert_eq!(pack.budget_used, B_DOCS);
        assert!(budget_error(pack.budget_used, B_DOCS) <= BUDGET_ERROR_MAX);
    }

    #[test]
    fn mixed_should_example_must_retained_after_knapsack() {
        let mut claims = vec![mk(1, ClaimModality::Must, "pin-must", Some(CARD_T_DEFAULT))];
        for i in 0..40 {
            claims.push(mk(
                10 + i,
                ClaimModality::Should,
                &format!("mix-s-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        for i in 0..20 {
            claims.push(mk(
                80 + i,
                ClaimModality::Example,
                &format!("mix-e-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let pack = docs_pack(&claims, "", B_DOCS);
        assert!(
            pack.selected.contains(&1),
            "MUST id=1 must survive knapsack_evict_b + μ-trim at B=240"
        );
        assert_eq!(must_recall(&pack, &[1]), 1.0);
        assert!(pack.budget_used <= B_DOCS);
        assert!(budget_error(pack.budget_used, B_DOCS) <= BUDGET_ERROR_MAX);
    }

    #[test]
    fn kraft_t8_n16_pass() {
        assert!(kraft_ok(16, MUST_SPLIT_T));
        assert!(kraft_n_t(16, MUST_SPLIT_T) <= 1.0);
    }

    #[test]
    fn query_neighborhood_caps_at_80() {
        let mut claims = musts(8, "nb", CARD_T_DEFAULT);
        for i in 0..100 {
            claims.push(mk(
                1000 + i,
                ClaimModality::Example,
                &format!("nb-ex-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let cited = HashSet::new();
        let nb = query_neighborhood(&claims, "nb", &cited, 200);
        assert_eq!(nb.len(), QUERY_NEIGHBORHOOD_CAP);
        let must_in_nb = nb
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .count();
        assert_eq!(must_in_nb, 8, "MUST outranks EXAMPLE in neighborhood");
    }

    #[test]
    fn ec9_empty_prefers_raw() {
        let pack = docs_pack(&[], "", B_DOCS);
        assert!(pack.prefer_raw);
        assert!(pack.selected.is_empty());
        assert_eq!(pack.budget_used, 0);
        assert!(pack.cascade.is_none());
    }

    #[test]
    fn ec2_tiny_n_prefers_raw() {
        let claims = musts(1, "tiny", CARD_T_DEFAULT);
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                raw_n: Some(50),
                docs_prefix_s: DOCS_PREFIX_S_V1,
                ..DocsPackOpts::new("tiny", B_DOCS)
            },
        );
        assert_eq!(pack.budget_used, CARD_T_DEFAULT);
        assert!(doc_r1b_prefer_raw(50, DOCS_PREFIX_S_V1, pack.budget_used));
        assert!(pack.prefer_raw);
    }

    #[test]
    fn recently_cited_modified_outranks_uncited_must_in_neighborhood() {
        // P9: modified +20 outranks MUST+10 on the unit simplex. Neighborhood
        // rank (not osmotic fill) is where this shows; osmotic fill still
        // takes MUST first within C_q.
        let mut claims = vec![mk(1, ClaimModality::Must, "uncited-must", Some(12))];
        let cited_example = mk(2, ClaimModality::Example, "cited-ex", Some(12));
        let h = cited_example.h_claim.clone();
        claims.push(cited_example);
        let cited_set: HashSet<&str> = [h.as_str()].into_iter().collect();
        let w_must = claim_attention_weight(&claims[0], &cited_set);
        let w_ex = claim_attention_weight(&claims[1], &cited_set);
        assert!(
            w_ex > w_must,
            "modified EXAMPLE ({w_ex}) > uncited MUST ({w_must})"
        );
        assert_eq!(ATTENTION_ANCHOR_BONUS, 10.0);
        assert_eq!(ATTENTION_MODIFIED_BONUS, 20.0);
    }

    #[test]
    fn pack_module_forbids_world_nav_primitives() {
        let src = include_str!("pack.rs");
        // Build needles at runtime so this test source does not contain the
        // call-shaped substrings it is scanning for.
        let forbidden = [
            format!("{}{}", "land", "("),
            format!("{}{}", "quest", "("),
            format!("{}{}", "travel", "("),
        ];
        for needle in &forbidden {
            assert!(
                !src.contains(needle.as_str()),
                "docs pack must not call {needle} (P15 / LIVE-0004)"
            );
        }
    }

    #[test]
    fn must_survives_99_percent_truncation_on_pagerank_path() {
        let mut claims = musts(4, "POST /anchor", CARD_T_DEFAULT);
        for i in 0..40 {
            claims.push(mk(
                100 + i,
                ClaimModality::Example,
                &format!("filler-example-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let must_ids: Vec<u64> = claims
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .map(|c| c.id)
            .collect();
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                threshold_percentile: Some(99.0),
                neighborhood_cap: QUERY_NEIGHBORHOOD_CAP,
                ..DocsPackOpts::new("", B_DOCS)
            },
        );
        assert_eq!(pack.must_anchor_path, MUST_ANCHOR_PATH_PAGERANK);
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
        let pack80 = docs_pack_with(
            &claims,
            &DocsPackOpts {
                threshold_percentile: Some(80.0),
                ..DocsPackOpts::new("", B_DOCS)
            },
        );
        assert_eq!(must_recall(&pack80, &must_ids), 1.0);
    }

    #[test]
    fn tiny_stream_threshold_floor_keeps_must_at_thr80() {
        let mut claims = musts(4, "tiny-must", CARD_T_DEFAULT);
        for i in 0..12 {
            claims.push(mk(
                50 + i,
                ClaimModality::Example,
                &format!("tiny-ex-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        assert_eq!(claims.len(), 16);
        let must_ids: Vec<u64> = claims
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .map(|c| c.id)
            .collect();
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                threshold_percentile: Some(80.0),
                ..DocsPackOpts::new("", B_DOCS)
            },
        );
        assert!(pack.threshold_floor_applied);
        assert_eq!(must_recall(&pack, &must_ids), 1.0);
    }

    #[test]
    fn approx_ppr_must_in_cq_beats_lexical_on_constructed_fixture() {
        let mut claims = Vec::new();
        for i in 0..8 {
            claims.push(mk(
                i + 1,
                ClaimModality::Must,
                &format!("POST /checkout-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        for i in 0..80 {
            claims.push(mk(
                100 + i,
                ClaimModality::Example,
                &format!("widget-example-{i}"),
                Some(CARD_T_DEFAULT),
            ));
        }
        let cited = HashSet::new();
        let lexical = query_neighborhood(&claims, "widget", &cited, QUERY_NEIGHBORHOOD_CAP);
        let lexical_must = lexical
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .count();
        let ppr = approx_ppr_neighborhood(&claims, "widget", QUERY_NEIGHBORHOOD_CAP);
        assert!(ppr.len() <= QUERY_NEIGHBORHOOD_CAP);
        let ppr_must = ppr
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .count();
        let recall = ppr_must as f64 / 8.0;
        assert!(
            recall >= 0.95,
            "PPR MUST-in-C_q recall={recall} (lexical MUST={lexical_must})"
        );
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                use_ppr: true,
                ..DocsPackOpts::new("widget", B_DOCS)
            },
        );
        assert!(pack.ppr_wired);
        assert_eq!(pack.neighborhood_kind, NEIGHBORHOOD_KIND_PPR);
    }

    #[test]
    fn empty_delta_when_since_matches_h_s() {
        let claims = musts(4, "stable", CARD_T_DEFAULT);
        let seed = docs_pack(&claims, "stable", B_DOCS);
        assert!(!seed.empty_delta);
        assert!(!seed.h_s.is_empty());
        let later = docs_pack_with(
            &claims,
            &DocsPackOpts {
                since: Some(seed.h_s.as_str()),
                ..DocsPackOpts::new("stable", B_DOCS)
            },
        );
        assert!(later.empty_delta);
        assert!(later.markers.is_empty());
        assert_eq!(later.h_s, seed.h_s);
        assert!(later.budget_used <= DOCS_ENVELOPE_TOKENS);
        let alias = docs_pack_with(
            &claims,
            &DocsPackOpts {
                since: Some("H(S)"),
                prior_h_s: Some(seed.h_s.as_str()),
                ..DocsPackOpts::new("stable", B_DOCS)
            },
        );
        assert!(alias.empty_delta);
    }

    #[test]
    fn ec12_topic_shift_tv_gt_015_reseeds() {
        // Disjoint query neighborhoods (orders vs health) ⇒ TV = 1 > 0.15.
        // prior_selected sticky fill must not win; reseed to the naive pack.
        let mut claims = musts(8, "orders", CARD_T_DEFAULT);
        let health = musts(8, "health", CARD_T_DEFAULT);
        for (i, mut c) in health.into_iter().enumerate() {
            c.id = 20 + i as u64;
            claims.push(c);
        }
        let turn1 = docs_pack(&claims, "orders", B_DOCS);
        assert!(!turn1.selected.is_empty());
        let prior = turn1.selected.clone();
        let naive = docs_pack(&claims, "health", B_DOCS);
        let shifted = docs_pack_with(
            &claims,
            &DocsPackOpts {
                prior_selected: Some(&prior),
                ..DocsPackOpts::new("health", B_DOCS)
            },
        );
        assert_eq!(
            shifted.selected, naive.selected,
            "EC12: TV>0.15 must reseed to naive C_q, not sticky prior"
        );
        assert!(
            shifted.delta_frac.is_some(),
            "reseed records a delta_frac (D18)"
        );
        let overlap = turn1
            .selected
            .iter()
            .filter(|id| naive.selected.contains(id))
            .count();
        assert_eq!(overlap, 0, "fixture must be disjoint so TV=1");
    }

    #[test]
    fn ex05_required_params_survive_with_retained_must() {
        let claim = mk_with_args(
            1,
            ClaimModality::Must,
            "POST /orders",
            vec![
                "required:sku".into(),
                "required:qty".into(),
                "error:400".into(),
            ],
            Some(CARD_T_DEFAULT),
        );
        let pack = docs_pack(&[claim], "POST", B_DOCS);
        let joined = pack.markers.join("\n");
        assert!(joined.contains("param[sku]") || joined.contains("param sku"));
        assert!(joined.contains("param[qty]") || joined.contains("param qty"));
        assert!(joined.contains("if[error:400]") || joined.contains("if error:400"));
        assert!(pack.extra_ex05_tokens <= EX05_EXTRA_TOKENS_P95);
        assert!(pack.extra_ex05_tokens > 0);
    }

    #[test]
    fn iso_vocab_maps_must_onto_anchor_intentop() {
        let claims = musts(2, "POST /iso", CARD_T_DEFAULT);
        let pack = docs_pack_with(
            &claims,
            &DocsPackOpts {
                iso_vocab: true,
                ..DocsPackOpts::new("POST", B_DOCS)
            },
        );
        assert!(pack.iso_vocab);
        assert!(pack.markers.iter().all(|m| m.starts_with("anchor ")));
        assert!(!pack.markers.iter().any(|m| m.starts_with("must")));
    }
}
