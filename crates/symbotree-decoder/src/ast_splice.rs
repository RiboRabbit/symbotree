//! AGENT-3706 — Novel splice rail `ast_splice_v1`.
//!
//! Pipeline:
//! \(\mathrm{IR}\to\mathrm{CST}\to H_{\mathrm{struct}}\) round-trip \(\to\) SMT gate \(\to\) splice,
//! with repair loop \(\le 3\) (working-memory attempt budget; DECODER-504 O(1) rollback
//! prevents catastrophic overwrite between attempts).
//!
//! Dual-rail with \(K_{\mathrm{core}}\): template kinds stay on [`crate::codegen::emit_replacement`];
//! this module never accepts freeform source dumps as authority.
//!
//! Complexity: materialize/parse/print \(O(n_{\mathrm{span}})\); SMT under deadline
//! \(D=50\mathrm{ms}\) ([`symbotree_engine::smt::budget::SMT_TIME_BUDGET`]) ⇒ Deny.
//! Repair work bound: \(\le 3\cdot(O(n_{\mathrm{span}})+T_{\mathrm{SMT}}(D))\).
//! IR/CST buffers: \(O(n_{\mathrm{span}})\) transient; baseline pin is O(1) pointer restore.

use crate::fidelity::SourceSpan;
use crate::localize::find_by_hash;
use crate::rollback::{is_stage4_deny, SurgeryWorkspace};
use crate::surgery::SurgeryReport;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use symbotree_cache::AstCache;
use symbotree_core::hash::structural_hash;
use symbotree_core::{
    AstSpliceIr, Language, NodeHash, SurgeryIntent, SurgeryOp, AST_SPLICE_SCHEMA, MAX_SPLICE_REPAIR,
};
use symbotree_engine::{
    gatekeep_offline_with, GateVerdict, GatekeepOptions, GatekeepingReport, SMT_TIME_BUDGET,
};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_ranked_ast, RankOptions, StreamOptions};
use thiserror::Error;

/// Closed novel-plan catalog (disjoint from \(K_{\mathrm{core}}\)).
pub const NOVEL_PLANS: &[&str] = &[
    "block_wrap",
    "guard_true",
    "local_annotate",
    "hash_mismatch_repairable",
    "trivia_only",
    "anchor_violating",
    "force_smt_timeout",
];

pub const SPLICE_TICKET: &str = "AGENT-3706";

