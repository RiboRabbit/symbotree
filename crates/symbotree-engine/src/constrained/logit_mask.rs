//! Logit masking: force invalid structural tokens to probability zero.
//!
//! During the neural attention / generation pass, every vocab entry that is
//! not a legal schema transition receives logit `-∞`, which softmax maps to
//! absolute zero probability — even under high-temperature (`T = 1.5`) sampling.

use serde::{Deserialize, Serialize};

use super::schema::{allowed_token_ids, DecodeState};
use super::vocab::StructuralVocab;

/// Boolean mask aligned with [`StructuralVocab`] token ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogitMask {
    /// `allowed[i] == true` iff token id `i` may receive non-zero probability.
    pub allowed: Vec<bool>,
}

impl LogitMask {
    pub fn deny_all(vocab_len: usize) -> Self {
        Self {
            allowed: vec![false; vocab_len],
        }
    }

    pub fn from_allowed_ids(vocab_len: usize, ids: &[u32]) -> Self {
        let mut allowed = vec![false; vocab_len];
        for &id in ids {
            if let Some(slot) = allowed.get_mut(id as usize) {
                *slot = true;
            }
        }
        Self { allowed }
    }

    pub fn allows(&self, id: u32) -> bool {
        self.allowed.get(id as usize).copied().unwrap_or(false)
    }

    pub fn allowed_count(&self) -> usize {
        self.allowed.iter().filter(|a| **a).count()
    }
}

/// Stats recorded while applying a mask (for CLI / orchestrator reports).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaskStats {
    pub steps: u64,
    pub tokens_masked_to_zero: u64,
    pub hallucination_tokens_zeroed: u64,
    pub samples_drawn: u64,
}

/// Build an Outlines-style mask for the current schema state.
///
/// Hallucination tokens are **never** allowed, even if somehow listed as
/// structural — the mask is the last line of defence before sampling.
pub fn mask_for_state(
    state: DecodeState,
    vocab: &StructuralVocab,
    allowed_hashes: &[String],
    allowed_kinds: &[&str],
    allowed_rationales: &[String],
) -> LogitMask {
    let ids = allowed_token_ids(
        state,
        vocab,
        allowed_hashes,
        allowed_kinds,
        allowed_rationales,
    );
    let mut mask = LogitMask::from_allowed_ids(vocab.len(), &ids);
    // Absolute zero for every hallucination token.
    for tok in vocab.tokens() {
        if tok.is_hallucination {
            if let Some(slot) = mask.allowed.get_mut(tok.id as usize) {
                *slot = false;
            }
        }
    }
    mask
}

/// Force invalid logits to `-∞` (softmax → absolute zero probability).
pub fn apply_logit_mask(logits: &mut [f64], mask: &LogitMask, stats: &mut MaskStats) {
    stats.steps = stats.steps.saturating_add(1);
    let n = logits.len().min(mask.allowed.len());
    for (logit, allowed) in logits.iter_mut().zip(mask.allowed.iter()).take(n) {
        if !*allowed {
            if logit.is_finite() {
                stats.tokens_masked_to_zero = stats.tokens_masked_to_zero.saturating_add(1);
            }
            *logit = f64::NEG_INFINITY;
        }
    }
    // Truncate any trailing logits beyond the mask.
    for logit in logits.iter_mut().skip(n) {
        *logit = f64::NEG_INFINITY;
        stats.tokens_masked_to_zero = stats.tokens_masked_to_zero.saturating_add(1);
    }
}

/// Softmax + temperature sample under an already-applied mask.
///
/// `temperature` must be `> 0`. At `T = 1.5` the distribution is highly
/// probabilistic; the mask alone keeps mass on schema-legal tokens.
pub fn sample_masked(
    logits: &[f64],
    temperature: f64,
    rng_u64: u64,
    stats: &mut MaskStats,
) -> Option<u32> {
    let temp = temperature.max(1e-6);
    let mut weights: Vec<(u32, f64)> = Vec::new();
    let mut max_logit = f64::NEG_INFINITY;
    for (i, &logit) in logits.iter().enumerate() {
        if logit.is_finite() {
            max_logit = max_logit.max(logit / temp);
        }
        let _ = i;
    }
    if !max_logit.is_finite() {
        return None;
    }
    let mut sum = 0.0;
    for (i, &logit) in logits.iter().enumerate() {
        if !logit.is_finite() {
            continue;
        }
        let w = ((logit / temp) - max_logit).exp();
        if w > 0.0 && w.is_finite() {
            sum += w;
            weights.push((i as u32, w));
        }
    }
    if weights.is_empty() || sum <= 0.0 {
        return None;
    }
    // Deterministic LCG-derived unit interval from seed (offline / CI stable).
    let unit = lcg_unit(rng_u64);
    let mut cursor = unit * sum;
    for (id, w) in &weights {
        if cursor <= *w {
            stats.samples_drawn = stats.samples_drawn.saturating_add(1);
            return Some(*id);
        }
        cursor -= *w;
    }
    stats.samples_drawn = stats.samples_drawn.saturating_add(1);
    weights.last().map(|(id, _)| *id)
}

fn lcg_unit(seed: u64) -> f64 {
    // Numerical Recipes LCG; maps to (0, 1).
    let x = seed
        .wrapping_mul(1664525)
        .wrapping_add(1013904223)
        .wrapping_mul(1664525)
        .wrapping_add(1013904223);
    ((x >> 11) as f64) / ((1u64 << 53) as f64)
}

/// Count how many hallucination tokens were zeroed by `mask`.
pub fn count_zeroed_hallucinations(vocab: &StructuralVocab, mask: &LogitMask) -> u64 {
    vocab
        .tokens()
        .iter()
        .filter(|t| t.is_hallucination && !mask.allows(t.id))
        .count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constrained::schema::DecodeState;
    use crate::constrained::vocab::StructuralVocab;

    #[test]
    fn mask_zeros_hallucinations_at_operation_select() {
        let vocab = StructuralVocab::for_context(&[], &[], &[]);
        let mask = mask_for_state(DecodeState::SelectOperation, &vocab, &[], &[], &[]);
        assert!(mask.allows(vocab.id_of("excise").unwrap()));
        assert!(mask.allows(vocab.id_of("inject").unwrap()));
        assert!(mask.allows(vocab.id_of("replace").unwrap()));
        for id in vocab.hallucination_ids() {
            assert!(!mask.allows(id), "hallucination id {id} must be masked");
        }
        let mut logits = vec![5.0; vocab.len()];
        // Boost a hallucination token heavily (high-temp stress).
        if let Some(h) = vocab.id_of("```") {
            logits[h as usize] = 100.0;
        }
        let mut stats = MaskStats::default();
        apply_logit_mask(&mut logits, &mask, &mut stats);
        if let Some(h) = vocab.id_of("```") {
            assert!(logits[h as usize].is_infinite() && logits[h as usize].is_sign_negative());
        }
        let sample = sample_masked(&logits, 1.5, 42, &mut stats).unwrap();
        let text = vocab.text_of(sample).unwrap();
        assert!(matches!(text, "excise" | "inject" | "replace"));
    }
}
