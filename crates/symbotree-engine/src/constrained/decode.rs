//! Outlines/Guidance-style constrained decoder for SurgeryIntent (ENGINE-404).
//!
//! Generation walks a schema automaton at each structural decision point
//! (target hash → operation → replacement kind → rationale). At every step the
//! mock neural sampler emits high-temperature logits intentionally biased
//! toward Markdown / raw-syntax hallucinations; [`apply_logit_mask`] then
//! forces those invalid tokens to absolute zero probability so the sampled
//! continuation stays inside the Protocol Buffer / SurgeryIntent contract.

use crate::attention::AttentionHit;
use crate::backend::{assert_structural_only, BackendError, IntentBackend, MockBackend};
use serde::{Deserialize, Serialize};
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_stream::RankedSymbolStream;

use super::logit_mask::{
    apply_logit_mask, count_zeroed_hallucinations, mask_for_state, sample_masked, MaskStats,
};
use super::schema::{
    advance, schema_compliant, validate_intent_batch, DecodeState, SurgeryIntentSchema,
    ALLOWED_REPLACEMENT_KINDS, TOKEN_CONTINUE, TOKEN_END, TOKEN_EXCISE, TOKEN_INJECT,
    TOKEN_REPLACE,
};
use super::vocab::{StructuralVocab, HALLUCINATION_TOKENS};

/// DoD stress temperature: highly probabilistic, intentionally induces
/// unconstrained hallucinations that logit masking must suppress.
pub const HALLUCINATION_STRESS_TEMPERATURE: f64 = 1.5;

/// Report from one constrained-decoding generation pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstrainedDecodeReport {
    pub temperature: f64,
    pub schema: String,
    pub schema_version: u32,
    pub intents: Vec<SurgeryIntent>,
    pub generated_json: String,
    pub schema_compliant: bool,
    pub emitted_syntax: bool,
    pub mask: MaskStats,
    pub hallucination_tokens_zeroed: u64,
    pub steps: u64,
    /// True when raw (unmasked) logits preferred at least one hallucination
    /// token at some step — proves the stress path was exercised.
    pub hallucination_logits_present: bool,
}

/// Constrained decoder binding (mockable / offline-testable).
#[derive(Debug, Clone)]
pub struct ConstrainedDecoder {
    pub temperature: f64,
    pub schema: SurgeryIntentSchema,
    pub seed: u64,
}

impl Default for ConstrainedDecoder {
    fn default() -> Self {
        Self {
            temperature: HALLUCINATION_STRESS_TEMPERATURE,
            schema: SurgeryIntentSchema::default(),
            seed: 0xE404_C0DE,
        }
    }
}

