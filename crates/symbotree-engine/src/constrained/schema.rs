//! Protocol Buffer / structural SurgeryIntent schema automaton (ENGINE-404).
//!
//! The Local AST Surgery Decoder consumes abstract Excise / Inject / Replace
//! commands against [`NodeHash`] targets. This module encodes that contract as
//! a finite-state acceptor used for Outlines-style logit masking at each
//! structural decision point (hash → operation → kind → rationale).

use serde::{Deserialize, Serialize};
use symbotree_core::{SurgeryIntent, SurgeryOp};
use thiserror::Error;

use super::vocab::StructuralVocab;

/// Canonical abstract replacement kinds admitted by the surgery schema.
/// Raw source / language keywords are never in this set.
pub const ALLOWED_REPLACEMENT_KINDS: &[&str] =
    &["secure_copy", "secure_alloc", "risk_guard", "secure_node"];

/// High-level decode state inside a SurgeryIntent batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecodeState {
    /// Select the next target [`NodeHash`] (or finish the batch).
    SelectTargetHash,
    /// Select Excise / Inject / Replace.
    SelectOperation,
    /// Select `replacement_kind` (Inject / Replace only).
    SelectReplacementKind,
    /// Select a structural rationale string.
    SelectRationale,
    /// Decide whether another intent follows.
    SelectContinueOrEnd,
    Done,
    Rejected,
}

/// Static schema descriptor (versioned contract surface).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurgeryIntentSchema {
    pub version: u32,
    pub message_name: String,
    pub operations: Vec<String>,
    pub replacement_kinds: Vec<String>,
    /// Never emit raw source — documented invariant.
    pub allows_raw_syntax: bool,
}

