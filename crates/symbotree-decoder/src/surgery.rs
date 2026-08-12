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
//!
//! DECODER-503 treats the AST as a DAG during patching: intents are
//! topologically sorted so child (leaf) locks run before parent structural
//! nodes, and nested parent∩child races resolve without corrupting the tree.

use crate::codegen::{emit_injection, emit_replacement};
use crate::fidelity::{
    evaluate_fidelity, prepare_injection_fragment, FidelityError, FidelityReport, SourceSpan,
};
use crate::intent::validate_structural_intent;
use crate::localize::{find_by_hash_under_any, localize_intents};
use crate::topo_lock::resolve_batch_dag_refs;
use crate::topo_lock::{
    reorder_intents_topologically, resolve_concurrent_race, simulate_same_millisecond_race,
    ConcurrentIntent, ConflictPolicy, DagLockError, RaceReport, TopoSchedule,
};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use symbotree_cache::AstCache;
use symbotree_core::{Language, NodeHash, SurgeryIntent, SurgeryOp, AST_SPLICE_KIND};
use symbotree_parser::parse_source;
use thiserror::Error;
use tracing::{debug, info_span};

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
    #[error("topological DAG lock error: {0}")]
    DagLock(#[from] DagLockError),
    #[error("O(1) AST memory rollback: {0}")]
    Rollback(String),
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
    /// DECODER-503: topological schedule used before excision (children first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topo_schedule: Option<TopoSchedule>,
    /// DECODER-503: present when surgery was driven by a concurrent race gate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<RaceReport>,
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
///
/// DECODER-503: intents are topologically reordered (children before parents)
/// before splice planning so nested concurrent edits cannot corrupt the DAG.
pub fn apply_surgery(
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
) -> Result<SurgeryReport, SurgeryError> {
    apply_surgery_with_race(path, source, language, intents, None)
}

/// Apply surgery after resolving a multi-agent concurrent race under
/// topological DAG locking (DECODER-503).
pub fn apply_surgery_concurrent(
    path: &str,
    source: &str,
    language: Language,
    concurrent: &[ConcurrentIntent],
) -> Result<SurgeryReport, SurgeryError> {
    for item in concurrent {
        validate_structural_intent(&item.intent).map_err(|err| SurgeryError::InvalidIntent {
            detail: err.to_string(),
        })?;
    }
    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    let race = resolve_concurrent_race(&parsed.root, concurrent, ConflictPolicy::Queue)?;
    let ordered: Vec<SurgeryIntent> = race
        .schedule
        .order
        .iter()
        .map(|&i| concurrent[i].intent.clone())
        .collect();
    apply_surgery_with_race(path, source, language, &ordered, Some(race))
}

/// Same-millisecond parent∩child race: barrier-release two agents, topo-lock,
/// then splice. Used by the DECODER-503 DoD integration test.
pub fn apply_surgery_same_millisecond_race(
    path: &str,
    source: &str,
    language: Language,
    agent_a: ConcurrentIntent,
    agent_b: ConcurrentIntent,
) -> Result<SurgeryReport, SurgeryError> {
    for intent in [&agent_a.intent, &agent_b.intent] {
        validate_structural_intent(intent).map_err(|err| SurgeryError::InvalidIntent {
            detail: err.to_string(),
        })?;
    }
    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    let (race, ordered) = simulate_same_millisecond_race(&parsed.root, agent_a, agent_b)?;
    apply_surgery_with_race(path, source, language, &ordered, Some(race))
}

/// OBS-1301: RAII helper that stamps `elapsed_us` + `span_id` on span exit.
struct LifecycleTiming {
    started: Instant,
    span: tracing::Span,
}

impl LifecycleTiming {
    fn new(span: tracing::Span) -> Self {
        Self {
            started: Instant::now(),
            span,
        }
    }
}

impl Drop for LifecycleTiming {
    fn drop(&mut self) {
        if let Some(id) = self.span.id() {
            self.span
                .record("span_id", tracing::field::display(format_args!("{id:?}")));
        }
        self.span
            .record("elapsed_us", self.started.elapsed().as_micros() as u64);
    }
}

/// OBS-1301: core surgery path emits `surgery_decode_time` (µs precision).
fn apply_surgery_with_race(
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
    race: Option<RaceReport>,
) -> Result<SurgeryReport, SurgeryError> {
    let span = info_span!(
        "surgery_decode_time",
        path = %path,
        language = language.as_str(),
        intent_count = intents.len(),
        elapsed_us = tracing::field::Empty,
        span_id = tracing::field::Empty,
    );
    let _guard = span.enter();
    let _timing = LifecycleTiming::new(span.clone());

    for intent in intents {
        validate_structural_intent(intent).map_err(|err| SurgeryError::InvalidIntent {
            detail: err.to_string(),
        })?;
    }

    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    let node_count_before = parsed.node_count;

    // DECODER-503: enforce topological children-before-parents order before
    // any excision. Nested parent/child batches are rewritten mathematically.
    let (intents_ordered, topo_schedule) = if intents.len() > 1 {
        reorder_intents_topologically(&parsed.root, intents)?
    } else {
        (
            intents.to_vec(),
            TopoSchedule {
                order: (0..intents.len()).collect(),
                queued: Vec::new(),
                rejected: Vec::new(),
                depths: Vec::new(),
            },
        )
    };
    let intents = intents_ordered.as_slice();

    // Build splice plan from current tree hashes + mapped spans.
    // DECODER-503: disambiguate colliding structural hashes by nesting under
    // unique ancestor targets in the same batch (e.g. parameter under function).
    let batch_hashes: Vec<NodeHash> = intents.iter().map(|i| i.target_hash.clone()).collect();
    let batch_refs = resolve_batch_dag_refs(&parsed.root, &batch_hashes)?;
    let ancestor_hashes: Vec<NodeHash> = batch_refs
        .iter()
        .filter(|r| {
            batch_refs.iter().any(|other| {
                other.hash != r.hash
                    && r.start_byte <= other.start_byte
                    && other.end_byte <= r.end_byte
            })
        })
        .map(|r| r.hash.clone())
        .collect();

    let mut plan: Vec<PlannedSplice> = Vec::with_capacity(intents.len());
    for (intent, dag_ref) in intents.iter().zip(batch_refs.iter()) {
        let node = find_by_hash_under_any(&parsed.root, &intent.target_hash, &ancestor_hashes)
            .or_else(|| {
                // Fall back to the nest-resolved span from the batch ref.
                find_by_hash_under_any(&parsed.root, &dag_ref.hash, &ancestor_hashes)
            })
            .ok_or_else(|| SurgeryError::TargetMissing {
                path: path.to_string(),
                hash: intent.target_hash.0.clone(),
            })?;
        // Prefer the batch-resolved span when find_by_hash is ambiguous.
        let span = if node.start_byte == dag_ref.start_byte && node.end_byte == dag_ref.end_byte {
            SourceSpan::from_node(node)
        } else {
            SourceSpan {
                start_byte: dag_ref.start_byte,
                end_byte: dag_ref.end_byte,
                start_row: node.start_row,
                start_column: node.start_column,
                end_row: node.end_row,
                end_column: node.end_column,
            }
        };
        // Re-derive span entirely from dag_ref bytes for fidelity/offset math.
        let span =
            SourceSpan::from_bytes(source, dag_ref.start_byte, dag_ref.end_byte).unwrap_or(span);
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
            // AGENT-3706: novel splice rail — IR materialize (not K_core template).
            SurgeryOp::AstSpliceV1 { ir } => {
                let frag = crate::ast_splice::emit_from_ir(ir, original).map_err(|err| {
                    SurgeryError::InvalidIntent {
                        detail: format!("{} ({})", err, err.refuse_code()),
                    }
                })?;
                ("ast_splice_v1", Some(AST_SPLICE_KIND.to_string()), frag)
            }
        };

        // DECODER-502: interpolate Inject fragments into the original layout
        // (indent-aware). Replace/Excise/AstSplice write exactly into the mapped span.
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

    // Apply from high to low offsets so disjoint earlier spans stay valid.
    // DECODER-503: after each splice, adjust ancestor spans still in the plan
    // so nested parent locks remain mathematically consistent with child edits.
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
    // Preserve original spans for fidelity before nested adjustments mutate plan.
    let original_spans: Vec<SourceSpan> = plan.iter().map(|s| s.span.clone()).collect();

    for idx in 0..plan.len() {
        let (is_inject, insert_at, start, remove_end, text_len, text_bytes) = {
            let splice = &plan[idx];
            (
                splice.is_inject,
                splice.insert_at,
                splice.span.start_byte,
                splice.remove_end,
                splice.text.len(),
                splice.text.as_bytes().to_vec(),
            )
        };

        let delta: isize = if is_inject {
            bytes.splice(insert_at..insert_at, text_bytes.iter().copied());
            injected += 1;
            let orig = &original_spans[idx];
            fidelity_edits.push((
                SourceSpan {
                    start_byte: orig.end_byte,
                    end_byte: orig.end_byte,
                    start_row: orig.end_row,
                    start_column: orig.end_column,
                    end_row: orig.end_row,
                    end_column: orig.end_column,
                },
                text_len,
            ));
            text_len as isize
        } else {
            let removed = remove_end.saturating_sub(start);
            bytes.splice(start..remove_end, text_bytes.iter().copied());
            if text_len == 0 {
                excised += 1;
            } else {
                replaced += 1;
            }
            fidelity_edits.push((original_spans[idx].clone(), text_len));
            text_len as isize - removed as isize
        };

        {
            let splice = &plan[idx];
            edits.push(SurgeryEdit {
                target_hash: splice.target_hash.clone(),
                operation: splice.operation.clone(),
                replacement_kind: splice.replacement_kind.clone(),
                // Report original (pre-race) coordinates for fidelity / CLI.
                start_byte: original_spans[idx].start_byte,
                end_byte: original_spans[idx].end_byte,
                start_row: original_spans[idx].start_row,
                start_column: original_spans[idx].start_column,
                end_row: original_spans[idx].end_row,
                end_column: original_spans[idx].end_column,
                excised_len: splice.excised_len,
                injected_len: text_len,
            });
            debug!(
                target_hash = %splice.target_hash.as_str(),
                op = %splice.operation,
                start_byte = original_spans[idx].start_byte,
                end_byte = original_spans[idx].end_byte,
                start_row = original_spans[idx].start_row,
                end_row = original_spans[idx].end_row,
                "applied surgical splice with mapped span"
            );
        }

        if delta != 0 {
            let pivot = if is_inject { insert_at } else { start };
            for later in plan.iter_mut().skip(idx + 1) {
                // Ancestor containing this splice: adjust end bound only.
                if later.span.start_byte <= pivot && later.remove_end >= remove_end.max(insert_at) {
                    later.remove_end = offset_saturating(later.remove_end, delta);
                    later.span.end_byte = offset_saturating(later.span.end_byte, delta);
                    if later.is_inject {
                        later.insert_at = offset_saturating(later.insert_at, delta);
                    }
                } else if later.span.start_byte >= remove_end.max(insert_at) {
                    // Strictly after the splice: shift fully.
                    later.span.start_byte = offset_saturating(later.span.start_byte, delta);
                    later.span.end_byte = offset_saturating(later.span.end_byte, delta);
                    later.insert_at = offset_saturating(later.insert_at, delta);
                    later.remove_end = offset_saturating(later.remove_end, delta);
                }
            }
        }
    }

    let modified_source =
        String::from_utf8(bytes).map_err(|err| SurgeryError::Reparse(err.to_string()))?;

    // DECODER-502 DoD: surrounding formatting must remain 100% identical.
    // DECODER-503: nested child edits subsumed by an ancestor splice are
    // coalesced so the multi-edit outside-identity checker (non-overlapping)
    // still holds — the outer span accounts for the whole region.
    let fidelity_edits = coalesce_nested_fidelity_edits(fidelity_edits);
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
        topo_schedule: Some(topo_schedule),
        race,
    })
}