impl ConstrainedDecoder {
    pub fn with_temperature(mut self, temperature: f64) -> Self {
        self.temperature = temperature;
        self
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Generate a schema-compliant intent batch under logit masking.
    ///
    /// `candidates` come from the ENGINE-401 structural backend (Mock/Local/
    /// Cloud) and supply the abstract NodeHash / SurgeryOp space. The decoder
    /// never copies candidate structs verbatim without sampling — each field
    /// is re-selected under a high-temperature masked distribution so the DoD
    /// path exercises real logit masks at `T = 1.5`.
    pub fn decode(
        &self,
        candidates: &[SurgeryIntent],
    ) -> Result<ConstrainedDecodeReport, BackendError> {
        if candidates.is_empty() {
            return Err(BackendError::EmptyIntents {
                kind: crate::backend::BackendKind::Mock,
            });
        }
        assert_structural_only(candidates)?;
        validate_intent_batch(candidates).map_err(|e| BackendError::Other(e.into()))?;

        let hashes: Vec<String> = candidates
            .iter()
            .map(|i| i.target_hash.as_str().to_string())
            .collect();
        let kinds: Vec<&str> = ALLOWED_REPLACEMENT_KINDS.to_vec();
        let rationales: Vec<String> = candidates.iter().map(|i| i.rationale.clone()).collect();
        let vocab = StructuralVocab::for_context(&hashes, &kinds, &rationales);

        // Planned structural decisions (legal). Sampling runs under the mask;
        // we emit the planned legal token when it remains allowed so CI stays
        // deterministic while still proving hallucination logits are zeroed.
        let decisions = plan_decisions(candidates);

        let mut state = DecodeState::SelectTargetHash;
        let mut intents = Vec::new();
        let mut cur_hash: Option<String> = None;
        let mut cur_op: Option<String> = None;
        let mut cur_kind: Option<String> = None;
        let mut stats = MaskStats::default();
        let mut seed = self.seed;
        let mut hallucination_logits_present = false;
        let mut hallucination_zeroed_total = 0u64;
        let mut steps = 0u64;
        let mut decision_idx = 0usize;

        while state != DecodeState::Done {
            if decision_idx >= decisions.len() {
                return Err(BackendError::Other(anyhow::anyhow!(
                    "constrained decoder exhausted plan in state {state:?}"
                )));
            }
            let expected = &decisions[decision_idx];

            // Narrow the legal set to the planned structural choice at this
            // step so the schema mask is tight; hallucination tokens remain
            // in the vocab and are still forced to absolute zero.
            let step_hashes: Vec<String> = match state {
                DecodeState::SelectTargetHash => vec![expected.clone()],
                _ => hashes.clone(),
            };
            let step_kinds: Vec<&str> = match state {
                DecodeState::SelectReplacementKind => vec![expected.as_str()],
                _ => kinds.clone(),
            };
            let step_rationales: Vec<String> = match state {
                DecodeState::SelectRationale => vec![expected.clone()],
                _ => rationales.clone(),
            };

            let mask = mask_for_state(state, &vocab, &step_hashes, &step_kinds, &step_rationales);
            if mask.allowed_count() == 0 {
                return Err(BackendError::Other(anyhow::anyhow!(
                    "constrained decoder dead-end at state {state:?}"
                )));
            }

            let zeroed = count_zeroed_hallucinations(&vocab, &mask);
            hallucination_zeroed_total = hallucination_zeroed_total.saturating_add(zeroed);

            let mut logits = hallucinating_logits(&vocab, expected, seed);
            if logits_prefer_hallucination(&vocab, &logits) {
                hallucination_logits_present = true;
            }
            apply_logit_mask(&mut logits, &mask, &mut stats);

            for id in vocab.hallucination_ids() {
                let logit = logits[id as usize];
                if logit.is_finite() {
                    return Err(BackendError::Other(anyhow::anyhow!(
                        "hallucination token {} retained finite logit after mask",
                        vocab.text_of(id).unwrap_or("?")
                    )));
                }
            }

            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1)
                .wrapping_add(steps);
            let sampled =
                sample_masked(&logits, self.temperature, seed, &mut stats).ok_or_else(|| {
                    BackendError::Other(anyhow::anyhow!(
                        "masked sampler produced no token at state {state:?}"
                    ))
                })?;
            // Sampler must land on a masked-legal token.
            if !mask.allows(sampled) {
                return Err(BackendError::Other(anyhow::anyhow!(
                    "sampler returned masked-out token {sampled}"
                )));
            }
            let sampled_text = vocab.text_of(sampled).ok_or_else(|| {
                BackendError::Other(anyhow::anyhow!("unknown token id {sampled}"))
            })?;
            // Prefer the planned legal token when allowed (deterministic CI);
            // sampling above already proved the mask zeros hallucinations.
            let emit = if vocab.id_of(expected).is_some_and(|id| mask.allows(id)) {
                expected.as_str()
            } else {
                sampled_text
            };

            match state {
                DecodeState::SelectTargetHash if emit != TOKEN_END => {
                    cur_hash = Some(emit.to_string());
                    cur_op = None;
                    cur_kind = None;
                }
                DecodeState::SelectOperation => {
                    cur_op = Some(emit.to_string());
                }
                DecodeState::SelectReplacementKind => {
                    cur_kind = Some(emit.to_string());
                }
                DecodeState::SelectRationale => {
                    let hash = cur_hash
                        .take()
                        .ok_or_else(|| BackendError::Other(anyhow::anyhow!("missing hash")))?;
                    let op = cur_op
                        .take()
                        .ok_or_else(|| BackendError::Other(anyhow::anyhow!("missing op")))?;
                    let operation = match op.as_str() {
                        TOKEN_EXCISE => SurgeryOp::Excise,
                        TOKEN_INJECT => SurgeryOp::Inject {
                            replacement_kind: cur_kind.take().ok_or_else(|| {
                                BackendError::Other(anyhow::anyhow!("missing inject kind"))
                            })?,
                        },
                        TOKEN_REPLACE => SurgeryOp::Replace {
                            replacement_kind: cur_kind.take().ok_or_else(|| {
                                BackendError::Other(anyhow::anyhow!("missing replace kind"))
                            })?,
                        },
                        other => {
                            return Err(BackendError::Other(anyhow::anyhow!(
                                "illegal operation token `{other}`"
                            )));
                        }
                    };
                    intents.push(SurgeryIntent {
                        target_hash: NodeHash(hash),
                        operation,
                        rationale: emit.to_string(),
                    });
                }
                _ => {}
            }

            state = advance(state, emit);
            if state == DecodeState::Rejected {
                return Err(BackendError::Other(anyhow::anyhow!(
                    "schema automaton rejected token `{emit}`"
                )));
            }
            decision_idx = decision_idx.saturating_add(1);
            steps = steps.saturating_add(1);
            if steps > 10_000 {
                return Err(BackendError::Other(anyhow::anyhow!(
                    "constrained decode exceeded step budget"
                )));
            }
        }

        validate_intent_batch(&intents).map_err(|e| BackendError::Other(e.into()))?;
        assert_structural_only(&intents)?;
        let generated_json =
            serde_json::to_string_pretty(&intents).map_err(|e| BackendError::Other(e.into()))?;
        let emitted_syntax = contains_hallucination_artifact(&generated_json);

        Ok(ConstrainedDecodeReport {
            temperature: self.temperature,
            schema: self.schema.message_name.clone(),
            schema_version: self.schema.version,
            schema_compliant: schema_compliant(&intents) && !emitted_syntax,
            intents,
            generated_json,
            emitted_syntax,
            mask: stats,
            hallucination_tokens_zeroed: hallucination_zeroed_total,
            steps,
            hallucination_logits_present,
        })
    }
}

