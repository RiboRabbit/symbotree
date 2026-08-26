//! Local AST Surgery Decoder (DECODER-500 / DECODER-501 / DECODER-502 /
//! DECODER-503 / DECODER-504 / INSTRUMENT-603 USDT NOP injection).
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
//! 7. **DECODER-504:** transactional workspace with \(O(1)\) AST memory
//!    rollback — Stage 4 Deny (Z3 timeout / Cascading Constraint Fallback)
//!    aborts the in-memory transaction by restoring live pointers to the last
//!    verified \(H_{cached}\) baseline without a full-file re-parse. Terminal
//!    failure never writes durable disk or SQLite.
//! 8. **INSTRUMENT-603:** identify high-risk nodes in JIT/GC languages and
//!    inject USDT NOP anchors prior to local compilation so bpftime can
//!    attach by static marker rather than shifting physical addresses.
//!
//! Decoder admission stays behind ENGINE-402/403 SMT approval
//! ([`admit_approved_intents`]); unapproved batches never mutate source.

pub mod admit;
pub mod ast_splice;
pub mod codegen;
pub mod compile;
pub mod fidelity;
pub mod greenfield;
pub mod intent;
pub mod localize;
pub mod media_adapter;
pub mod rollback;
pub mod surgery;
pub mod symbodoc;
pub mod topo_lock;
pub mod usdt;
pub mod verify_bundle;

