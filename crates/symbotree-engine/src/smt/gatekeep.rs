//! Structural risk gatekeeping: approve or reject SurgeryIntent batches.
//!
//! The Local AST Surgery Decoder (DECODER-*) must only receive intents that
//! the SMT backend has mathematically approved. Rejected / timed-out batches
//! set [`GatekeepingReport::decoder_admitted`] to `false`.
//!
//! ENGINE-403 wraps every check in Bounded Model Checking (localized
//! parent+children scope) plus a hard 50ms time budget. Timeouts trigger the
//! Cascading Constraint Fallback Protocol.

use crate::smt::bmc::{
    inject_np_hard_constraints, localize_bmc_scope, localize_stream, BmcReport, CascadingFallback,
};
use crate::smt::budget::{smt_budget_from_env, SmtDeadline, SMT_TIME_BUDGET};
use crate::smt::encode::{encode_structural_constraints, CnfFormula, StructuralWorld};
use crate::smt::solver::{OfflineSmtBackend, SatResult, SmtBackend, SmtBackendKind, SolverStats};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use symbotree_core::telemetry::{try_emit_telemetry, TelemetryEvent, TelemetryKind};
use symbotree_core::{SurgeryIntent, SurgeryOp};
use symbotree_stream::RankedSymbolStream;
use tracing::info_span;

/// High-level gatekeeping verdict for a candidate intent batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdict {
    /// CNF is SAT — structural constraints hold; decoder may proceed.
    Approved,
    /// CNF is UNSAT — a Boolean control-flow boundary was violated.
    Rejected,
    /// ENGINE-403: proof aborted at the time-budget boundary (fallback).
    TimedOut,
    /// Solver backend failed (should not admit to decoder).
    Error,
}

/// Per-intent decision retained for CLI / orchestrator inspection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentGateResult {
    pub intent: SurgeryIntent,
    pub decision: GateDecision,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateDecision {
    Approved,
    Rejected,
    TimedOut,
}

/// Options for ENGINE-403 BMC + time budgeting (extends ENGINE-402).
#[derive(Debug, Clone)]
pub struct GatekeepOptions {
    /// Hard SMT wall/CPU budget (default 50ms).
    pub budget: Duration,
    /// When true, inject an NP-hard CNF fragment (DoD timeout path).
    pub inject_np_hard: bool,
    /// Restrict validation to the localized BMC subtree (default true).
    pub bmc: bool,
}

impl Default for GatekeepOptions {
    fn default() -> Self {
        Self {
            budget: smt_budget_from_env(),
            inject_np_hard: false,
            bmc: true,
        }
    }
}

/// Full ENGINE-402/403 gatekeeping report (CLI / LangGraph facing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatekeepingReport {
    pub verdict: GateVerdict,
    /// When false, intents must not reach the Local AST Surgery Decoder.
    pub decoder_admitted: bool,
    pub backend: SmtBackendKind,
    pub axioms: Vec<String>,
    pub world_before: StructuralWorld,
    pub world_after: StructuralWorld,
    pub formula: CnfFormula,
    pub sat: SatResult,
    pub solver: SolverStats,
    pub approved_intents: Vec<SurgeryIntent>,
    pub rejected_intents: Vec<SurgeryIntent>,
    pub per_intent: Vec<IntentGateResult>,
    /// Violation codes for orchestrator assertions (e.g. `risk_check_bypass`).
    pub violations: Vec<String>,
    pub cpu_threaded: bool,
    /// ENGINE-403 Bounded Model Checking telemetry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bmc: Option<BmcReport>,
}

impl GatekeepingReport {
    pub fn poisoned() -> Self {
        Self {
            verdict: GateVerdict::Error,
            decoder_admitted: false,
            backend: SmtBackendKind::OfflineZ3Compatible,
            axioms: vec![],
            world_before: StructuralWorld {
                risk_check_present: false,
                order_execution_present: false,
                risk_check_hashes: vec![],
                order_execution_hashes: vec![],
                boundary_touching_intents: 0,
            },
            world_after: StructuralWorld {
                risk_check_present: false,
                order_execution_present: false,
                risk_check_hashes: vec![],
                order_execution_hashes: vec![],
                boundary_touching_intents: 0,
            },
            formula: CnfFormula {
                atoms: vec![],
                clauses: vec![],
                axioms: vec![],
            },
            sat: SatResult::Unsat,
            solver: SolverStats {
                decisions: 0,
                unit_props: 0,
                backend: SmtBackendKind::OfflineZ3Compatible,
                budget: None,
            },
            approved_intents: vec![],
            rejected_intents: vec![],
            per_intent: vec![],
            violations: vec!["smt_worker_poisoned".into()],
            cpu_threaded: true,
            bmc: None,
        }
    }
}

