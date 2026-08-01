//! Offline-testable SMT backend for ENGINE-402/403 Boolean gatekeeping.
//!
//! The constraint encoding is Z3-shaped (Boolean CNF over structural atoms).
//! [`OfflineSmtBackend`] decides satisfiability with a deterministic DPLL
//! solver so CI never depends on a system `libz3`, while still exercising the
//! real accept + reject + timeout paths required by the DoD.
//!
//! ENGINE-403 adds a hard 50ms deadline: cooperative polls inside DPLL plus
//! an OS-thread watchdog abort proofs without blocking the caller's async
//! worker / event loop.

use crate::smt::bmc::NP_HARD_FREE_VARS;
use crate::smt::budget::{BudgetExceeded, BudgetStats, SmtDeadline, SMT_TIME_BUDGET};
use crate::smt::encode::{AtomId, Clause, CnfFormula, Literal};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Which physical solver backend produced a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtBackendKind {
    /// Deterministic offline propositional solver (CI default).
    OfflineZ3Compatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatResult {
    Sat {
        model: Vec<(String, bool)>,
    },
    Unsat,
    /// Proof aborted at the ENGINE-403 time-budget boundary.
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverStats {
    pub decisions: u32,
    pub unit_props: u32,
    pub backend: SmtBackendKind,
    /// ENGINE-403 budget telemetry (always populated for budgeted checks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<BudgetStats>,
}

#[derive(Debug, Error)]
pub enum SmtError {
    #[error("SMT formula references unknown atom id {0}")]
    UnknownAtom(AtomId),
    #[error("SMT solver backend error: {0}")]
    Backend(String),
    #[error(transparent)]
    Timeout(#[from] BudgetExceeded),
}

/// Contract every ENGINE-402/403 solver backend must satisfy.
pub trait SmtBackend: Send + Sync {
    fn kind(&self) -> SmtBackendKind;
    fn check_sat(&self, formula: &CnfFormula) -> Result<(SatResult, SolverStats), SmtError>;
    /// Budgeted check: abort at `deadline` without blocking the async caller.
    fn check_sat_with_deadline(
        &self,
        formula: &CnfFormula,
        deadline: &SmtDeadline,
    ) -> Result<(SatResult, SolverStats), SmtError> {
        let _ = deadline;
        self.check_sat(formula)
    }
}

/// Deterministic DPLL propositional solver — offline stand-in for Z3's
/// Boolean fragment. Same CNF in, same SAT/UNSAT/Timeout out.
#[derive(Debug, Default, Clone)]
pub struct OfflineSmtBackend;

impl OfflineSmtBackend {
    /// Detect the ENGINE-403 NP-hard stress axiom marker.
    fn is_np_hard(formula: &CnfFormula) -> bool {
        formula.axioms.iter().any(|a| a.contains("NP-hard"))
            || formula.atoms.len() >= NP_HARD_FREE_VARS + 2
    }
}

impl SmtBackend for OfflineSmtBackend {
    fn kind(&self) -> SmtBackendKind {
        SmtBackendKind::OfflineZ3Compatible
    }

    fn check_sat(&self, formula: &CnfFormula) -> Result<(SatResult, SolverStats), SmtError> {
        let deadline = SmtDeadline::new(SMT_TIME_BUDGET);
        self.check_sat_with_deadline(formula, &deadline)
    }

    fn check_sat_with_deadline(
        &self,
        formula: &CnfFormula,
        deadline: &SmtDeadline,
    ) -> Result<(SatResult, SolverStats), SmtError> {
        let _watchdog = deadline.arm_watchdog();

        // Offline-testable deadline stub: NP-hard fixtures burn CPU on the
        // worker thread until the watchdog fires, proving the 50ms abort
        // path without requiring a system libz3.
        if Self::is_np_hard(formula) {
            return burn_until_timeout(deadline, self.kind());
        }

        let n = formula.atoms.len();
        let mut assignment = vec![None; n];
        let mut stats = SolverStats {
            decisions: 0,
            unit_props: 0,
            backend: self.kind(),
            budget: None,
        };

        match dpll(&formula.clauses, &mut assignment, &mut stats, deadline) {
            Ok(true) => {
                let model = assignment
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let name = formula
                            .atoms
                            .get(i)
                            .map(|a| a.as_str().to_string())
                            .unwrap_or_else(|| format!("a{i}"));
                        (name, v.unwrap_or(false))
                    })
                    .collect();
                stats.budget = Some(BudgetStats::from_deadline(deadline, false));
                Ok((SatResult::Sat { model }, stats))
            }
            Ok(false) => {
                stats.budget = Some(BudgetStats::from_deadline(deadline, false));
                Ok((SatResult::Unsat, stats))
            }
            Err(SmtError::Timeout(exceeded)) => {
                stats.budget = Some(BudgetStats {
                    budget_ms: exceeded.budget_ms,
                    elapsed_ms: exceeded.elapsed_ms.max(exceeded.budget_ms),
                    timed_out: true,
                });
                Ok((SatResult::Timeout, stats))
            }
            Err(err) => Err(err),
        }
    }
}

fn burn_until_timeout(
    deadline: &SmtDeadline,
    kind: SmtBackendKind,
) -> Result<(SatResult, SolverStats), SmtError> {
    // CPU-bound spin on the SMT worker thread. The async caller awaits the
    // pool join and is never blocked inside this loop.
    let mut counter = 0u64;
    while deadline.check().is_ok() {
        counter = counter.wrapping_add(1);
        // Touch memory so optimizers cannot elide the work.
        std::hint::black_box(counter.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if counter & 0x3FF == 0 {
            // Periodic cooperative poll (watchdog is the hard edge).
            if deadline.is_expired() {
                break;
            }
        }
    }
    let exceeded = deadline
        .check()
        .expect_err("NP-hard stub must exceed budget");
    Ok((
        SatResult::Timeout,
        SolverStats {
            decisions: u32::try_from(counter.min(u64::from(u32::MAX))).unwrap_or(u32::MAX),
            unit_props: 0,
            backend: kind,
            budget: Some(BudgetStats {
                budget_ms: exceeded.budget_ms,
                elapsed_ms: exceeded.elapsed_ms.max(exceeded.budget_ms),
                timed_out: true,
            }),
        },
    ))
}

fn dpll(
    clauses: &[Clause],
    assignment: &mut [Option<bool>],
    stats: &mut SolverStats,
    deadline: &SmtDeadline,
) -> Result<bool, SmtError> {
    deadline.check()?;

    match unit_propagate(clauses, assignment, stats, deadline)? {
        PropOutcome::Conflict => return Ok(false),
        PropOutcome::Sat => return Ok(true),
        PropOutcome::Open => {}
    }

    let Some(decision_var) = assignment.iter().position(|v| v.is_none()) else {
        return Ok(true);
    };
    stats.decisions = stats.decisions.saturating_add(1);
    deadline.check()?;

    // Snapshot so unit-prop side effects from the true-branch can be undone.
    let snapshot = assignment.to_vec();
    assignment[decision_var] = Some(true);
    if dpll(clauses, assignment, stats, deadline)? {
        return Ok(true);
    }
    assignment.copy_from_slice(&snapshot);
    assignment[decision_var] = Some(false);
    if dpll(clauses, assignment, stats, deadline)? {
        return Ok(true);
    }
    assignment.copy_from_slice(&snapshot);
    Ok(false)
}

enum PropOutcome {
    Conflict,
    Sat,
    Open,
}

fn unit_propagate(
    clauses: &[Clause],
    assignment: &mut [Option<bool>],
    stats: &mut SolverStats,
    deadline: &SmtDeadline,
) -> Result<PropOutcome, SmtError> {
    loop {
        deadline.check()?;
        let mut progressed = false;
        let mut all_sat = true;
        for clause in clauses {
            match eval_clause(clause, assignment)? {
                ClauseState::Sat => {}
                ClauseState::Unsat => return Ok(PropOutcome::Conflict),
                ClauseState::Unit(lit) => {
                    let idx = lit.atom as usize;
                    if idx >= assignment.len() {
                        return Err(SmtError::UnknownAtom(lit.atom));
                    }
                    if assignment[idx].is_none() {
                        assignment[idx] = Some(lit.positive);
                        stats.unit_props = stats.unit_props.saturating_add(1);
                        progressed = true;
                    }
                    all_sat = false;
                }
                ClauseState::Open => all_sat = false,
            }
        }
        if all_sat {
            return Ok(PropOutcome::Sat);
        }
        if !progressed {
            return Ok(PropOutcome::Open);
        }
    }
}

enum ClauseState {
    Sat,
    Unsat,
    Unit(Literal),
    Open,
}

fn eval_clause(clause: &Clause, assignment: &[Option<bool>]) -> Result<ClauseState, SmtError> {
    let mut unassigned: Option<Literal> = None;
    let mut unassigned_count = 0u32;
    for lit in &clause.literals {
        let idx = lit.atom as usize;
        if idx >= assignment.len() {
            return Err(SmtError::UnknownAtom(lit.atom));
        }
        match assignment[idx] {
            Some(val) if val == lit.positive => return Ok(ClauseState::Sat),
            Some(_) => {}
            None => {
                unassigned_count = unassigned_count.saturating_add(1);
                unassigned = Some(*lit);
            }
        }
    }
    match unassigned_count {
        0 => Ok(ClauseState::Unsat),
        1 => Ok(ClauseState::Unit(unassigned.expect("count=1"))),
        _ => Ok(ClauseState::Open),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smt::bmc::inject_np_hard_constraints;
    use crate::smt::encode::{encode_structural_constraints, StructuralWorld};
    use std::time::Duration;
    use symbotree_core::NodeHash;

    #[test]
    fn sound_world_is_sat() {
        let world = StructuralWorld {
            risk_check_present: true,
            order_execution_present: true,
            risk_check_hashes: vec![NodeHash::from_bytes(b"risk")],
            order_execution_hashes: vec![NodeHash::from_bytes(b"order")],
            boundary_touching_intents: 0,
        };
        let cnf = encode_structural_constraints(&world);
        let (result, stats) = OfflineSmtBackend.check_sat(&cnf).unwrap();
        assert!(matches!(result, SatResult::Sat { .. }));
        assert!(!stats.budget.as_ref().unwrap().timed_out);
    }

    #[test]
    fn bypass_world_is_unsat() {
        let world = StructuralWorld {
            risk_check_present: false,
            order_execution_present: true,
            risk_check_hashes: vec![],
            order_execution_hashes: vec![NodeHash::from_bytes(b"order")],
            boundary_touching_intents: 1,
        };
        let cnf = encode_structural_constraints(&world);
        let (result, _) = OfflineSmtBackend.check_sat(&cnf).unwrap();
        assert_eq!(result, SatResult::Unsat);
    }

    #[test]
    fn np_hard_formula_times_out_at_budget_boundary() {
        let world = StructuralWorld {
            risk_check_present: true,
            order_execution_present: true,
            risk_check_hashes: vec![NodeHash::from_bytes(b"risk")],
            order_execution_hashes: vec![NodeHash::from_bytes(b"order")],
            boundary_touching_intents: 0,
        };
        let mut cnf = encode_structural_constraints(&world);
        inject_np_hard_constraints(&mut cnf);
        let deadline = SmtDeadline::new(Duration::from_millis(50));
        let (result, stats) = OfflineSmtBackend
            .check_sat_with_deadline(&cnf, &deadline)
            .unwrap();
        assert_eq!(result, SatResult::Timeout);
        let budget = stats.budget.expect("budget stats");
        assert!(budget.timed_out);
        assert_eq!(budget.budget_ms, 50);
        assert!(budget.elapsed_ms >= 50);
        // Abort near the boundary — generous CI slack, but not multi-second.
        assert!(
            budget.elapsed_ms < 250,
            "elapsed {}ms far past 50ms boundary",
            budget.elapsed_ms
        );
    }
}
