//! Offline-testable SMT backend for ENGINE-402 Boolean gatekeeping.
//!
//! The constraint encoding is Z3-shaped (Boolean CNF over structural atoms).
//! [`OfflineSmtBackend`] decides satisfiability with a deterministic DPLL
//! solver so CI never depends on a system `libz3`, while still exercising the
//! real accept + reject paths required by the DoD.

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
    Sat { model: Vec<(String, bool)> },
    Unsat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverStats {
    pub decisions: u32,
    pub unit_props: u32,
    pub backend: SmtBackendKind,
}

#[derive(Debug, Error)]
pub enum SmtError {
    #[error("SMT formula references unknown atom id {0}")]
    UnknownAtom(AtomId),
    #[error("SMT solver backend error: {0}")]
    Backend(String),
}

/// Contract every ENGINE-402 solver backend must satisfy.
pub trait SmtBackend: Send + Sync {
    fn kind(&self) -> SmtBackendKind;
    fn check_sat(&self, formula: &CnfFormula) -> Result<(SatResult, SolverStats), SmtError>;
}

/// Deterministic DPLL propositional solver — offline stand-in for Z3's
/// Boolean fragment. Same CNF in, same SAT/UNSAT out.
#[derive(Debug, Default, Clone)]
pub struct OfflineSmtBackend;

impl SmtBackend for OfflineSmtBackend {
    fn kind(&self) -> SmtBackendKind {
        SmtBackendKind::OfflineZ3Compatible
    }

    fn check_sat(&self, formula: &CnfFormula) -> Result<(SatResult, SolverStats), SmtError> {
        let n = formula.atoms.len();
        let mut assignment = vec![None; n];
        let mut stats = SolverStats {
            decisions: 0,
            unit_props: 0,
            backend: self.kind(),
        };
        let sat = dpll(&formula.clauses, &mut assignment, &mut stats)?;
        if sat {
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
            Ok((SatResult::Sat { model }, stats))
        } else {
            Ok((SatResult::Unsat, stats))
        }
    }
}

fn dpll(
    clauses: &[Clause],
    assignment: &mut [Option<bool>],
    stats: &mut SolverStats,
) -> Result<bool, SmtError> {
    match unit_propagate(clauses, assignment, stats)? {
        PropOutcome::Conflict => return Ok(false),
        PropOutcome::Sat => return Ok(true),
        PropOutcome::Open => {}
    }

    let Some(decision_var) = assignment.iter().position(|v| v.is_none()) else {
        return Ok(true);
    };
    stats.decisions = stats.decisions.saturating_add(1);

    // Snapshot so unit-prop side effects from the true-branch can be undone.
    let snapshot = assignment.to_vec();
    assignment[decision_var] = Some(true);
    if dpll(clauses, assignment, stats)? {
        return Ok(true);
    }
    assignment.copy_from_slice(&snapshot);
    assignment[decision_var] = Some(false);
    if dpll(clauses, assignment, stats)? {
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
) -> Result<PropOutcome, SmtError> {
    loop {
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
    use crate::smt::encode::{encode_structural_constraints, StructuralWorld};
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
        let (result, _) = OfflineSmtBackend.check_sat(&cnf).unwrap();
        assert!(matches!(result, SatResult::Sat { .. }));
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
}