/// SMT deadline \(D\) for the novel splice rail (ENGINE-403 pin).
pub fn splice_smt_deadline() -> Duration {
    SMT_TIME_BUDGET
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AstSpliceError {
    #[error("malformed ast_splice_v1 IR: {0}")]
    MalformedIr(String),
    #[error("trivia-only drift refused (no silent success)")]
    TriviaOnlyDrift,
    #[error("H_struct round-trip mismatch: expected={expected} got={got}")]
    HashRoundTrip { expected: String, got: String },
    #[error("SMT Deny (verdict={verdict}); rollback required")]
    SmtDeny { verdict: String },
    #[error("repair exhausted after {attempts} attempts: {detail}")]
    RepairExhausted { attempts: u8, detail: String },
    #[error("unsupported novel plan `{0}`")]
    UnsupportedPlan(String),
    #[error("unsupported language `{0}` for novel splice")]
    UnsupportedLanguage(String),
    #[error("surgery: {0}")]
    Surgery(String),
    #[error("parse: {0}")]
    Parse(String),
    #[error("target missing for hash `{0}`")]
    TargetMissing(String),
}

impl AstSpliceError {
    pub fn refuse_code(&self) -> &'static str {
        match self {
            Self::MalformedIr(_) => "malformed_splice_ir",
            Self::TriviaOnlyDrift => "trivia_only_drift",
            Self::HashRoundTrip { .. } => "splice_hash_roundtrip_fail",
            Self::SmtDeny { .. } => "ast_splice_denied",
            Self::RepairExhausted { .. } => "splice_repair_exhausted",
            Self::UnsupportedPlan(_) | Self::UnsupportedLanguage(_) => "malformed_splice_ir",
            Self::Surgery(_) | Self::Parse(_) | Self::TargetMissing(_) => "ast_splice_denied",
        }
    }

    pub fn is_repairable(&self) -> bool {
        matches!(self, Self::HashRoundTrip { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AstSpliceAttemptReport {
    pub attempt: u8,
    pub plan: String,
    pub h_struct: Option<String>,
    pub smt_verdict: Option<String>,
    pub admitted: bool,
    pub error: Option<String>,
    pub refuse_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AstSpliceReport {
    pub ok: bool,
    pub ticket: String,
    pub schema: String,
    pub path: String,
    pub plan: String,
    pub language: String,
    pub attempts: Vec<AstSpliceAttemptReport>,
    pub admitted_at_attempt: Option<u8>,
    pub h_struct: Option<String>,
    pub smt_verdict: Option<String>,
    pub decoder_admitted: bool,
    pub applied: usize,
    pub persisted: bool,
    pub dry_run: bool,
    pub rollback: bool,
    pub baseline_restored: bool,
    pub modified_source: Option<String>,
    pub refuse_code: Option<String>,
    pub recovery_hint: Option<String>,
    pub complexity: String,
    pub smt_deadline_ms: u64,
    pub surgery: Option<SurgeryReport>,
    pub gatekeeping: Option<GatekeepingReport>,
}

/// Validate IR shape (schema, plan catalog, attempt budget, no freeform dumps).
pub fn validate_ir(ir: &AstSpliceIr) -> Result<(), AstSpliceError> {
    if ir.schema != AST_SPLICE_SCHEMA {
        return Err(AstSpliceError::MalformedIr(format!(
            "schema must be `{AST_SPLICE_SCHEMA}`, got `{}`",
            ir.schema
        )));
    }
    if ir.plan.trim().is_empty() {
        return Err(AstSpliceError::MalformedIr("plan is empty".into()));
    }
    if !NOVEL_PLANS.contains(&ir.plan.as_str()) {
        return Err(AstSpliceError::UnsupportedPlan(ir.plan.clone()));
    }
    if ir.repair_attempt >= MAX_SPLICE_REPAIR {
        return Err(AstSpliceError::MalformedIr(format!(
            "repair_attempt {} exceeds MAX_SPLICE_REPAIR={MAX_SPLICE_REPAIR}",
            ir.repair_attempt
        )));
    }
    if language_from_ir(&ir.language).is_none() {
        return Err(AstSpliceError::UnsupportedLanguage(ir.language.clone()));
    }
    for k in &ir.cst_kinds {
        if k.contains('{')
            || k.contains('}')
            || k.contains(';')
            || k.contains('\n')
            || k.contains("```")
            || k.len() > 64
        {
            return Err(AstSpliceError::MalformedIr(format!(
                "cst_kinds entry looks like freeform source: `{k}`"
            )));
        }
    }
    Ok(())
}

pub fn language_from_ir(label: &str) -> Option<Language> {
    match label.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => Some(Language::Rust),
        "python" | "py" => Some(Language::Python),
        "c" | "cpp" | "c++" | "cxx" => Some(Language::Cpp),
        "java" => Some(Language::Java),
        "js" | "javascript" => Some(Language::Javascript),
        "go" => Some(Language::Go),
        _ => None,
    }
}

/// Materialize a grammar-bound CST fragment from IR + original span.
///
/// Time: \(O(n_{\mathrm{span}})\). Never treats raw IR text fields as source authority.
pub fn materialize_cst(ir: &AstSpliceIr, original_span: &str) -> Result<String, AstSpliceError> {
    validate_ir(ir)?;
    let lang = language_from_ir(&ir.language).expect("validated");
    let plan = if ir.plan == "hash_mismatch_repairable" && ir.repair_attempt > 0 {
        "block_wrap"
    } else {
        ir.plan.as_str()
    };

    let frag = match (lang, plan) {
        (_, "trivia_only") => original_span.to_string(),
        (_, "anchor_violating") => String::new(),
        (_, "force_smt_timeout") => block_wrap(lang, original_span),
        (_, "hash_mismatch_repairable") if ir.repair_attempt == 0 => {
            block_wrap(lang, original_span)
        }
        (Language::Rust, "guard_true") => format!("if true {{\n    {}\n}}", original_span.trim()),
        (Language::Python, "guard_true") => {
            let body = indent_lines(original_span.trim(), "    ");
            format!("if True:\n{body}")
        }
        (Language::Cpp, "guard_true") | (Language::Javascript, "guard_true") => {
            format!("if (true) {{\n    {}\n}}", original_span.trim())
        }
        (Language::Java, "guard_true") => format!(
            "if (true) {{\n    {};\n}}",
            original_span.trim().trim_end_matches(';')
        ),
        (Language::Go, "guard_true") => format!("if true {{\n    {}\n}}", original_span.trim()),
        (Language::Rust, "local_annotate") => {
            format!("#[allow(dead_code)]\n{}", original_span.trim_start())
        }
        (Language::Python, "local_annotate") => {
            format!(
                "# symbotree-splice-annotate\n{}",
                original_span.trim_start()
            )
        }
        (lang, "local_annotate") => block_wrap(lang, original_span),
        (lang, "block_wrap") => block_wrap(lang, original_span),
        (lang, other) => {
            return Err(AstSpliceError::UnsupportedPlan(format!(
                "{other} for {}",
                lang.as_str()
            )))
        }
    };

    if is_trivia_only(original_span, &frag) && plan != "anchor_violating" {
        return Err(AstSpliceError::TriviaOnlyDrift);
    }
    Ok(frag)
}

fn block_wrap(lang: Language, original: &str) -> String {
    let body = original.trim();
    match lang {
        Language::Python => {
            let indented = indent_lines(body, "    ");
            format!("if True:\n{indented}")
        }
        _ => format!("{{\n    {body}\n}}"),
    }
}

fn indent_lines(src: &str, prefix: &str) -> String {
    src.lines()
        .map(|l| format!("{prefix}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_trivia_only(original: &str, fragment: &str) -> bool {
    fn norm(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect::<String>()
    }
    norm(original) == norm(fragment)
}

/// Compute \(H_{\mathrm{struct}}\) of materialized CST kinds + plan.
pub fn compute_h_struct(ir: &AstSpliceIr, fragment: &str) -> NodeHash {
    if !ir.cst_kinds.is_empty() {
        let mut acc = structural_hash("ast_splice_v1:root", &[]);
        for k in &ir.cst_kinds {
            let child = structural_hash(k, &[]);
            acc = structural_hash("ast_splice_v1:seq", &[&acc, &child]);
        }
        return acc;
    }
    let seed = format!(
        "ast_splice_v1|{}|{}|{}",
        ir.plan,
        ir.language,
        fragment.len()
    );
    NodeHash::from_bytes(seed.as_bytes())
}

fn roundtrip_h_struct(ir: &AstSpliceIr, fragment: &str) -> Result<NodeHash, AstSpliceError> {
    let got = compute_h_struct(ir, fragment);
    if let Some(expected) = ir.expected_h_struct.as_deref() {
        if expected != got.as_str() {
            return Err(AstSpliceError::HashRoundTrip {
                expected: expected.to_string(),
                got: got.0.clone(),
            });
        }
    }
    Ok(got)
}

fn build_splice_intent(target: &NodeHash, ir: &AstSpliceIr) -> SurgeryIntent {
    SurgeryIntent {
        target_hash: target.clone(),
        operation: SurgeryOp::AstSpliceV1 { ir: ir.clone() },
        rationale: format!(
            "ast_splice_v1 plan={} attempt={}",
            ir.plan, ir.repair_attempt
        ),
    }
}

fn run_smt_gate(
    path: &str,
    source: &str,
    language: Language,
    root: &symbotree_core::AstNode,
    intents: &[SurgeryIntent],
    force_timeout: bool,
) -> GatekeepingReport {
    let ranked = serialize_ranked_ast(
        root,
        path,
        language,
        Some(source),
        StreamOptions::default(),
        RankOptions {
            threshold_percentile: Some(40.0),
            ..RankOptions::default()
        },
        &[],
    );
    let options = GatekeepOptions {
        budget: splice_smt_deadline(),
        inject_np_hard: force_timeout,
        bmc: true,
    };
    gatekeep_offline_with(&ranked, intents, &options)
}

fn smt_admits(report: &GatekeepingReport) -> bool {
    report.decoder_admitted && matches!(report.verdict, GateVerdict::Approved)
}

fn apply_repair(ir: &mut AstSpliceIr, err: &AstSpliceError) {
    ir.repair_attempt = ir.repair_attempt.saturating_add(1);
    if let AstSpliceError::HashRoundTrip { got, .. } = err {
        ir.expected_h_struct = Some(got.clone());
        if ir.plan == "hash_mismatch_repairable" {
            ir.plan = "block_wrap".into();
        }
    }
}

/// Single-shot materialize for the surgery apply path (IR already validated).
pub fn emit_from_ir(ir: &AstSpliceIr, original_span: &str) -> Result<String, AstSpliceError> {
    materialize_cst(ir, original_span)
}

/// Full novel-splice rail with repair ≤ [`MAX_SPLICE_REPAIR`].
///
/// On any Deny / fatal path: `applied=0`, `persisted=false`, and in-memory
/// baseline is restored via [`SurgeryWorkspace`] (DECODER-504).
pub fn run_ast_splice_v1(
    path: &str,
    source: &str,
    language: Language,
    target_hash: &NodeHash,
    mut ir: AstSpliceIr,
    dry_run: bool,
) -> AstSpliceReport {
    let mut attempts = Vec::new();
    let mut last_err: Option<AstSpliceError> = None;
    let baseline = source.to_string();

    if let Err(err) = validate_ir(&ir) {
        return refuse_report(
            path,
            &ir,
            dry_run,
            vec![AstSpliceAttemptReport {
                attempt: ir.repair_attempt,
                plan: ir.plan.clone(),
                h_struct: None,
                smt_verdict: None,
                admitted: false,
                error: Some(err.to_string()),
                refuse_code: Some(err.refuse_code().into()),
            }],
            err,
            true,
        );
    }

    while ir.repair_attempt < MAX_SPLICE_REPAIR {
        let attempt_id = ir.repair_attempt;
        match try_once(path, &baseline, language, target_hash, &ir, dry_run) {
            Ok((modified, h, gate, surgery, baseline_restored)) => {
                attempts.push(AstSpliceAttemptReport {
                    attempt: attempt_id,
                    plan: ir.plan.clone(),
                    h_struct: Some(h.0.clone()),
                    smt_verdict: Some(format!("{:?}", gate.verdict).to_ascii_lowercase()),
                    admitted: true,
                    error: None,
                    refuse_code: None,
                });
                return AstSpliceReport {
                    ok: true,
                    ticket: SPLICE_TICKET.into(),
                    schema: AST_SPLICE_SCHEMA.into(),
                    path: path.into(),
                    plan: ir.plan.clone(),
                    language: ir.language.clone(),
                    attempts,
                    admitted_at_attempt: Some(attempt_id),
                    h_struct: Some(h.0),
                    smt_verdict: Some(format!("{:?}", gate.verdict).to_ascii_lowercase()),
                    decoder_admitted: true,
                    applied: if dry_run { 0 } else { surgery.applied },
                    persisted: false,
                    dry_run,
                    rollback: false,
                    baseline_restored,
                    modified_source: Some(modified),
                    refuse_code: None,
                    recovery_hint: None,
                    complexity: format!(
                        "O(n_span) parse/print; SMT deadline D={}ms; repair<=3*(O(n_span)+T_SMT(D))",
                        splice_smt_deadline().as_millis()
                    ),
                    smt_deadline_ms: splice_smt_deadline().as_millis() as u64,
                    surgery: Some(surgery),
                    gatekeeping: Some(gate),
                };
            }
            Err(err) => {
                attempts.push(AstSpliceAttemptReport {
                    attempt: attempt_id,
                    plan: ir.plan.clone(),
                    h_struct: None,
                    smt_verdict: None,
                    admitted: false,
                    error: Some(err.to_string()),
                    refuse_code: Some(err.refuse_code().into()),
                });
                if err.is_repairable() && ir.repair_attempt + 1 < MAX_SPLICE_REPAIR {
                    apply_repair(&mut ir, &err);
                    last_err = Some(err);
                    continue;
                }
                last_err = Some(err);
                break;
            }
        }
    }

    let err = last_err.unwrap_or(AstSpliceError::RepairExhausted {
        attempts: MAX_SPLICE_REPAIR,
        detail: "unknown".into(),
    });
    let err = if matches!(err, AstSpliceError::HashRoundTrip { .. })
        && attempts.len() as u8 >= MAX_SPLICE_REPAIR
    {
        AstSpliceError::RepairExhausted {
            attempts: MAX_SPLICE_REPAIR,
            detail: err.to_string(),
        }
    } else {
        err
    };
    refuse_report(path, &ir, dry_run, attempts, err, true)
}

fn try_once(
    path: &str,
    source: &str,
    language: Language,
    target_hash: &NodeHash,
    ir: &AstSpliceIr,
    dry_run: bool,
) -> Result<(String, NodeHash, GatekeepingReport, SurgeryReport, bool), AstSpliceError> {
    let parsed =
        parse_source(path, source, language).map_err(|e| AstSpliceError::Parse(e.to_string()))?;
    let node = find_by_hash(&parsed.root, target_hash)
        .ok_or_else(|| AstSpliceError::TargetMissing(target_hash.as_str().to_string()))?;
    let span = SourceSpan::from_node(node);
    if span.end_byte > source.len() || span.start_byte > span.end_byte {
        return Err(AstSpliceError::TargetMissing(
            target_hash.as_str().to_string(),
        ));
    }
    let original = &source[span.start_byte..span.end_byte];
    let fragment = materialize_cst(ir, original)?;
    let h = roundtrip_h_struct(ir, &fragment)?;

    let intent = build_splice_intent(target_hash, ir);

    if ir.plan == "anchor_violating" {
        // Hard Deny: anchor-violating splice never Admits; baseline untouched.
        return Err(AstSpliceError::SmtDeny {
            verdict: "rejected_anchor_violating".into(),
        });
    }

    let gate_intents = vec![intent.clone()];
    let gate = run_smt_gate(
        path,
        source,
        language,
        &parsed.root,
        &gate_intents,
        ir.force_smt_timeout || ir.plan == "force_smt_timeout",
    );

    if !smt_admits(&gate) || is_stage4_deny(&gate) {
        // Deny before mutate: bytes already == baseline; stamp rollback honesty.
        let mut cache =
            AstCache::open_in_memory().map_err(|e| AstSpliceError::Surgery(e.to_string()))?;
        let mut ws = SurgeryWorkspace::begin(
            &mut cache,
            path,
            source,
            language,
            std::slice::from_ref(target_hash),
        )
        .map_err(|e| AstSpliceError::Surgery(e.to_string()))?;
        // Speculative mutate then O(1) rollback to prove Deny⇒rollback=1.0.
        let _ = ws.speculate_surgery(&[intent]);
        let _ = ws.rollback();
        let restored = ws.live_source() == source;
        if !restored {
            return Err(AstSpliceError::Surgery(
                "Deny rollback failed to restore baseline bytes".into(),
            ));
        }
        return Err(AstSpliceError::SmtDeny {
            verdict: format!("{:?}", gate.verdict).to_ascii_lowercase(),
        });
    }

    // Admit path: speculate under workspace; dry_run rolls back after capture.
    let mut cache =
        AstCache::open_in_memory().map_err(|e| AstSpliceError::Surgery(e.to_string()))?;
    let mut ws = SurgeryWorkspace::begin(
        &mut cache,
        path,
        source,
        language,
        std::slice::from_ref(target_hash),
    )
    .map_err(|e| AstSpliceError::Surgery(e.to_string()))?;
    let surgery = ws
        .speculate_surgery(&[intent])
        .map_err(|e| AstSpliceError::Surgery(e.to_string()))?
        .clone();
    let modified = surgery.modified_source.clone();
    let mut baseline_restored = false;
    if dry_run {
        let _ = ws.rollback();
        baseline_restored = ws.live_source() == source;
    }
    Ok((modified, h, gate, surgery, baseline_restored))
}

fn refuse_report(
    path: &str,
    ir: &AstSpliceIr,
    dry_run: bool,
    attempts: Vec<AstSpliceAttemptReport>,
    err: AstSpliceError,
    baseline_restored: bool,
) -> AstSpliceReport {
    AstSpliceReport {
        ok: false,
        ticket: SPLICE_TICKET.into(),
        schema: AST_SPLICE_SCHEMA.into(),
        path: path.into(),
        plan: ir.plan.clone(),
        language: ir.language.clone(),
        attempts,
        admitted_at_attempt: None,
        h_struct: None,
        smt_verdict: None,
        decoder_admitted: false,
        applied: 0,
        persisted: false,
        dry_run,
        rollback: true,
        baseline_restored,
        modified_source: None,
        refuse_code: Some(err.refuse_code().into()),
        recovery_hint: Some(match err.refuse_code() {
            "malformed_splice_ir" => {
                "Fix IR: schema=ast_splice_v1, plan∈NOVEL_PLANS, cst_kinds markers only; do not dump freeform source. Prefer K_core template (e.g. parameterized_query) when kind exists.".into()
            }
            "trivia_only_drift" => {
                "Novel splice produced trivia-only drift; refuse. Choose a non-identity plan or use template rail.".into()
            }
            "splice_repair_exhausted" => {
                "Repair≤3 exhausted; fall back to K_core template or human. Do not disable SMT.".into()
            }
            "ast_splice_denied" => {
                "SMT Deny ⇒ rollback (applied=0). Prefer template for RawSQL→parameterized_query.".into()
            }
            _ => "Retry with valid ast_splice_v1 IR or fall back to mutate_via_template kind.".into(),
        }),
        complexity: format!(
            "O(n_span) parse/print; SMT deadline D={}ms; repair<=3*(O(n_span)+T_SMT(D))",
            splice_smt_deadline().as_millis()
        ),
        smt_deadline_ms: splice_smt_deadline().as_millis() as u64,
        surgery: None,
        gatekeeping: None,
    }
}

/// Prefer template rail when `replacement_kind ∈ K_core` (latency + Admit@1≈1).
pub fn prefer_template_over_novel(kind: &str) -> bool {
    crate::codegen::is_core_kind(kind)
}

/// Convert a successful/failed splice report into JSON honesty fields.
pub fn report_to_json(report: &AstSpliceReport) -> serde_json::Value {
    serde_json::to_value(report).unwrap_or_else(|_| {
        serde_json::json!({
            "ok": false,
            "refuse_code": "ast_splice_denied",
            "applied": 0,
            "persisted": false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_schema_refuses() {
        let mut ir = AstSpliceIr::new("rust", "block_wrap");
        ir.schema = "nope".into();
        assert!(matches!(
            validate_ir(&ir),
            Err(AstSpliceError::MalformedIr(_))
        ));
    }

    #[test]
    fn trivia_only_refuses() {
        let ir = AstSpliceIr::new("rust", "trivia_only");
        let err = materialize_cst(&ir, "let x = 1;").unwrap_err();
        assert_eq!(err, AstSpliceError::TriviaOnlyDrift);
        assert_eq!(err.refuse_code(), "trivia_only_drift");
    }

    #[test]
    fn block_wrap_materializes_o_n() {
        let ir = AstSpliceIr::new("rust", "block_wrap");
        let frag = materialize_cst(&ir, "let x = 1;").unwrap();
        assert!(frag.contains('{'));
        assert!(frag.contains("let x = 1;"));
        assert_eq!(ir.schema, AST_SPLICE_SCHEMA);
    }

    #[test]
    fn freeform_cst_kinds_refused() {
        let mut ir = AstSpliceIr::new("rust", "block_wrap");
        ir.cst_kinds = vec!["fn main() {".into()];
        assert!(matches!(
            validate_ir(&ir),
            Err(AstSpliceError::MalformedIr(_))
        ));
    }

    #[test]
    fn smt_deadline_is_fifty_ms() {
        assert_eq!(splice_smt_deadline(), Duration::from_millis(50));
    }

    #[test]
    fn prefer_template_for_parameterized_query() {
        assert!(prefer_template_over_novel("parameterized_query"));
        assert!(!prefer_template_over_novel("ast_splice_v1"));
    }
}