pub use admit::{admit_approved_intents, AdmissionError, AdmissionGate};
pub use ast_splice::{
    compute_h_struct, emit_from_ir, language_from_ir, materialize_cst, prefer_template_over_novel,
    report_to_json, run_ast_splice_v1, splice_smt_deadline, validate_ir, AstSpliceAttemptReport,
    AstSpliceError, AstSpliceReport, NOVEL_PLANS, SPLICE_TICKET,
};
pub use codegen::{
    cov_k_core, emit_cpp_heal_off_by_one, emit_cpp_pgo_optimized_sort,
    emit_cpp_quant_execution_module, emit_cpp_self_hosted_encoder, emit_cpp_self_hosted_parser,
    emit_cpp_self_hosted_patcher, emit_replacement, emit_rust_heal_off_by_one,
    emit_rust_parameterized_query, has_local_template, is_core_kind, language_from_core_display,
    CodegenError, ALLOWED_SURGERY_KINDS, K_CORE, L_CORE, L_CORE_DISPLAY,
};
pub use compile::{
    compile_cpp_binary, compile_native, cpp_toolchain_available, CompileError, CompileReport,
    NativeCompiler,
};
pub use fidelity::{
    assert_diff_local_to_spans, assert_outside_byte_identity, byte_to_point, evaluate_fidelity,
    interpolate_fragment, leading_indent_at, prepare_injection_fragment, unified_diff,
    FidelityError, FidelityReport, SourceSpan, SpanFidelity,
};
pub use greenfield::{
    emit_empty_module, greenfield_inject_intent, h_crate, h_crate_hex, h_file, h_file_hex,
    is_crate_root_hash, is_file_root_hash, is_greenfield_anchor_hash, is_greenfield_request,
    materialize_greenfield, resolve_under_root, wants_crate_root, GreenfieldError,
    GreenfieldReport, CRATE_ROOT_KIND, EMPTY_MODULE_KIND, FILE_ROOT_KIND, GREENFIELD_ANCHOR_NAME,
    GREENFIELD_TICKET,
};
pub use intent::{
    parse_intent_batch, parse_intent_batch_str, parse_surgery_intent, validate_structural_intent,
    IntentParseError,
};
pub use localize::{
    find_all_by_hash, find_by_hash, find_by_hash_under_any, find_named_subtree, localize_intent,
    localize_intents, LocalizationError,
};
pub use media_adapter::{
    admit_media_under_budget, apply_media_adapter_source, classify_media_path,
    default_verify_fixtures, is_ast_source_path, is_lockfile_path, knapsack_evict_b,
    markdown_sections, media_cost_tokens, parse_atx_heading, refuse_path_escape,
    run_adapter_verify_suite, BudgetItem, JsonPatchOp, MdSection, MediaAdapterError,
    MediaAdapterReport, MediaKind, MediaPatch, VerifyFixture, VerifySuiteReport,
    KNAPSACK_EXACT_CELL_CAP, LOCKFILE_BASENAMES, MEDIA_ADAPTER_KIND, MEDIA_ADAPTER_SCHEMA,
    MEDIA_ADAPTER_TICKET,
};
pub use rollback::{
    excise_with_stage4_guard, is_stage4_deny, rollback_after_stage4_deny, stage4_deny_reason,
    CachedSubtreePin, RollbackError, RollbackReport, Stage4DenyReason, Stage4GuardOptions,
    SurgeryWorkspace, TxnOutcome, TxnState, VerifiedBaseline,
};
pub use surgery::{
    apply_surgery, apply_surgery_cached, apply_surgery_concurrent,
    apply_surgery_same_millisecond_race, SurgeryEdit, SurgeryError, SurgeryReport,
};
pub use symbodoc::{
    claim_to_budget_item, claim_token_cost, compact_marker, compute_evidence_content_hash,
    compute_h_claim, docs_pack, docs_pack_gated, docs_pack_gated_with, extract_markdown_claims,
    extract_openapi_claims, fits_after_must_split, freshness_honesty, needs_must_split,
    query_neighborhood, vant_hoff_pi, CiteError, Claim, ClaimCache, ClaimModality, ClaimPack,
    ConflictHonesty, ConflictOpts, DocsPackOpts, EntailLabel, EvidenceSpan, ExtractReport,
    PinStore, SourceKind, B_DOCS, CARD_T_DEFAULT, DOCS_PREFIX_S_V1, MUST_SPLIT_T, P95_CARD_T,
    QUERY_NEIGHBORHOOD_CAP,
};
pub use topo_lock::{
    find_parameter_under, index_dag, nest_relation, reorder_intents_topologically,
    resolve_batch_dag_refs, resolve_concurrent_race, resolve_dag_ref, resolve_dag_ref_under,
    schedule_topological, simulate_same_millisecond_race, ConcurrentIntent, ConflictPolicy,
    DagLockError, DagLockManager, DagNodeRef, NestRelation, RaceReport, RejectedIntent,
    SharedTopoGate, TopoSchedule,
};
pub use usdt::{
    emit_usdt_nop, extract_usdt_markers_from_source, identify_jit_high_risk_from_source,
    identify_jit_high_risk_targets, inject_usdt_nops, inject_usdt_nops_for_jit_source,
    is_jit_language, java_usdt_helper_source, usdt_attach_key, usdt_probe_name, UsdtInjectReport,
    UsdtMarker, USDT_MARKER_PREFIX, USDT_PROVIDER,
};
pub use verify_bundle::{
    attach_verify_honesty, classify_media, default_escape_fixtures, refuse_durable_on_verify_fail,
    run_verify_bundle, run_verify_escape_suite, EscapeFixture, EscapeSuiteReport, MediaClass,
    VerifyBundleReport, VerifyBundleRequest, VerifyStageKind, VerifyStageResult,
    VERIFY_DEADLINE_MS, VERIFY_TICKET,
};

use serde::{Deserialize, Serialize};
use symbotree_cache::AstCache;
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
    /// DECODER-504: present when Stage 4 Deny aborted the workspace transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback: Option<RollbackReport>,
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
        rollback: None,
    })
}

