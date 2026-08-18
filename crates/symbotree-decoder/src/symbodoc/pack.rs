//! SYMBODOC-3804 osmotic pack + μ-trim + Doc-R1b + MUST-Split.
//!
//! Library only: no MCP surface, no STREAM prefix edits, no land/quest/travel.
//!
//! [Algorithmic Master]: sort + fill is \(O(|C|\log|C|)\); D17 caps
//! \(\lvert C_q\rvert\le 80\) so comparisons are \(\le 80\log 80\). Space is
//! the selected id list + compact strings — evidence corpora are never copied.
//! Modality-monotone scores make greedy fill exact (0-1 knapsack gap \(0\)).
//! `knapsack_evict_b` is still a greedy ½-approx when mixing cost>0 items;
//! MUST `cost=0` is the correctness patch, not an optimality claim.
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

use super::budget::{
    claim_to_budget_item, kraft, needs_must_split, B_DOCS, CARD_T_DEFAULT, MUST_SPLIT_T,
};
use super::claim::{Claim, ClaimModality};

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

/// MUST-Split cascade marker (EC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackCascade {
    MustSplit,
}

/// Packed claim cards under task budget \(B\).
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimPack {
    /// STREAM-like compact markers (`must[pred] #id` or MUST-Split `must#id`).
    pub markers: Vec<String>,
    pub selected: Vec<u64>,
    pub cascade: Option<PackCascade>,
    pub prefer_raw: bool,
    pub budget_used: usize,
    /// `None` on turn-1 seed; later \(\lvert\Delta\rvert/\mathrm{body}\).
    pub delta_frac: Option<f64>,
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

fn osmotic_rank(modality: ClaimModality) -> u8 {
    match modality {
        ClaimModality::Must => 0,
        ClaimModality::Should => 1,
        ClaimModality::Example => 2,
    }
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

fn marker_for(claim: &Claim, split: bool) -> String {
    if claim.modality == ClaimModality::Must && split {
        must_id_card(claim.id)
    } else {
        claim.compact.clone()
    }
}

fn cmp_pack_order(a: &Claim, b: &Claim, recently_cited: &HashSet<&str>) -> Ordering {
    osmotic_rank(a.modality)
        .cmp(&osmotic_rank(b.modality))
        .then_with(|| {
            claim_attention_weight(b, recently_cited)
                .partial_cmp(&claim_attention_weight(a, recently_cited))
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| a.id.cmp(&b.id))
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

    let neighborhood = query_neighborhood(claims, opts.query, &cited, opts.neighborhood_cap);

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

    // MUST cost=0 through claim_to_budget_item then greedy Evict_B.
    // Knapsack gap is ½-approx on cost>0 items; MUST retention is the invariant.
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

    let markers: Vec<String> = chosen.iter().map(|c| marker_for(c, split)).collect();
    let selected: Vec<u64> = chosen.iter().map(|c| c.id).collect();

    let body = used;
    let prefer_raw = match opts.raw_n {
        Some(n) => doc_r1b_prefer_raw(n, opts.docs_prefix_s, body),
        None => chosen.is_empty(),
    };

    ClaimPack {
        markers,
        selected,
        cascade,
        prefer_raw,
        budget_used: used,
        delta_frac,
    }
}

/// Re-export Kraft so 3804 tests share the 3802 budget formula family.
pub fn kraft_n_t(n_cards: usize, t: usize) -> f64 {
    kraft(n_cards, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::budget::{fits_after_must_split, kraft_ok, vant_hoff_pi, P95_CARD_T};
    use crate::symbodoc::claim::{
        compute_evidence_content_hash, Claim, ClaimModality, EvidenceSpan, SourceKind,
    };

    fn mk(id: u64, modality: ClaimModality, pred: &str, token_override: Option<usize>) -> Claim {
        let text = pred.to_string();
        let ch = compute_evidence_content_hash(&text);
        let mut c = Claim::new(
            id,
            modality,
            SourceKind::Md,
            pred,
            vec![],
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
        assert!(DOCS_PREFIX_S_V1 <= DOCS_PREFIX_S_MAX);
        assert!(DOCS_PREFIX_S_V0 > DOCS_PREFIX_S_MAX);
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
        assert!(P95_CARD_T >= CARD_T_DEFAULT);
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
}
