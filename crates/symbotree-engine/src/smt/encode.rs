//! Structural constraint encoding for ENGINE-402.
//!
//! Turns a ranked symbol stream + proposed [`SurgeryIntent`] batch into a
//! Boolean CNF that encodes control-flow boundaries. The primary axiom from
//! the ENGINE-402 docx is:
//!
//! ```text
//! OrderExecution  ⇒  RiskCheckPassed
//! ```
//!
//! i.e. `¬OrderExecution ∨ RiskCheckPassed` (CNF clause of size 2).
//! Post-intent world facts are unit clauses; UNSAT means the proposal
//! violates a boundary and must be blocked from the decoder.

use crate::smt::names::{is_order_execution_name, is_risk_boundary_name};
use serde::{Deserialize, Serialize};
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_stream::{IntentOp, RankedSymbolStream};

/// Named Boolean atoms in the structural gatekeeping theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Atom {
    /// A pre-trade risk-check node is present after applying intents.
    RiskCheckPassed,
    /// An order / trade execution node is present after applying intents.
    OrderExecution,
}

impl Atom {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RiskCheckPassed => "RiskCheckPassed",
            Self::OrderExecution => "OrderExecution",
        }
    }
}

/// Dense atom identifier (0-based index into the solver's atom table).
pub type AtomId = u32;

/// A signed Boolean literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Literal {
    pub atom: AtomId,
    pub positive: bool,
}

impl Literal {
    pub fn pos(atom: AtomId) -> Self {
        Self {
            atom,
            positive: true,
        }
    }

    pub fn neg(atom: AtomId) -> Self {
        Self {
            atom,
            positive: false,
        }
    }
}

/// Disjunction of literals (CNF clause).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clause {
    pub literals: Vec<Literal>,
}

impl Clause {
    pub fn unit(lit: Literal) -> Self {
        Self {
            literals: vec![lit],
        }
    }

    pub fn or2(a: Literal, b: Literal) -> Self {
        Self {
            literals: vec![a, b],
        }
    }
}

/// Conjunctive normal form over structural atoms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CnfFormula {
    pub atoms: Vec<Atom>,
    pub clauses: Vec<Clause>,
    /// Human-readable axiom rules included in this encoding.
    pub axioms: Vec<String>,
}

impl CnfFormula {
    pub fn atom_id(&self, atom: Atom) -> Option<AtomId> {
        self.atoms
            .iter()
            .position(|a| *a == atom)
            .map(|i| i as AtomId)
    }
}

/// Post-intent structural world derived from a ranked stream + SurgeryIntent batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuralWorld {
    pub risk_check_present: bool,
    pub order_execution_present: bool,
    pub risk_check_hashes: Vec<NodeHash>,
    pub order_execution_hashes: Vec<NodeHash>,
    /// Intents that touch a risk-check / order-execution boundary node.
    pub boundary_touching_intents: usize,
}

impl StructuralWorld {
    /// Project the ranked stream into baseline presence bits (no intents yet).
    pub fn from_stream(stream: &RankedSymbolStream) -> Self {
        let mut risk_check_hashes = Vec::new();
        let mut order_execution_hashes = Vec::new();
        for ranked in &stream.symbols {
            let name = ranked.symbol.name.as_deref().unwrap_or("");
            let Some(hash) = ranked.symbol.hash.clone() else {
                continue;
            };
            if !matches!(
                ranked.symbol.op,
                IntentOp::Func | IntentOp::Call | IntentOp::Anchor | IntentOp::Decl
            ) {
                continue;
            }
            if is_risk_boundary_name(name) {
                risk_check_hashes.push(hash);
            } else if is_order_execution_name(name) {
                order_execution_hashes.push(hash);
            }
        }
        // Dedup by hash string while preserving first-seen order.
        dedup_hashes(&mut risk_check_hashes);
        dedup_hashes(&mut order_execution_hashes);
        Self {
            risk_check_present: !risk_check_hashes.is_empty(),
            order_execution_present: !order_execution_hashes.is_empty(),
            risk_check_hashes,
            order_execution_hashes,
            boundary_touching_intents: 0,
        }
    }

    /// Apply a batch of abstract SurgeryIntent proposals to the structural world.
    ///
    /// Only presence of risk-check / order-execution boundaries is tracked —
    /// never raw syntax. Excise removes a boundary; Inject/Replace can add or
    /// rename one based on `replacement_kind`.
    pub fn apply_intents(&self, intents: &[SurgeryIntent]) -> Self {
        let mut risk: std::collections::BTreeSet<String> =
            self.risk_check_hashes.iter().map(|h| h.0.clone()).collect();
        let mut order: std::collections::BTreeSet<String> = self
            .order_execution_hashes
            .iter()
            .map(|h| h.0.clone())
            .collect();
        let mut boundary_touching = 0usize;

        for intent in intents {
            let target = intent.target_hash.as_str();
            let touches_risk = risk.contains(target);
            let touches_order = order.contains(target);
            let kind = match &intent.operation {
                SurgeryOp::Excise => None,
                SurgeryOp::Inject { replacement_kind }
                | SurgeryOp::Replace { replacement_kind } => Some(replacement_kind.as_str()),
                SurgeryOp::AstSpliceV1 { .. } => Some(symbotree_core::AST_SPLICE_KIND),
            };

            let kind_is_risk = kind.is_some_and(is_risk_boundary_name);
            let kind_is_order = kind.is_some_and(is_order_execution_name);
            if touches_risk || touches_order || kind_is_risk || kind_is_order {
                boundary_touching = boundary_touching.saturating_add(1);
            }

            match &intent.operation {
                SurgeryOp::Excise => {
                    risk.remove(target);
                    order.remove(target);
                }
                SurgeryOp::Inject { replacement_kind } => {
                    // Inject adds a sibling/guard; the original target remains
                    // unless the replacement itself is a boundary kind we track.
                    if is_risk_boundary_name(replacement_kind) {
                        risk.insert(synthetic_hash(target, replacement_kind));
                    }
                    if is_order_execution_name(replacement_kind) {
                        order.insert(synthetic_hash(target, replacement_kind));
                    }
                }
                SurgeryOp::Replace { replacement_kind } => {
                    risk.remove(target);
                    order.remove(target);
                    if is_risk_boundary_name(replacement_kind) {
                        risk.insert(target.to_string());
                    } else if is_order_execution_name(replacement_kind) {
                        order.insert(target.to_string());
                    }
                }
                // AGENT-3706: novel splice is not a risk/order boundary rewrite.
                SurgeryOp::AstSpliceV1 { .. } => {}
            }
        }

        Self {
            risk_check_present: !risk.is_empty(),
            order_execution_present: !order.is_empty(),
            risk_check_hashes: risk.into_iter().map(NodeHash).collect(),
            order_execution_hashes: order.into_iter().map(NodeHash).collect(),
            boundary_touching_intents: boundary_touching,
        }
    }
}

