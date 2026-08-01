//! In-memory subtree excision & node injection (DECODER-501).
//!
//! Surgery is performed as ordered byte-span splices against the original
//! source buffer, localized by Tree-sitter AST / AstCache \(H_{node}\)
//! targets. After splicing, the modified buffer is re-parsed to guarantee a
//! syntactically valid AST — the LLM never authors the replacement text.
//!
//! DECODER-502 extends this path with strict fidelity: every splice maps
//! byte-range + line/column offsets, interpolates fragments without touching
//! surrounding indentation/comments, and asserts outside-span identity.

use crate::codegen::{emit_injection, emit_replacement};
use crate::fidelity::{
    evaluate_fidelity, prepare_injection_fragment, FidelityError, FidelityReport, SourceSpan,
};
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
    #[error("strict fidelity violation: {0}")]
    Fidelity(#[from] FidelityError),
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
    pub start_row: usize,
    pub start_column: usize,
    pub end_row: usize,
    pub end_column: usize,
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
    /// DECODER-502: outside-span identity + diff locality verdict.
    pub fidelity: FidelityReport,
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
///
/// Surrounding raw text layout outside each target's byte-range is insulated
/// (DECODER-502); a fidelity violation aborts before the report is returned.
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

    // Build splice plan from current tree hashes + mapped spans.
    let mut plan: Vec<PlannedSplice> = Vec::with_capacity(intents.len());
    for intent in intents {
        let node = find_by_hash(&parsed.root, &intent.target_hash).ok_or_else(|| {
            SurgeryError::TargetMissing {
                path: path.to_string(),
                hash: intent.target_hash.0.clone(),
            }
        })?;
        let span = SourceSpan::from_node(node);
        if span.end_byte < span.start_byte || span.end_byte > source.len() {
            return Err(SurgeryError::TargetMissing {
                path: path.to_string(),
                hash: intent.target_hash.0.clone(),
            });
        }
        let original = &source[span.start_byte..span.end_byte];
        let (op_name, kind, raw_replacement) = match &intent.operation {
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

        // DECODER-502: interpolate Inject fragments into the original layout
        // (indent-aware). Replace/Excise write exactly into the mapped span.
        let text = match &intent.operation {
            SurgeryOp::Inject { .. } => {
                prepare_injection_fragment(source, span.end_byte, &raw_replacement)
            }
            _ => raw_replacement,
        };

        plan.push(PlannedSplice {
            target_hash: intent.target_hash.clone(),
            operation: op_name.into(),
            replacement_kind: kind,
            span: span.clone(),
            // Inject inserts after the target span without removing it.
            insert_at: match &intent.operation {
                SurgeryOp::Inject { .. } => span.end_byte,
                _ => span.start_byte,
            },
            remove_end: match &intent.operation {
                SurgeryOp::Inject { .. } => span.end_byte, // no removal; see apply
                _ => span.end_byte,
            },
            is_inject: matches!(intent.operation, SurgeryOp::Inject { .. }),
            text,
            excised_len: match &intent.operation {
                SurgeryOp::Inject { .. } => 0,
                _ => span.len(),
            },
        });
    }

    // Apply from high to low offsets so earlier spans stay valid.
    plan.sort_by(|a, b| {
        b.insert_at
            .cmp(&a.insert_at)
            .then(b.span.start_byte.cmp(&a.span.start_byte))
    });

    let mut bytes = source.as_bytes().to_vec();
    let mut edits = Vec::with_capacity(plan.len());
    let mut excised = 0usize;
    let mut injected = 0usize;
    let mut replaced = 0usize;
    // Original-coordinate fidelity records (pre-apply spans).
    let mut fidelity_edits: Vec<(SourceSpan, usize)> = Vec::with_capacity(plan.len());

    for splice in &plan {
        if splice.is_inject {
            let at = splice.insert_at;
            bytes.splice(at..at, splice.text.as_bytes().iter().copied());
            injected += 1;
            // Inject: outside identity treats the hole as zero-width at end_byte.
            fidelity_edits.push((
                SourceSpan {
                    start_byte: splice.span.end_byte,
                    end_byte: splice.span.end_byte,
                    start_row: splice.span.end_row,
                    start_column: splice.span.end_column,
                    end_row: splice.span.end_row,
                    end_column: splice.span.end_column,
                },
                splice.text.len(),
            ));
        } else {
            bytes.splice(
                splice.span.start_byte..splice.remove_end,
                splice.text.as_bytes().iter().copied(),
            );
            if splice.text.is_empty() {
                excised += 1;
            } else {
                replaced += 1;
            }
            fidelity_edits.push((splice.span.clone(), splice.text.len()));
        }
        edits.push(SurgeryEdit {
            target_hash: splice.target_hash.clone(),
            operation: splice.operation.clone(),
            replacement_kind: splice.replacement_kind.clone(),
            start_byte: splice.span.start_byte,
            end_byte: splice.span.end_byte,
            start_row: splice.span.start_row,
            start_column: splice.span.start_column,
            end_row: splice.span.end_row,
            end_column: splice.span.end_column,
            excised_len: splice.excised_len,
            injected_len: splice.text.len(),
        });
        debug!(
            target_hash = %splice.target_hash.as_str(),
            op = %splice.operation,
            start_byte = splice.span.start_byte,
            end_byte = splice.span.end_byte,
            start_row = splice.span.start_row,
            end_row = splice.span.end_row,
            "applied surgical splice with mapped span"
        );
    }

    let modified_source =
        String::from_utf8(bytes).map_err(|err| SurgeryError::Reparse(err.to_string()))?;

    // DECODER-502 DoD: surrounding formatting must remain 100% identical.
    // Sort fidelity edits into ascending original order for the checker.
    fidelity_edits.sort_by_key(|(span, _)| span.start_byte);
    let fidelity = evaluate_fidelity(path, source, &modified_source, &fidelity_edits)?;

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
        fidelity,
    })
}

struct PlannedSplice {
    target_hash: NodeHash,
    operation: String,
    replacement_kind: Option<String>,
    span: SourceSpan,
    insert_at: usize,
    remove_end: usize,
    is_inject: bool,
    text: String,
    excised_len: usize,
}
