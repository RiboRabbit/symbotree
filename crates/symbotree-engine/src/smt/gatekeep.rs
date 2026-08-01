//! Structural risk gatekeeping: approve or reject SurgeryIntent batches.
//!
//! The Local AST Surgery Decoder (DECODER-*) must only receive intents that
//! the SMT backend has mathematically approved. Rejected batches set
//! [`GatekeepingReport::decoder_admitted`] to `false`.

use crate::smt::encode::{encode_structural_constraints, CnfFormula, StructuralWorld};
use crate::smt::solver::{OfflineSmtBackend, SatResult, SmtBackend, SmtBackendKind, SolverStats};
use serde::{Deserialize, Serialize};
use symbotree_core::{SurgeryIntent, SurgeryOp};
use symbotree_stream::RankedSymbolStream;

/// High-level gatekeeping verdict for a candidate intent batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdict {
    /// CNF is SAT — structural constraints hold; decoder may proceed.
    Approved,
    /// CNF is UNSAT — a Boolean control-flow boundary was violated.
    Rejected,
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
}

/// Full ENGINE-402 gatekeeping report (CLI / LangGraph facing).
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
            },
            approved_intents: vec![],
            rejected_intents: vec![],
            per_intent: vec![],
            violations: vec!["smt_worker_poisoned".into()],
            cpu_threaded: true,
        }
    }
}

/// Gate a batch of SurgeryIntents against structural Boolean boundaries.
pub fn gatekeep_intents(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    backend: &dyn SmtBackend,
) -> GatekeepingReport {
    let world_before = StructuralWorld::from_stream(stream);
    let world_after = world_before.apply_intents(intents);
    let formula = encode_structural_constraints(&world_after);

    let (sat, solver) = match backend.check_sat(&formula) {
        Ok(pair) => pair,
        Err(err) => {
            return GatekeepingReport {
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
                violations: vec![format!("smt_error:{err}")],
                cpu_threaded: false,
            };
        }
    };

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
        "structural constraints SAT; OrderExecution => RiskCheckPassed holds".to_string()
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

    GatekeepingReport {
        verdict,
        // Hard gate: decoder must never see a rejected / errored batch.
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
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, NodeHash};
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn trade_stream() -> RankedSymbolStream {
        let symbols = ["risk_check", "order_execute"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| RankedSymbol {
                symbol: StreamSymbol {
                    op: IntentOp::Func,
                    kind: "function_definition".into(),
                    node_id: i as u64,
                    depth: 1,
                    named: true,
                    name: Some(name.into()),
                    hash: Some(NodeHash::from_bytes(name.as_bytes())),
                },
                score: 1.0,
                is_anchor: true,
                anchor_kind: None,
            })
            .collect();
        RankedSymbolStream {
            path: "t.cpp".into(),
            language: Language::Cpp,
            symbols,
            source_node_count: 2,
            threshold_percentile: None,
            cutoff_score: None,
            pre_threshold_count: 2,
            anchor_count: 2,
        }
    }

    #[test]
    fn sound_secure_replace_is_approved() {
        let stream = trade_stream();
        let order = stream.symbols[1].symbol.hash.clone().unwrap();
        // Replacing order_execute with a non-order secure node removes OrderExecution
        // while risk remains — still SAT (axiom holds vacuously on ¬Order).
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
    }

    #[test]
    fn malformed_risk_bypass_is_rejected_and_blocks_decoder() {
        let stream = trade_stream();
        let bypass = inject_risk_bypass_intents(&stream);
        assert_eq!(bypass.len(), 1);
        let report = gatekeep_offline(&stream, &bypass);
        assert_eq!(report.verdict, GateVerdict::Rejected);
        assert!(!report.decoder_admitted);
        assert!(report.violations.iter().any(|v| v.contains("risk_check")));
        assert!(matches!(report.sat, SatResult::Unsat));
        assert!(report.approved_intents.is_empty());
        assert_eq!(report.rejected_intents.len(), 1);
    }
}