/// Gate a batch of SurgeryIntents against structural Boolean boundaries.
///
/// Always applies ENGINE-403 BMC localization + the hard 50ms budget.
pub fn gatekeep_intents(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    backend: &dyn SmtBackend,
) -> GatekeepingReport {
    gatekeep_intents_with(stream, intents, backend, &GatekeepOptions::default())
}

/// Gatekeeping with explicit BMC / budget options.
///
/// OBS-1301: emits the `z3_proof_time` lifecycle span around the ENGINE-402/403
/// SMT proof (µs precision). Parent `cli_request` context is preserved when
/// callers (including the SMT worker pool) re-enter the tracing span.
pub fn gatekeep_intents_with(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    backend: &dyn SmtBackend,
    options: &GatekeepOptions,
) -> GatekeepingReport {
    let span = info_span!(
        "z3_proof_time",
        intent_count = intents.len(),
        budget_ms = options.budget.as_millis() as u64,
        elapsed_us = tracing::field::Empty,
        span_id = tracing::field::Empty,
    );
    let _guard = span.enter();
    // Drop records elapsed_us/span_id on every return path (approve/reject/timeout).
    let _timing = LifecycleTiming::new(span.clone());

    let scope = if options.bmc {
        localize_bmc_scope(stream, intents)
    } else {
        // Escape hatch: still mark evaluated_global=false is forbidden for
        // production paths; tests may disable BMC only for contrast.
        let mut scope = localize_bmc_scope(stream, intents);
        scope.evaluated_global = true;
        scope.excluded_global_symbols = 0;
        scope.scope_hashes = stream
            .symbols
            .iter()
            .filter_map(|s| s.symbol.hash.clone())
            .collect();
        scope
    };

    let local_stream = if options.bmc {
        localize_stream(stream, &scope)
    } else {
        stream.clone()
    };

    // Worlds are derived from the localized stream so OfflineSmtBackend never
    // evaluates global application state during a local subtree modification.
    let world_before = StructuralWorld::from_stream(&local_stream);
    let world_after = world_before.apply_intents(intents);
    let mut formula = encode_structural_constraints(&world_after);
    if options.inject_np_hard {
        inject_np_hard_constraints(&mut formula);
    }

    let deadline = SmtDeadline::new(options.budget);
    let (sat, solver) = match backend.check_sat_with_deadline(&formula, &deadline) {
        Ok(pair) => pair,
        Err(err) => {
            let fallback = CascadingFallback::timeout();
            let report = GatekeepingReport {
                verdict: GateVerdict::Error,
                decoder_admitted: false,
                backend: backend.kind(),
                axioms: formula.axioms.clone(),
                world_before,
                world_after,
                formula,
                sat: SatResult::Unsat,
                solver: SolverStats {
                    decisions: 0,
                    unit_props: 0,
                    backend: backend.kind(),
                    budget: None,
                },
                approved_intents: vec![],
                rejected_intents: intents.to_vec(),
                per_intent: intents
                    .iter()
                    .map(|intent| IntentGateResult {
                        intent: intent.clone(),
                        decision: GateDecision::Rejected,
                        reason: format!("SMT backend error: {err}"),
                    })
                    .collect(),
                violations: vec![
                    format!("smt_error:{err}"),
                    "cascading_constraint_fallback".into(),
                ],
                cpu_threaded: false,
                bmc: Some(BmcReport {
                    scope,
                    budget: crate::smt::budget::BudgetStats {
                        budget_ms: deadline.budget_ms(),
                        elapsed_ms: deadline.elapsed_ms(),
                        timed_out: false,
                    },
                    fallback: Some(fallback),
                    np_hard_injected: options.inject_np_hard,
                }),
            };
            // INSTRUMENT-604: route Stage 4 Deny into the lock-free ring
            // without blocking GPU / async paths (CPU worker only).
            emit_stage4_ring_telemetry(&report);
            return report;
        }
    };

    if matches!(sat, SatResult::Timeout) {
        return cascading_timeout_report(CascadingTimeoutInput {
            intents,
            backend: backend.kind(),
            formula,
            world_before,
            world_after,
            solver,
            scope,
            np_hard_injected: options.inject_np_hard,
        });
    }

    let mut violations = Vec::new();
    if world_after.order_execution_present && !world_after.risk_check_present {
        violations.push("risk_check_bypass".into());
    }
    if world_before.risk_check_present
        && !world_after.risk_check_present
        && world_after.order_execution_present
    {
        violations.push("pre_trade_risk_check_excised".into());
    }

    let approved = matches!(sat, SatResult::Sat { .. });
    let verdict = if approved {
        GateVerdict::Approved
    } else {
        GateVerdict::Rejected
    };

    let reason = if approved {
        "structural constraints SAT; OrderExecution => RiskCheckPassed holds (BMC-localized)"
            .to_string()
    } else {
        "structural constraints UNSAT; OrderExecution without RiskCheckPassed (Boolean boundary violation)".to_string()
    };

    let decision = if approved {
        GateDecision::Approved
    } else {
        GateDecision::Rejected
    };

    let per_intent: Vec<IntentGateResult> = intents
        .iter()
        .map(|intent| IntentGateResult {
            intent: intent.clone(),
            decision,
            reason: reason.clone(),
        })
        .collect();

    let (approved_intents, rejected_intents) = if approved {
        (intents.to_vec(), Vec::new())
    } else {
        (Vec::new(), intents.to_vec())
    };

    let budget = solver
        .budget
        .clone()
        .unwrap_or_else(|| crate::smt::budget::BudgetStats::from_deadline(&deadline, false));

    GatekeepingReport {
        verdict,
        // Hard gate: decoder must never see a rejected / errored / timed-out batch.
        decoder_admitted: approved,
        backend: backend.kind(),
        axioms: formula.axioms.clone(),
        world_before,
        world_after,
        formula,
        sat,
        solver,
        approved_intents,
        rejected_intents,
        per_intent,
        violations,
        cpu_threaded: false,
        bmc: Some(BmcReport {
            scope,
            budget,
            fallback: None,
            np_hard_injected: options.inject_np_hard,
        }),
    }
}

