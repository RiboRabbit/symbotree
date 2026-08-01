//! Constrained decoding & logit masking (ENGINE-404).
//!
//! Sits at the generation / routing layer **before** SurgeryIntent emission
//! (and alongside ENGINE-401 attention). An Outlines/Guidance-style schema
//! automaton maps the LLM token distribution onto the Protocol Buffer /
//! structural [`SurgeryIntent`] contract used by the Local AST Review Decoder:
//! abstract Excise / Inject / Replace commands against [`NodeHash`] only.
//!
//! Logit masking forces the probability of every invalid structural token to
//! absolute zero during the neural attention / generation pass, so even at
//! hallucination-inducing temperatures (`T = 1.5`) the output stays 100%
//! schema-compliant — no malformed JSON, Markdown fences, or raw syntax.
//!
//! The mockable [`HallucinatingSampler`] intentionally biases raw logits toward
//! invalid tokens so CI can stress-test the mask without a real GPU runtime.

mod decode;
mod logit_mask;
mod schema;
mod vocab;

pub use decode::{
    constrained_interpret, constrained_interpret_with, ConstrainedDecodeReport, ConstrainedDecoder,
    HALLUCINATION_STRESS_TEMPERATURE,
};
pub use logit_mask::{apply_logit_mask, sample_masked, LogitMask, MaskStats};
pub use schema::{
    schema_compliant, validate_intent_batch, DecodeState, SchemaError, SurgeryIntentSchema,
    ALLOWED_REPLACEMENT_KINDS,
};
pub use vocab::{StructuralVocab, VocabToken, HALLUCINATION_TOKENS};