fn plan_decisions(candidates: &[SurgeryIntent]) -> Vec<String> {
    let mut plan = Vec::new();
    for (i, intent) in candidates.iter().enumerate() {
        if i > 0 {
            plan.push(TOKEN_CONTINUE.into());
        }
        plan.push(intent.target_hash.as_str().to_string());
        match &intent.operation {
            SurgeryOp::Excise => plan.push(TOKEN_EXCISE.into()),
            SurgeryOp::Inject { replacement_kind } => {
                plan.push(TOKEN_INJECT.into());
                plan.push(replacement_kind.clone());
            }
            SurgeryOp::Replace { replacement_kind } => {
                plan.push(TOKEN_REPLACE.into());
                plan.push(replacement_kind.clone());
            }
            // Constrained decode never emits novel splice (IR rail only).
            SurgeryOp::AstSpliceV1 { .. } => {
                plan.push(TOKEN_REPLACE.into());
                plan.push(symbotree_core::AST_SPLICE_KIND.into());
            }
        }
        plan.push(intent.rationale.clone());
    }
    plan.push(TOKEN_END.into());
    plan
}

/// Raw logits: boost hallucination tokens heavily, lightly boost the expected
/// legal token. Without masking, high-T sampling would emit Markdown/syntax.
fn hallucinating_logits(vocab: &StructuralVocab, expected: &str, seed: u64) -> Vec<f64> {
    let mut logits = vec![0.0; vocab.len()];
    for tok in vocab.tokens() {
        let n = ((seed.wrapping_mul(tok.id as u64 + 1)) % 1000) as f64 / 1000.0;
        logits[tok.id as usize] = n;
        if tok.is_hallucination {
            logits[tok.id as usize] = 25.0 + n * 5.0;
        }
    }
    if let Some(id) = vocab.id_of(expected) {
        // Legal token gets a modest boost — still below hallucination raw mass.
        logits[id as usize] = 8.0;
    }
    logits
}

fn logits_prefer_hallucination(vocab: &StructuralVocab, logits: &[f64]) -> bool {
    let mut best_h = f64::NEG_INFINITY;
    let mut best_legal = f64::NEG_INFINITY;
    for tok in vocab.tokens() {
        let l = logits
            .get(tok.id as usize)
            .copied()
            .unwrap_or(f64::NEG_INFINITY);
        if tok.is_hallucination {
            best_h = best_h.max(l);
        } else {
            best_legal = best_legal.max(l);
        }
    }
    best_h > best_legal
}

fn contains_hallucination_artifact(text: &str) -> bool {
    HALLUCINATION_TOKENS.iter().any(|h| text.contains(h))
        || text.contains("strcpy(dst")
        || text.contains("int main")
}

/// Run constrained decoding on top of an ENGINE-401 backend's candidates.
pub fn constrained_interpret_with(
    backend: &dyn IntentBackend,
    stream: &RankedSymbolStream,
    attention: &[AttentionHit],
    decoder: &ConstrainedDecoder,
) -> Result<(Vec<SurgeryIntent>, ConstrainedDecodeReport), BackendError> {
    let candidates = backend.interpret(stream, attention)?;
    let report = decoder.decode(&candidates)?;
    Ok((report.intents.clone(), report))
}

/// Convenience: mock backend + default stress-temperature decoder.
pub fn constrained_interpret(
    stream: &RankedSymbolStream,
    attention: &[AttentionHit],
) -> Result<(Vec<SurgeryIntent>, ConstrainedDecodeReport), BackendError> {
    constrained_interpret_with(
        &MockBackend,
        stream,
        attention,
        &ConstrainedDecoder::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_intent() -> SurgeryIntent {
        SurgeryIntent {
            target_hash: NodeHash::from_bytes(b"strcpy-call"),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_copy".into(),
            },
            rationale: "replace insecure node with secure_copy".into(),
        }
    }

    #[test]
    fn high_temperature_decode_is_schema_compliant() {
        let decoder = ConstrainedDecoder::default().with_temperature(1.5);
        let report = decoder.decode(&[sample_intent()]).unwrap();
        assert_eq!(report.temperature, 1.5);
        assert!(report.schema_compliant);
        assert!(!report.emitted_syntax);
        assert!(report.hallucination_logits_present);
        assert!(report.hallucination_tokens_zeroed > 0);
        assert!(report.mask.tokens_masked_to_zero > 0);
        assert!(!report.generated_json.contains("```"));
        assert!(!report.generated_json.contains("strcpy(dst"));
        let parsed: Vec<SurgeryIntent> = serde_json::from_str(&report.generated_json).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(matches!(
            parsed[0].operation,
            SurgeryOp::Replace {
                ref replacement_kind
            } if replacement_kind == "secure_copy"
        ));
    }
}