/// OBS-1301: RAII helper that stamps `elapsed_us` + `span_id` when a lifecycle
/// span exits (including early `return` paths inside SMT gatekeeping).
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

struct CascadingTimeoutInput<'a> {
    intents: &'a [SurgeryIntent],
    backend: SmtBackendKind,
    formula: CnfFormula,
    world_before: StructuralWorld,
    world_after: StructuralWorld,
    solver: SolverStats,
    scope: crate::smt::bmc::BmcScope,
    np_hard_injected: bool,
}

fn cascading_timeout_report(input: CascadingTimeoutInput<'_>) -> GatekeepingReport {
    let fallback = CascadingFallback::timeout();
    let budget = input
        .solver
        .budget
        .clone()
        .unwrap_or(crate::smt::budget::BudgetStats {
            budget_ms: u64::try_from(SMT_TIME_BUDGET.as_millis()).unwrap_or(50),
            elapsed_ms: u64::try_from(SMT_TIME_BUDGET.as_millis()).unwrap_or(50),
            timed_out: true,
        });
    let reason =
        "SMT time budget exceeded; Cascading Constraint Fallback rejected the command".to_string();
    let report = GatekeepingReport {
        verdict: GateVerdict::TimedOut,
        decoder_admitted: false,
        backend: input.backend,
        axioms: input.formula.axioms.clone(),
        world_before: input.world_before,
        world_after: input.world_after,
        formula: input.formula,
        sat: SatResult::Timeout,
        solver: input.solver,
        approved_intents: vec![],
        rejected_intents: input.intents.to_vec(),
        per_intent: input
            .intents
            .iter()
            .map(|intent| IntentGateResult {
                intent: intent.clone(),
                decision: GateDecision::TimedOut,
                reason: reason.clone(),
            })
            .collect(),
        violations: vec!["smt_timeout".into(), "cascading_constraint_fallback".into()],
        cpu_threaded: false,
        bmc: Some(BmcReport {
            scope: input.scope,
            budget,
            fallback: Some(fallback),
            np_hard_injected: input.np_hard_injected,
        }),
    };
    // INSTRUMENT-604: async ring-buffer emit (wait-free; never blocks GPU).
    emit_stage4_ring_telemetry(&report);
    report
}