impl Default for SurgeryIntentSchema {
    fn default() -> Self {
        Self {
            version: 1,
            message_name: "SurgeryIntent".into(),
            operations: vec!["excise".into(), "inject".into(), "replace".into()],
            replacement_kinds: ALLOWED_REPLACEMENT_KINDS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            allows_raw_syntax: false,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SchemaError {
    #[error("malformed JSON / non-parseable constrained output: {0}")]
    MalformedJson(String),
    #[error("intent embeds raw syntax or Markdown artifacts: {0}")]
    SyntaxArtifact(String),
    #[error("operation uses disallowed replacement_kind `{0}`")]
    BadReplacementKind(String),
    #[error("target_hash `{0}` is not a 64-char lowercase hex NodeHash")]
    BadNodeHash(String),
    #[error("empty intent batch")]
    EmptyBatch,
}

/// Control tokens used by the continue/end decision.
pub const TOKEN_CONTINUE: &str = "__continue__";
pub const TOKEN_END: &str = "__end__";
pub const TOKEN_EXCISE: &str = "excise";
pub const TOKEN_INJECT: &str = "inject";
pub const TOKEN_REPLACE: &str = "replace";

/// Return token ids that are legal transitions from `state`.
pub fn allowed_token_ids(
    state: DecodeState,
    vocab: &StructuralVocab,
    allowed_hashes: &[String],
    allowed_kinds: &[&str],
    allowed_rationales: &[String],
) -> Vec<u32> {
    let mut out = Vec::new();
    let mut push = |text: &str| {
        if let Some(id) = vocab.id_of(text) {
            out.push(id);
        }
    };

    match state {
        DecodeState::SelectTargetHash => {
            for h in allowed_hashes {
                push(h);
            }
        }
        DecodeState::SelectOperation => {
            push(TOKEN_EXCISE);
            push(TOKEN_INJECT);
            push(TOKEN_REPLACE);
        }
        DecodeState::SelectReplacementKind => {
            for k in allowed_kinds {
                push(k);
            }
        }
        DecodeState::SelectRationale => {
            for r in allowed_rationales {
                push(r);
            }
        }
        DecodeState::SelectContinueOrEnd => {
            push(TOKEN_CONTINUE);
            push(TOKEN_END);
        }
        DecodeState::Done | DecodeState::Rejected => {}
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Advance the FSM given the text of the sampled token.
pub fn advance(state: DecodeState, token: &str) -> DecodeState {
    match (state, token) {
        (DecodeState::SelectTargetHash, _) => DecodeState::SelectOperation,
        (DecodeState::SelectOperation, TOKEN_EXCISE) => DecodeState::SelectRationale,
        (DecodeState::SelectOperation, TOKEN_INJECT | TOKEN_REPLACE) => {
            DecodeState::SelectReplacementKind
        }
        (DecodeState::SelectReplacementKind, _) => DecodeState::SelectRationale,
        (DecodeState::SelectRationale, _) => DecodeState::SelectContinueOrEnd,
        (DecodeState::SelectContinueOrEnd, TOKEN_CONTINUE) => DecodeState::SelectTargetHash,
        (DecodeState::SelectContinueOrEnd, TOKEN_END) => DecodeState::Done,
        (DecodeState::Done, _) => DecodeState::Done,
        _ => DecodeState::Rejected,
    }
}

/// Validate that a deserialized intent batch is 100% schema-compliant.
pub fn validate_intent_batch(intents: &[SurgeryIntent]) -> Result<(), SchemaError> {
    if intents.is_empty() {
        return Err(SchemaError::EmptyBatch);
    }
    for intent in intents {
        validate_intent(intent)?;
    }
    Ok(())
}

pub fn validate_intent(intent: &SurgeryIntent) -> Result<(), SchemaError> {
    let hash = intent.target_hash.as_str();
    if hash.len() != 64 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(SchemaError::BadNodeHash(hash.to_string()));
    }
    reject_artifacts(&intent.rationale)?;
    match &intent.operation {
        SurgeryOp::Excise => Ok(()),
        SurgeryOp::Inject { replacement_kind } | SurgeryOp::Replace { replacement_kind } => {
            reject_artifacts(replacement_kind)?;
            if !ALLOWED_REPLACEMENT_KINDS.contains(&replacement_kind.as_str()) {
                return Err(SchemaError::BadReplacementKind(replacement_kind.clone()));
            }
            Ok(())
        }
        // Novel splice is not produced by constrained LLM decode (IR path only).
        SurgeryOp::AstSpliceV1 { .. } => Err(SchemaError::BadReplacementKind(
            symbotree_core::AST_SPLICE_KIND.into(),
        )),
    }
}

fn reject_artifacts(text: &str) -> Result<(), SchemaError> {
    let lower = text.to_ascii_lowercase();
    let banned = [
        "```",
        "strcpy(",
        "malloc(",
        "int main",
        "return 0;",
        "#include",
        "char*",
        "fn main",
        "println!",
        "**answer",
        "<think>",
        "here is the fixed",
    ];
    for b in banned {
        if lower.contains(b) {
            return Err(SchemaError::SyntaxArtifact(text.to_string()));
        }
    }
    if text.contains('\n') && (text.contains('{') || text.contains(';')) {
        return Err(SchemaError::SyntaxArtifact(text.to_string()));
    }
    Ok(())
}

/// True when every intent validates against the SurgeryIntent schema.
pub fn schema_compliant(intents: &[SurgeryIntent]) -> bool {
    validate_intent_batch(intents).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::NodeHash;

    #[test]
    fn accepts_structural_replace() {
        let intent = SurgeryIntent {
            target_hash: NodeHash("a".repeat(64)),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_copy".into(),
            },
            rationale: "replace insecure node with secure_copy".into(),
        };
        assert!(schema_compliant(&[intent]));
    }

    #[test]
    fn rejects_raw_syntax_rationale() {
        let intent = SurgeryIntent {
            target_hash: NodeHash("b".repeat(64)),
            operation: SurgeryOp::Excise,
            rationale: "strcpy(dst, src);".into(),
        };
        assert!(matches!(
            validate_intent(&intent),
            Err(SchemaError::SyntaxArtifact(_))
        ));
    }
}
