//! In-memory subtree excision & node injection (DECODER-501).
//!
//! Surgery is performed as ordered byte-span splices against the original
//! source buffer, localized by Tree-sitter AST / AstCache \(H_{node}\)
//! targets. After splicing, the modified buffer is re-parsed to guarantee a
//! syntactically valid AST — the LLM never authors the replacement text.

use crate::codegen::{emit_injection, emit_replacement};
use crate::intent::validate_structural_intent;
use crate::localize::{find_by_hash, localize_intents};
use serde::{Deserialize, Serialize};
use symbotree_cache::AstCache;
use symbotree_core::{Language, NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_parser::parse_source;
use thiserror::Error;
use tracing::debug;

#[derive(Debug, Error)]
pub enum SurgeryError {
    #[error("invalid SurgeryIntent: {detail}")]
    InvalidIntent { detail: String },
    #[error("target H_node `{hash}` not found in AST for `{path}`")]
    TargetMissing { path: String, hash: String },
    #[error("codegen failed: {0}")]
    Codegen(String),
    #[error("re-parse of surgically modified source failed: {0}")]
    Reparse(String),
    #[error("decoder admission denied: {reason}")]
    AdmissionDenied { reason: String },
    #[error("native compile failed: {detail}")]
    CompileFailed { detail: String },
    #[error("cache error: {0}")]
    Cache(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurgeryEdit {
    pub target_hash: NodeHash,
    pub operation: String,
    pub replacement_kind: Option<String>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub excised_len: usize,
    pub injected_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurgeryReport {
    pub path: String,
    pub applied: usize,
    pub excised: usize,
    pub injected: usize,
    pub replaced: usize,
    pub modified_source: String,
    pub target_hashes: Vec<NodeHash>,
    pub edits: Vec<SurgeryEdit>,
    pub reparsed_ok: bool,
    pub node_count_before: usize,
    pub node_count_after: usize,
}

/// In-memory workspace holding source + optional cache handle for localization.
pub struct SurgeryWorkspace<'a> {
    pub path: &'a str,
    pub source: &'a str,
    pub language: Language,
    pub cache: Option<&'a AstCache>,
}

/// Apply structural intents using an AstCache for \(H_{node}\) localization,
/// then fall back to the in-memory parse tree if needed.
pub fn apply_surgery_cached(
    cache: &AstCache,
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
) -> Result<SurgeryReport, SurgeryError> {
    // Ensure intents resolve against the cache (DoD: query SQLite for H_node).
    let _localized = localize_intents(cache, path, intents).map_err(|err| match err {
        crate::localize::LocalizationError::NotFound { path, hash } => {
            SurgeryError::TargetMissing { path, hash }
        }
        crate::localize::LocalizationError::Cache(e) => SurgeryError::Cache(e),
    })?;

    apply_surgery(path, source, language, intents)
}

/// Core in-memory surgery: localize by NodeHash, splice source, re-parse.
pub fn apply_surgery(
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
) -> Result<SurgeryReport, SurgeryError> {
    for intent in intents {
        validate_structural_intent(intent).map_err(|err| SurgeryError::InvalidIntent {
            detail: err.to_string(),
        })?;
    }

    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    let node_count_before = parsed.node_count;

    // Build splice plan from current tree hashes.
    let mut plan: Vec<PlannedSplice> = Vec::with_capacity(intents.len());
    for intent in intents {
        let node = find_by_hash(&parsed.root, &intent.target_hash).ok_or_else(|| {
            SurgeryError::TargetMissing {
                path: path.to_string(),
                hash: intent.target_hash.0.clone(),
            }
        })?;
        let start = node.start_byte;
        let end = node.end_byte;
        if end < start || end > source.len() {
            return Err(SurgeryError::TargetMissing {
                path: path.to_string(),
                hash: intent.target_hash.0.clone(),
            });
        }
        let original = &source[start..end];
        let (op_name, kind, replacement) = match &intent.operation {
            SurgeryOp::Excise => ("excise", None, String::new()),
            SurgeryOp::Inject { replacement_kind } => {
                let frag = emit_injection(language, replacement_kind)
                    .map_err(|err| SurgeryError::Codegen(err.to_string()))?;
                ("inject", Some(replacement_kind.clone()), frag)
            }
            SurgeryOp::Replace { replacement_kind } => {
                let frag = emit_replacement(language, replacement_kind, original)
                    .map_err(|err| SurgeryError::Codegen(err.to_string()))?;
                ("replace", Some(replacement_kind.clone()), frag)
            }
        };
        plan.push(PlannedSplice {
            target_hash: intent.target_hash.clone(),
            operation: op_name.into(),
            replacement_kind: kind,
            start_byte: start,
            end_byte: match &intent.operation {
                // Inject inserts *after* the target span without removing it.
                SurgeryOp::Inject { .. } => start, // replaced below
                _ => end,
            },
            // For Inject we keep the original span and append after end.
            insert_at: match &intent.operation {
                SurgeryOp::Inject { .. } => end,
                _ => start,
            },
            remove_end: match &intent.operation {
                SurgeryOp::Inject { .. } => end, // no removal; see apply
                _ => end,
            },
            is_inject: matches!(intent.operation, SurgeryOp::Inject { .. }),
            text: replacement,
            excised_len: match &intent.operation {
                SurgeryOp::Inject { .. } => 0,
                _ => end - start,
            },
        });
    }

    // Apply from high to low offsets so earlier spans stay valid.
    plan.sort_by(|a, b| {
        b.insert_at
            .cmp(&a.insert_at)
            .then(b.start_byte.cmp(&a.start_byte))
    });

    let mut bytes = source.as_bytes().to_vec();
    let mut edits = Vec::with_capacity(plan.len());
    let mut excised = 0usize;
    let mut injected = 0usize;
    let mut replaced = 0usize;

    for splice in &plan {
        if splice.is_inject {
            let at = splice.insert_at;
            bytes.splice(at..at, splice.text.as_bytes().iter().copied());
            injected += 1;
        } else {
            bytes.splice(
                splice.start_byte..splice.remove_end,
                splice.text.as_bytes().iter().copied(),
            );
            if splice.text.is_empty() {
                excised += 1;
            } else {
                replaced += 1;
            }
        }
        edits.push(SurgeryEdit {
            target_hash: splice.target_hash.clone(),
            operation: splice.operation.clone(),
            replacement_kind: splice.replacement_kind.clone(),
            start_byte: splice.start_byte,
            end_byte: splice.remove_end,
            excised_len: splice.excised_len,
            injected_len: splice.text.len(),
        });
        debug!(
            target_hash = %splice.target_hash.as_str(),
            op = %splice.operation,
            "applied surgical splice"
        );
    }

    let modified_source =
        String::from_utf8(bytes).map_err(|err| SurgeryError::Reparse(err.to_string()))?;

    let reparsed = parse_source(path, &modified_source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;

    Ok(SurgeryReport {
        path: path.to_string(),
        applied: plan.len(),
        excised,
        injected,
        replaced,
        modified_source,
        target_hashes: intents.iter().map(|i| i.target_hash.clone()).collect(),
        edits,
        reparsed_ok: true,
        node_count_before,
        node_count_after: reparsed.node_count,
    })
}

struct PlannedSplice {
    target_hash: NodeHash,
    operation: String,
    replacement_kind: Option<String>,
    start_byte: usize,
    #[allow(dead_code)]
    end_byte: usize,
    insert_at: usize,
    remove_end: usize,
    is_inject: bool,
    text: String,
    excised_len: usize,
}