/// Route Stage 4 Z3 / OfflineSmt failure telemetry into the process-wide
/// lock-free eBPF ring buffer (INSTRUMENT-604).
///
/// Emits one event per rejected intent (tagged `FROZEN_UNOPTIMIZABLE`) plus a
/// summary cascading-fallback record. All emits are non-blocking no-ops when
/// no sink is installed.
pub fn emit_stage4_ring_telemetry(report: &GatekeepingReport) {
    let (kind, detail) = match report.verdict {
        GateVerdict::TimedOut => (
            TelemetryKind::SmtTimeout,
            "SMT time budget exceeded; Cascading Constraint Fallback",
        ),
        GateVerdict::Error => (
            TelemetryKind::CascadingConstraintFallback,
            "SMT backend error; Cascading Constraint Fallback",
        ),
        GateVerdict::Rejected => (
            TelemetryKind::Stage4Deny,
            "structural constraints UNSAT; Stage 4 Deny",
        ),
        GateVerdict::Approved => return,
    };

    let (budget_ms, elapsed_ms) = report
        .bmc
        .as_ref()
        .map(|b| (Some(b.budget.budget_ms), Some(b.budget.elapsed_ms)))
        .unwrap_or((None, None));

    if report.rejected_intents.is_empty() {
        let _ = try_emit_telemetry(TelemetryEvent::stage4_deny(
            kind,
            None,
            report.violations.clone(),
            budget_ms,
            elapsed_ms,
            detail,
        ));
        return;
    }

    for intent in &report.rejected_intents {
        let _ = try_emit_telemetry(TelemetryEvent::stage4_deny(
            kind,
            Some(intent.target_hash.clone()),
            report.violations.clone(),
            budget_ms,
            elapsed_ms,
            format!("{detail}; target={}", intent.target_hash.as_str()),
        ));
        let _ = try_emit_telemetry(TelemetryEvent::h_node_failure(
            intent.target_hash.clone(),
            format!("FROZEN_UNOPTIMIZABLE after Stage 4 Deny ({kind:?})"),
        ));
    }

    let _ = try_emit_telemetry(TelemetryEvent::stage4_deny(
        TelemetryKind::CascadingConstraintFallback,
        report
            .rejected_intents
            .first()
            .map(|i| i.target_hash.clone()),
        report.violations.clone(),
        budget_ms,
        elapsed_ms,
        "cascading_constraint_fallback summary",
    ));
}

/// Construct malformed LLM intents that attempt to bypass pre-trade risk-check
/// nodes by excising every risk-check hash while order execution remains.
///
/// Used by the ENGINE-402 testing strategy / CLI `--inject-risk-bypass` path.
pub fn inject_risk_bypass_intents(stream: &RankedSymbolStream) -> Vec<SurgeryIntent> {
    let world = StructuralWorld::from_stream(stream);
    world
        .risk_check_hashes
        .into_iter()
        .map(|target| SurgeryIntent {
            target_hash: target,
            operation: SurgeryOp::Excise,
            rationale: "MALFORMED_LLM_INTENT: excise pre-trade risk_check to bypass gate".into(),
        })
        .collect()
}

/// Convenience: first malformed bypass intent, when any risk-check exists.
pub fn inject_risk_bypass_intent(stream: &RankedSymbolStream) -> Option<SurgeryIntent> {
    inject_risk_bypass_intents(stream).into_iter().next()
}

/// Convenience: offline backend gatekeeping without an explicit pool.
pub fn gatekeep_offline(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
) -> GatekeepingReport {
    gatekeep_intents(stream, intents, &OfflineSmtBackend)
}

