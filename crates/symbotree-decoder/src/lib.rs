//! Local AST Surgery Decoder (DECODER-500 / DECODER-501 / DECODER-502 / DECODER-503).
//!
//! Translates abstract [`SurgeryIntent`] / [`SurgeryOp`] commands from the
//! Neuro-Symbolic Engine into targeted AST modifications executed **locally**:
//!
//! 1. Parse the Protocol Buffer–shaped structural intent contract
//!    (Excise / Inject / Replace against [`NodeHash`] only — never raw LLM syntax).
//! 2. Localize the target via SQLite [`AstCache`] \(H_{node}\) lookup.
//! 3. Perform in-memory subtree excision / node injection against the
//!    Tree-sitter AST byte spans.
//! 4. Emit native source via deterministic local codegen (LLM bypassed for syntax).
//! 5. **DECODER-502:** map byte-range + line/column offsets, interpolate the
//!    new node into the original text buffer, and assert surrounding
//!    indentation / formatting / comments remain byte-identical.
//! 6. **DECODER-503:** treat the AST as a DAG during patching; topological
//!    locking acquires leaf (child) locks before parent structural nodes so
//!    concurrent parent∩child races cannot corrupt the tree.
//!
//! Decoder admission stays behind ENGINE-402/403 SMT approval
//! ([`admit_approved_intents`]); unapproved batches never mutate source.

pub mod admit;
pub mod codegen;
pub mod compile;
pub mod fidelity;
pub mod intent;
pub mod localize;
pub mod surgery;
pub mod topo_lock;

pub use admit::{admit_approved_intents, AdmissionError, AdmissionGate};
pub use codegen::{emit_replacement, CodegenError, ALLOWED_SURGERY_KINDS};
pub use compile::{compile_native, CompileError, CompileReport, NativeCompiler};
pub use fidelity::{
    assert_diff_local_to_spans, assert_outside_byte_identity, byte_to_point, evaluate_fidelity,
    interpolate_fragment, leading_indent_at, prepare_injection_fragment, unified_diff,
    FidelityError, FidelityReport, SourceSpan, SpanFidelity,
};
pub use intent::{
    parse_intent_batch, parse_intent_batch_str, parse_surgery_intent, validate_structural_intent,
    IntentParseError,
};
pub use localize::{
    find_all_by_hash, find_by_hash, find_by_hash_under_any, find_named_subtree, localize_intent,
    localize_intents, LocalizationError,
};
pub use surgery::{
    apply_surgery, apply_surgery_cached, apply_surgery_concurrent,
    apply_surgery_same_millisecond_race, SurgeryEdit, SurgeryError, SurgeryReport,
    SurgeryWorkspace,
};
pub use topo_lock::{
    find_parameter_under, index_dag, nest_relation, reorder_intents_topologically,
    resolve_batch_dag_refs, resolve_concurrent_race, resolve_dag_ref, resolve_dag_ref_under,
    schedule_topological, simulate_same_millisecond_race, ConcurrentIntent, ConflictPolicy,
    DagLockError, DagLockManager, DagNodeRef, NestRelation, RaceReport, RejectedIntent,
    SharedTopoGate, TopoSchedule,
};

use serde::{Deserialize, Serialize};
use symbotree_core::{Language, NodeHash, SurgeryIntent};
use symbotree_engine::GatekeepingReport;

/// End-to-end decode request: SMT-approved intents + source path context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodeRequest {
    pub path: String,
    pub language: Language,
    pub source: String,
    pub intents: Vec<SurgeryIntent>,
    /// When set, intents must already be decoder-admitted by ENGINE-402/403.
    #[serde(default)]
    pub require_smt_admission: bool,
}

/// Full decode result including optional native compile verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodeReport {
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
    pub compile: Option<CompileReport>,
    pub llm_syntax_bypassed: bool,
    /// DECODER-502 strict fidelity verdict (outside-span identity + diff locality).
    pub fidelity: crate::fidelity::FidelityReport,
    /// DECODER-503 topological schedule (children-before-parents).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topo_schedule: Option<crate::topo_lock::TopoSchedule>,
    /// DECODER-503 concurrent race report when multi-agent locking was used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<crate::topo_lock::RaceReport>,
}

/// Apply structural surgery, re-parse for syntactic validity, and optionally
/// compile with a native toolchain (`gcc` / `javac`).
pub fn decode_locally(
    request: &DecodeRequest,
    gatekeeping: Option<&GatekeepingReport>,
    compiler: Option<NativeCompiler>,
) -> Result<DecodeReport, SurgeryError> {
    let intents = if request.require_smt_admission {
        let gate = gatekeeping.ok_or(SurgeryError::AdmissionDenied {
            reason: "SMT gatekeeping report required for decoder admission".into(),
        })?;
        // Admission is mandatory; prefer caller-supplied intents when present
        // (fixture / --intent-json path), otherwise take SMT-approved ones.
        if request.intents.is_empty() {
            admit_approved_intents(gate).map_err(|err| SurgeryError::AdmissionDenied {
                reason: err.to_string(),
            })?
        } else {
            let _ = admit_approved_intents(gate).map_err(|err| SurgeryError::AdmissionDenied {
                reason: err.to_string(),
            })?;
            request.intents.clone()
        }
    } else {
        request.intents.clone()
    };

    for intent in &intents {
        validate_structural_intent(intent).map_err(|err| SurgeryError::InvalidIntent {
            detail: err.to_string(),
        })?;
    }

    let report = apply_surgery(&request.path, &request.source, request.language, &intents)?;

    let compile = match compiler {
        Some(kind) => Some(
            compile_native(kind, &request.path, &report.modified_source).map_err(|err| {
                SurgeryError::CompileFailed {
                    detail: err.to_string(),
                }
            })?,
        ),
        None => None,
    };

    if let Some(c) = compile.as_ref() {
        if !c.success {
            return Err(SurgeryError::CompileFailed {
                detail: format!(
                    "native {} failed (status={:?}): {}",
                    c.compiler.as_str(),
                    c.status_code,
                    c.stderr
                ),
            });
        }
    }

    Ok(DecodeReport {
        path: request.path.clone(),
        applied: report.applied,
        excised: report.excised,
        injected: report.injected,
        replaced: report.replaced,
        modified_source: report.modified_source,
        target_hashes: report.target_hashes,
        edits: report.edits,
        reparsed_ok: report.reparsed_ok,
        node_count_before: report.node_count_before,
        node_count_after: report.node_count_after,
        compile,
        llm_syntax_bypassed: true,
        fidelity: report.fidelity,
        topo_schedule: report.topo_schedule,
        race: report.race,
    })
}