/// Decode under a DECODER-504 transactional workspace.
///
/// When `gatekeeping` is a Stage 4 Deny (Z3 timeout / Cascading Constraint
/// Fallback), speculative excision is aborted with an \(O(1)\) pointer reset
/// and the returned [`DecodeReport`] carries a [`RollbackReport`]. Durable
/// disk / SQLite are never written on that path.
///
/// Approved (or ungated) batches commit optionally into `cache` when
/// `commit_cache` is set; `durable_path` + `commit_durable` gate filesystem
/// writes the same way.
pub fn decode_with_rollback(
    cache: &mut AstCache,
    request: &DecodeRequest,
    gatekeeping: Option<&GatekeepingReport>,
    durable_path: Option<&std::path::Path>,
    commit_durable: bool,
    commit_cache: bool,
) -> Result<DecodeReport, SurgeryError> {
    // Stage 4 Deny short-circuit: still exercise mid-excision rollback when
    // caller supplied intents (DoD: timeout during complex subtree excision).
    if let Some(gate) = gatekeeping {
        if is_stage4_deny(gate) {
            if request.require_smt_admission && request.intents.is_empty() {
                return Err(SurgeryError::AdmissionDenied {
                    reason: format!("Stage 4 Deny ({:?}): decoder not admitted", gate.verdict),
                });
            }
            let intents = if request.intents.is_empty() {
                return Err(SurgeryError::AdmissionDenied {
                    reason: "Stage 4 Deny with empty intent list".into(),
                });
            } else {
                request.intents.clone()
            };
            for intent in &intents {
                validate_structural_intent(intent).map_err(|err| SurgeryError::InvalidIntent {
                    detail: err.to_string(),
                })?;
            }
            let rollback = rollback_after_stage4_deny(
                cache,
                &request.path,
                &request.source,
                request.language,
                &intents,
                gate,
                durable_path,
            )?;
            return Ok(DecodeReport {
                path: request.path.clone(),
                applied: 0,
                excised: 0,
                injected: 0,
                replaced: 0,
                modified_source: request.source.clone(),
                target_hashes: intents.iter().map(|i| i.target_hash.clone()).collect(),
                edits: vec![],
                reparsed_ok: true,
                node_count_before: 0,
                node_count_after: 0,
                compile: None,
                llm_syntax_bypassed: true,
                fidelity: crate::fidelity::FidelityReport {
                    outside_identical: true,
                    diff_local_to_targets: true,
                    spans: vec![],
                    unified_diff: String::new(),
                },
                topo_schedule: None,
                race: None,
                rollback: Some(rollback),
            });
        }
    }

    let intents = if request.require_smt_admission {
        let gate = gatekeeping.ok_or(SurgeryError::AdmissionDenied {
            reason: "SMT gatekeeping report required for decoder admission".into(),
        })?;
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

    match excise_with_stage4_guard(
        cache,
        &request.path,
        &request.source,
        request.language,
        &intents,
        Stage4GuardOptions {
            gatekeeping,
            durable_path,
            commit_durable,
            commit_cache,
        },
    )? {
        TxnOutcome::Committed { surgery } => Ok(DecodeReport {
            path: request.path.clone(),
            applied: surgery.applied,
            excised: surgery.excised,
            injected: surgery.injected,
            replaced: surgery.replaced,
            modified_source: surgery.modified_source,
            target_hashes: surgery.target_hashes,
            edits: surgery.edits,
            reparsed_ok: surgery.reparsed_ok,
            node_count_before: surgery.node_count_before,
            node_count_after: surgery.node_count_after,
            compile: None,
            llm_syntax_bypassed: true,
            fidelity: surgery.fidelity,
            topo_schedule: surgery.topo_schedule,
            race: surgery.race,
            rollback: None,
        }),
        TxnOutcome::RolledBack { rollback, .. } => Ok(DecodeReport {
            path: request.path.clone(),
            applied: 0,
            excised: 0,
            injected: 0,
            replaced: 0,
            modified_source: request.source.clone(),
            target_hashes: intents.iter().map(|i| i.target_hash.clone()).collect(),
            edits: vec![],
            reparsed_ok: true,
            node_count_before: 0,
            node_count_after: 0,
            compile: None,
            llm_syntax_bypassed: true,
            fidelity: crate::fidelity::FidelityReport {
                outside_identical: true,
                diff_local_to_targets: true,
                spans: vec![],
                unified_diff: String::new(),
            },
            topo_schedule: None,
            race: None,
            rollback: Some(rollback),
        }),
    }
}