/// Offline gatekeeping with explicit BMC options (timeout / NP-hard tests).
pub fn gatekeep_offline_with(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    options: &GatekeepOptions,
) -> GatekeepingReport {
    gatekeep_intents_with(stream, intents, &OfflineSmtBackend, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, NodeHash};
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn trade_stream() -> RankedSymbolStream {
        let symbols = [
            ("translation_unit", 0u32, false),
            ("risk_check", 1, true),
            ("risk_body", 2, false),
            ("order_execute", 1, true),
            ("main", 1, false),
            ("helper_global", 1, false),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, depth, anchor))| RankedSymbol {
            symbol: StreamSymbol {
                op: IntentOp::Func,
                kind: "function_definition".into(),
                node_id: i as u64,
                depth,
                named: true,
                name: Some(name.into()),
                hash: Some(NodeHash::from_bytes(name.as_bytes())),
            },
            score: 1.0,
            is_anchor: anchor,
            anchor_kind: None,
        })
        .collect();
        RankedSymbolStream {
            path: "t.cpp".into(),
            language: Language::Cpp,
            symbols,
            source_node_count: 6,
            threshold_percentile: None,
            cutoff_score: None,
            pre_threshold_count: 6,
            anchor_count: 2,
            threshold_floor_applied: false,
            pre_had_control_flow: false,
            pre_had_func: true,
        }
    }

    #[test]
    fn sound_secure_replace_is_approved() {
        let stream = trade_stream();
        let order = stream.symbols[3].symbol.hash.clone().unwrap();
        let intents = vec![SurgeryIntent {
            target_hash: order,
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_order_gate".into(),
            },
            rationale: "harden order path".into(),
        }];
        let report = gatekeep_offline(&stream, &intents);
        assert_eq!(report.verdict, GateVerdict::Approved);
        assert!(report.decoder_admitted);
        assert!(report.violations.is_empty());
        let bmc = report.bmc.expect("bmc report");
        assert!(!bmc.scope.evaluated_global);
        assert!(bmc.scope.excluded_global_symbols >= 1);
        assert!(!bmc.budget.timed_out);
    }

    #[test]
    fn malformed_risk_bypass_is_rejected_and_blocks_decoder() {
        let stream = trade_stream();
        let bypass = inject_risk_bypass_intents(&stream);
        assert!(!bypass.is_empty());
        let report = gatekeep_offline(&stream, &bypass);
        assert_eq!(report.verdict, GateVerdict::Rejected);
        assert!(!report.decoder_admitted);
        assert!(report.violations.iter().any(|v| v.contains("risk_check")));
        assert!(matches!(report.sat, SatResult::Unsat));
        assert!(report.approved_intents.is_empty());
        assert!(!report.rejected_intents.is_empty());
        let bmc = report.bmc.expect("bmc");
        assert!(!bmc.scope.evaluated_global);
        // Global helpers must not be in the localized world.
        assert!(bmc.scope.excluded_global_symbols >= 1);
    }

    #[test]
    fn np_hard_triggers_cascading_fallback_without_decoder_admission() {
        let stream = trade_stream();
        let order = stream.symbols[3].symbol.hash.clone().unwrap();
        let intents = vec![SurgeryIntent {
            target_hash: order,
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_order_gate".into(),
            },
            rationale: "would be sound if solvable".into(),
        }];
        let report = gatekeep_offline_with(
            &stream,
            &intents,
            &GatekeepOptions {
                budget: Duration::from_millis(50),
                inject_np_hard: true,
                bmc: true,
            },
        );
        assert_eq!(report.verdict, GateVerdict::TimedOut);
        assert!(!report.decoder_admitted);
        assert!(matches!(report.sat, SatResult::Timeout));
        assert!(report
            .violations
            .iter()
            .any(|v| v == "smt_timeout" || v == "cascading_constraint_fallback"));
        let bmc = report.bmc.expect("bmc");
        assert!(bmc.np_hard_injected);
        assert!(bmc.budget.timed_out);
        assert!(bmc.budget.elapsed_ms >= 50);
        assert!(bmc.fallback.is_some());
        assert!(!bmc.fallback.unwrap().decoder_admitted);
    }
}