fn offset_saturating(value: usize, delta: isize) -> usize {
    if delta >= 0 {
        value.saturating_add(delta as usize)
    } else {
        value.saturating_sub((-delta) as usize)
    }
}

/// Drop fidelity records strictly contained in another edit's original span.
///
/// When a parent Excise/Replace covers descendant splices applied earlier under
/// topological locking, only the outermost span is meaningful for outside-span
/// identity. Inner records would otherwise look like overlapping multi-edits.
fn coalesce_nested_fidelity_edits(edits: Vec<(SourceSpan, usize)>) -> Vec<(SourceSpan, usize)> {
    if edits.len() <= 1 {
        return edits;
    }
    let mut keep = vec![true; edits.len()];
    for i in 0..edits.len() {
        for j in 0..edits.len() {
            if i == j || !keep[i] {
                continue;
            }
            let (a, _) = &edits[i];
            let (b, _) = &edits[j];
            let b_contains_a = b.start_byte <= a.start_byte
                && a.end_byte <= b.end_byte
                && (b.start_byte < a.start_byte || a.end_byte < b.end_byte);
            if b_contains_a {
                keep[i] = false;
            }
        }
    }
    let mut out: Vec<(SourceSpan, usize)> = edits
        .into_iter()
        .enumerate()
        .filter_map(|(i, e)| keep[i].then_some(e))
        .collect();
    out.sort_by_key(|(span, _)| span.start_byte);
    out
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
