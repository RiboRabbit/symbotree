//! Budget / van't Hoff / Kraft helpers for Claim IR (SYMBODOC-3802 / 3804).
//!
//! [Applied Mathematician]: osmotic MUST concentration
//! \(\pi = M\,t / B\). Split when \(\pi > 1\); after \(t_{id}=8\),
//! \(M_{\max}=\lfloor B/8\rfloor=30\) at \(B=240\).
//!
//! [Algorithmic Master]: helpers are \(O(1)\). Mapping to `BudgetItem` is
//! \(O(1)\) per claim. MUST `cost=0` ⇒ `value_density=+∞` so greedy
//! `knapsack_evict_b` never evicts MUST for density reasons (correctness
//! patch on a ½-approx knapsack — not an optimality claim).

use crate::media_adapter::BudgetItem;

use super::claim::{Claim, ClaimModality};

/// Task-slice docs budget (D4 / v1 ratchet).
pub const B_DOCS: usize = 240;
/// Default compact card token cost.
pub const CARD_T_DEFAULT: usize = 12;
/// MUST-Split identity card cost (P14 Kraft floor).
pub const MUST_SPLIT_T: usize = 8;
/// Card p95 hard cap (D13 / EC3).
pub const P95_CARD_T: usize = 16;

/// van't Hoff concentration \(\pi = M t / B\).
pub fn vant_hoff_pi(must_count: usize, card_t: usize, budget: usize) -> f64 {
    if budget == 0 {
        return f64::INFINITY;
    }
    (must_count as f64) * (card_t as f64) / (budget as f64)
}

/// Split iff \(\pi > 1\).
pub fn needs_must_split(must_count: usize, card_t: usize, budget: usize) -> bool {
    vant_hoff_pi(must_count, card_t, budget) > 1.0
}

/// After MUST-Split to \(t_{id}\), full id-set fits iff \(M \cdot t_{id} \le B\).
pub fn fits_after_must_split(must_count: usize, t_id: usize, budget: usize) -> bool {
    must_count.saturating_mul(t_id) <= budget
}

/// Kraft inequality term \(n \cdot 2^{-t}\) (P14). Prefix-free cards are
/// admissible iff the sum over the codebook is \(\le 1\).
///
/// [Algorithmic Master]: \(O(1)\). \(t=8,n=16\) ⇒ \(16/256=0.0625\le 1\);
/// \(t=4,n=17\) saturates (\(17/16>1\)).
pub fn kraft(n_cards: usize, t: usize) -> f64 {
    (n_cards as f64) * 2f64.powi(-(t as i32))
}

/// `true` iff \(n \cdot 2^{-t} \le 1\).
pub fn kraft_ok(n_cards: usize, t: usize) -> bool {
    kraft(n_cards, t) <= 1.0
}

/// Map a claim to a knapsack budget item.
///
/// MUST ⇒ `cost=0` (density \(+\infty\)); SHOULD/EXAMPLE ⇒ `cost=t`,
/// `value=1.0` until SYMBODOC-3805 NLI exists.
pub fn claim_to_budget_item(claim: &Claim) -> BudgetItem {
    let (cost, value) = match claim.modality {
        ClaimModality::Must => (0usize, 1.0),
        ClaimModality::Should | ClaimModality::Example => (claim.token_cost.max(1), 1.0),
    };
    BudgetItem {
        id: claim.id.to_string(),
        cost,
        value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media_adapter::knapsack_evict_b;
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

    #[test]
    fn vant_hoff_m22_at_t12_needs_split_m30_fits_at_tid8() {
        // P13 table: M=22, t=12, B=240 → π=1.1 → SPLIT; after t_id=8, M≤30 fits.
        let pi22 = vant_hoff_pi(22, CARD_T_DEFAULT, B_DOCS);
        assert!((pi22 - 1.1).abs() < 1e-9, "π={}", pi22);
        assert!(needs_must_split(22, CARD_T_DEFAULT, B_DOCS));
        assert!(fits_after_must_split(22, MUST_SPLIT_T, B_DOCS)); // 22*8=176≤240
        assert!(fits_after_must_split(30, MUST_SPLIT_T, B_DOCS));
        assert!(!fits_after_must_split(31, MUST_SPLIT_T, B_DOCS));
        assert!(!needs_must_split(18, CARD_T_DEFAULT, B_DOCS));
    }

    #[test]
    fn kraft_t8_n16_ok_t4_n17_fail() {
        assert!(kraft_ok(16, 8));
        assert!(kraft(16, 8) <= 1.0);
        assert!(kraft_ok(16, 12));
        assert!(!kraft_ok(17, 4), "P14: t=4 n=17 saturates Kraft");
    }

    #[test]
    fn must_cost_zero_never_evicted_at_b240_with_mixed() {
        let must = mk(1, ClaimModality::Must, "MUST pin", Some(12));
        let _should = mk(2, ClaimModality::Should, "should-a", Some(12));
        let example = mk(3, ClaimModality::Example, "ex-a", Some(12));
        // Fill budget with many SHOULD/EXAMPLE so sum would exceed B without eviction.
        let mut items: Vec<BudgetItem> = Vec::new();
        items.push(claim_to_budget_item(&must));
        for i in 0..30 {
            let s = mk(
                100 + i,
                ClaimModality::Should,
                &format!("should-{i}"),
                Some(12),
            );
            items.push(claim_to_budget_item(&s));
        }
        items.push(claim_to_budget_item(&example));
        let before_must = items.iter().any(|i| i.id == "1" && i.cost == 0);
        assert!(before_must);
        knapsack_evict_b(&mut items, B_DOCS);
        let sum: usize = items.iter().map(|i| i.cost).sum();
        assert!(sum <= B_DOCS, "sum={sum}");
        assert!(
            items.iter().any(|i| i.id == "1"),
            "MUST id=1 must survive Evict_B (cost=0 ⇒ density +∞)"
        );
    }
}