fn synthetic_hash(target: &str, kind: &str) -> String {
    // Deterministic synthetic identity for injected boundary nodes so presence
    // tracking does not collide with the excised/replaced target.
    NodeHash::from_bytes(format!("inject:{target}:{kind}").as_bytes()).0
}

fn dedup_hashes(hashes: &mut Vec<NodeHash>) {
    let mut seen = std::collections::HashSet::new();
    hashes.retain(|h| seen.insert(h.0.clone()));
}

/// Encode the structural risk-gatekeeping theory for `world`.
///
/// Always includes the axiom `OrderExecution ⇒ RiskCheckPassed`. Unit clauses
/// pin the post-intent facts. UNSAT ⇒ the proposal is mathematically unsound.
pub fn encode_structural_constraints(world: &StructuralWorld) -> CnfFormula {
    let atoms = vec![Atom::RiskCheckPassed, Atom::OrderExecution];
    let risk_id = 0u32;
    let order_id = 1u32;

    let mut clauses = Vec::new();
    let mut axioms = Vec::new();

    // Axiom: OrderExecution ⇒ RiskCheckPassed
    // CNF: (¬OrderExecution ∨ RiskCheckPassed)
    clauses.push(Clause::or2(Literal::neg(order_id), Literal::pos(risk_id)));
    axioms
        .push("OrderExecution => RiskCheckPassed  (P(OrderExecution)|P(RiskCheckPassed)=1)".into());

    // Fact units from the post-intent world.
    if world.risk_check_present {
        clauses.push(Clause::unit(Literal::pos(risk_id)));
    } else {
        clauses.push(Clause::unit(Literal::neg(risk_id)));
    }
    if world.order_execution_present {
        clauses.push(Clause::unit(Literal::pos(order_id)));
    } else {
        clauses.push(Clause::unit(Literal::neg(order_id)));
    }

    CnfFormula {
        atoms,
        clauses,
        axioms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, NodeHash, SurgeryOp};
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn ranked(name: &str, op: IntentOp) -> RankedSymbol {
        RankedSymbol {
            symbol: StreamSymbol {
                op,
                kind: "function_definition".into(),
                node_id: name.len() as u64,
                depth: 1,
                named: true,
                name: Some(name.into()),
                hash: Some(NodeHash::from_bytes(name.as_bytes())),
            },
            score: 1.0,
            is_anchor: is_risk_boundary_name(name) || is_order_execution_name(name),
            anchor_kind: None,
        }
    }

    fn stream(names: &[(&str, IntentOp)]) -> RankedSymbolStream {
        RankedSymbolStream {
            path: "samples/intent/trade.cpp".into(),
            language: Language::Cpp,
            symbols: names.iter().map(|(n, op)| ranked(n, *op)).collect(),
            source_node_count: names.len(),
            threshold_percentile: Some(40.0),
            cutoff_score: Some(0.0),
            pre_threshold_count: names.len(),
            anchor_count: names
                .iter()
                .filter(|(n, _)| is_risk_boundary_name(n) || is_order_execution_name(n))
                .count(),
            threshold_floor_applied: false,
            pre_had_control_flow: false,
            pre_had_func: true,
        }
    }

    #[test]
    fn world_detects_risk_and_order_from_stream() {
        let s = stream(&[
            ("risk_check", IntentOp::Func),
            ("order_execute", IntentOp::Func),
            ("main", IntentOp::Func),
        ]);
        let world = StructuralWorld::from_stream(&s);
        assert!(world.risk_check_present);
        assert!(world.order_execution_present);
    }

    #[test]
    fn excise_risk_while_order_remains_breaks_axiom_encoding() {
        let s = stream(&[
            ("risk_check", IntentOp::Func),
            ("order_execute", IntentOp::Func),
        ]);
        let baseline = StructuralWorld::from_stream(&s);
        let risk_hash = baseline.risk_check_hashes[0].clone();
        let after = baseline.apply_intents(&[SurgeryIntent {
            target_hash: risk_hash,
            operation: SurgeryOp::Excise,
            rationale: "malformed LLM bypass of pre-trade risk check".into(),
        }]);
        assert!(!after.risk_check_present);
        assert!(after.order_execution_present);

        let cnf = encode_structural_constraints(&after);
        // Facts: ¬Risk, Order  + axiom (¬Order ∨ Risk)  ⇒ UNSAT
        assert_eq!(cnf.clauses.len(), 3);
    }
}
