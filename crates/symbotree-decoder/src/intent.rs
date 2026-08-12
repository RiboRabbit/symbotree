//! Protocol Buffer–shaped [`SurgeryIntent`] contract parser (DECODER-501).
//!
//! The Neuro-Symbolic Engine emits abstract Excise / Inject / Replace commands
//! against [`NodeHash`] targets. This module deserializes and validates that
//! structural contract — refusing raw LLM syntax, Markdown fences, and
//! non-hex hashes before any AST mutation.

use serde_json::Value;
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
use thiserror::Error;

use crate::codegen::is_allowed_surgery_kind;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IntentParseError {
    #[error("malformed SurgeryIntent JSON: {0}")]
    MalformedJson(String),
    #[error("intent embeds raw syntax or Markdown artifacts: {0}")]
    SyntaxArtifact(String),
    #[error("target_hash `{0}` is not a 64-char lowercase hex NodeHash")]
    BadNodeHash(String),
    #[error("operation uses disallowed replacement_kind `{0}`")]
    BadReplacementKind(String),
    #[error("empty intent batch")]
    EmptyBatch,
    #[error("SurgeryIntent must be a JSON object or array of objects")]
    WrongShape,
}

/// Parse a single Protocol Buffer–shaped SurgeryIntent from JSON.
pub fn parse_surgery_intent(value: &Value) -> Result<SurgeryIntent, IntentParseError> {
    let intent: SurgeryIntent = serde_json::from_value(value.clone())
        .map_err(|err| IntentParseError::MalformedJson(err.to_string()))?;
    validate_structural_intent(&intent)?;
    Ok(intent)
}

/// Parse a batch of SurgeryIntents from a JSON value (array or single object).
pub fn parse_intent_batch(value: &Value) -> Result<Vec<SurgeryIntent>, IntentParseError> {
    let intents = match value {
        Value::Array(items) => {
            if items.is_empty() {
                return Err(IntentParseError::EmptyBatch);
            }
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(parse_surgery_intent(item)?);
            }
            out
        }
        Value::Object(_) => vec![parse_surgery_intent(value)?],
        _ => return Err(IntentParseError::WrongShape),
    };
    Ok(intents)
}

/// Parse a batch from a UTF-8 JSON string.
pub fn parse_intent_batch_str(raw: &str) -> Result<Vec<SurgeryIntent>, IntentParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(IntentParseError::EmptyBatch);
    }
    // Reject Markdown fences / prose wrappers before serde (ENGINE-404 invariant).
    if trimmed.contains("```") || trimmed.contains("Here is") || trimmed.contains("```c") {
        return Err(IntentParseError::SyntaxArtifact(
            "Markdown / prose wrapper around SurgeryIntent".into(),
        ));
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|err| IntentParseError::MalformedJson(err.to_string()))?;
    parse_intent_batch(&value)
}

/// Validate an already-deserialized intent against the structural contract.
pub fn validate_structural_intent(intent: &SurgeryIntent) -> Result<(), IntentParseError> {
    validate_node_hash(&intent.target_hash)?;
    reject_syntax_artifacts(&intent.rationale)?;
    match &intent.operation {
        SurgeryOp::Excise => Ok(()),
        SurgeryOp::Inject { replacement_kind } | SurgeryOp::Replace { replacement_kind } => {
            reject_syntax_artifacts(replacement_kind)?;
            if !is_allowed_surgery_kind(replacement_kind) {
                return Err(IntentParseError::BadReplacementKind(
                    replacement_kind.clone(),
                ));
            }
            if looks_like_raw_syntax(replacement_kind) {
                return Err(IntentParseError::SyntaxArtifact(format!(
                    "replacement_kind looks like raw syntax: {replacement_kind}"
                )));
            }
            Ok(())
        }
        // AGENT-3706: novel splice — validate IR; never accept freeform dumps.
        SurgeryOp::AstSpliceV1 { ir } => {
            crate::ast_splice::validate_ir(ir).map_err(|err| {
                IntentParseError::SyntaxArtifact(format!("{} ({})", err, err.refuse_code()))
            })?;
            Ok(())
        }
    }
}

fn validate_node_hash(hash: &NodeHash) -> Result<(), IntentParseError> {
    let s = hash.as_str();
    if s.len() != 64
        || !s
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err(IntentParseError::BadNodeHash(s.to_string()));
    }
    Ok(())
}

fn reject_syntax_artifacts(text: &str) -> Result<(), IntentParseError> {
    if looks_like_raw_syntax(text) {
        return Err(IntentParseError::SyntaxArtifact(text.into()));
    }
    Ok(())
}

fn looks_like_raw_syntax(text: &str) -> bool {
    let t = text.trim();
    t.contains("```")
        || t.contains('\n')
        || t.contains(';')
        || t.contains('{')
        || t.contains('}')
        || t.contains("#include")
        || t.starts_with("int ")
        || t.starts_with("void ")
        || t.starts_with("public ")
        || t.contains("strcpy(")
        || t.contains("SELECT ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_replace_intent() {
        let hash = NodeHash::from_bytes(b"raw-sql");
        let value = json!({
            "target_hash": hash.as_str(),
            "operation": { "replace": { "replacement_kind": "parameterized_query" } },
            "rationale": "replace RawSQLExecution with parameterized_query"
        });
        let intent = parse_surgery_intent(&value).unwrap();
        assert_eq!(intent.target_hash, hash);
        assert!(matches!(
            intent.operation,
            SurgeryOp::Replace { ref replacement_kind }
                if replacement_kind == "parameterized_query"
        ));
    }

    #[test]
    fn rejects_raw_syntax_kind() {
        let hash = NodeHash::from_bytes(b"x");
        let value = json!({
            "target_hash": hash.as_str(),
            "operation": { "replace": { "replacement_kind": "int foo() { return 0; }" } },
            "rationale": "bad"
        });
        assert!(matches!(
            parse_surgery_intent(&value),
            Err(IntentParseError::SyntaxArtifact(_)) | Err(IntentParseError::BadReplacementKind(_))
        ));
    }

    #[test]
    fn rejects_markdown_fence_batch() {
        let err = parse_intent_batch_str("```json\n[]\n```").unwrap_err();
        assert!(matches!(err, IntentParseError::SyntaxArtifact(_)));
    }
}
