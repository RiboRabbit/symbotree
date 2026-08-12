//! Bounded Model Checking & Cascading Constraint Fallback (ENGINE-403).
//!
//! SMT solvers are susceptible to state-space explosion as graph size grows.
//! BMC restricts OfflineSmtBackend / Z3 validation to the **localized AST
//! subtree** of each modified node — the modified node itself, its immediate
//! parent, and its immediate children — never the global application state.
//!
//! Semantic Anchor boundary counterparts (risk_check ↔ order_execute) that
//! participate in the ENGINE-402 axiom are pulled into the cone of influence
//! without expanding free variables for unrelated AST nodes (e.g. `main`).
//!
//! When the 50ms budget is exceeded, the Cascading Constraint Fallback
//! Protocol rejects the command and blocks decoder admission.

use crate::smt::budget::{BudgetStats, SMT_TIME_BUDGET};
use crate::smt::names::{is_order_execution_name, is_risk_boundary_name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;
use symbotree_core::{NodeHash, SurgeryIntent};
use symbotree_stream::{IntentOp, RankedSymbol, RankedSymbolStream};

/// Default BMC time budget (alias of the ENGINE-403 hard ceiling).
pub const BMC_TIME_BUDGET: Duration = SMT_TIME_BUDGET;

/// Why Cascading Constraint Fallback rejected a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CascadingFallbackReason {
    /// SMT proof exceeded the hard 50ms budget.
    SmtTimeout,
    /// Localized BMC encoding itself was inconsistent after timeout recovery.
    LocalizedUnsat,
}

/// Cascading Constraint Fallback Protocol outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CascadingFallback {
    pub reason: CascadingFallbackReason,
    /// Always false on fallback — decoder must not be admitted.
    pub decoder_admitted: bool,
    pub action: String,
}

impl CascadingFallback {
    pub fn timeout() -> Self {
        Self {
            reason: CascadingFallbackReason::SmtTimeout,
            decoder_admitted: false,
            action: "reject_command_on_smt_timeout".into(),
        }
    }
}

/// Localized BMC scope: modified node + immediate parent + children.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BmcScope {
    /// Hashes of SurgeryIntent targets that seeded the scope.
    pub modified_hashes: Vec<NodeHash>,
    /// Immediate parents of modified nodes (stream-depth parent).
    pub parent_hashes: Vec<NodeHash>,
    /// Immediate children of modified nodes.
    pub child_hashes: Vec<NodeHash>,
    /// Full localized membership (modified ∪ parents ∪ children ∪ axiom companions).
    pub scope_hashes: Vec<NodeHash>,
    /// Count of ranked symbols excluded as global application state.
    pub excluded_global_symbols: usize,
    /// Always false — BMC never evaluates the full global AST.
    pub evaluated_global: bool,
}

impl BmcScope {
    pub fn contains_hash(&self, hash: &NodeHash) -> bool {
        self.scope_hashes.iter().any(|h| h == hash)
    }

    pub fn is_localized(&self) -> bool {
        !self.evaluated_global
    }
}

/// ENGINE-403 BMC telemetry attached to [`crate::smt::GatekeepingReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BmcReport {
    pub scope: BmcScope,
    pub budget: BudgetStats,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<CascadingFallback>,
    /// True when the NP-hard stress fixture / inject flag expanded the CNF.
    pub np_hard_injected: bool,
}

/// Build a BMC scope for the intents against the ranked symbol stream.
///
/// Localization uses STREAM-301/302 depth ordering:
/// - **parent**: nearest preceding symbol with `depth = target.depth - 1`
/// - **children**: following symbols at `depth = target.depth + 1` until the
///   walk returns to `depth <= target.depth`
///
/// Semantic Anchor boundary counterparts that participate in the structural
/// axiom are admitted as cone-of-influence companions without pulling in
/// unrelated global symbols.
pub fn localize_bmc_scope(stream: &RankedSymbolStream, intents: &[SurgeryIntent]) -> BmcScope {
    let indexed: Vec<&RankedSymbol> = stream.symbols.iter().collect();
    let mut hash_to_indices: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, ranked) in indexed.iter().enumerate() {
        if let Some(hash) = ranked.symbol.hash.as_ref() {
            hash_to_indices.entry(hash.as_str()).or_default().push(i);
        }
    }

    let mut modified = BTreeSet::new();
    for intent in intents {
        modified.insert(intent.target_hash.0.clone());
    }
    // If the caller supplies no intents, fall back to Semantic Anchors so
    // BMC still produces a non-global scope for empty/probe runs.
    if modified.is_empty() {
        for ranked in &stream.symbols {
            let name = ranked.symbol.name.as_deref().unwrap_or("");
            if ranked.is_anchor || is_risk_boundary_name(name) || is_order_execution_name(name) {
                if let Some(hash) = ranked.symbol.hash.as_ref() {
                    modified.insert(hash.0.clone());
                }
            }
        }
    }

    let mut parents = BTreeSet::new();
    let mut children = BTreeSet::new();
    let mut scope = BTreeSet::new();

    for hash in &modified {
        scope.insert(hash.clone());
        let Some(indices) = hash_to_indices.get(hash.as_str()) else {
            continue;
        };
        for &idx in indices {
            let target = indexed[idx];
            let depth = target.symbol.depth;

            // Immediate parent: nearest preceding symbol at depth - 1.
            if depth > 0 {
                let parent_depth = depth - 1;
                for prev in (0..idx).rev() {
                    let candidate = indexed[prev];
                    if candidate.symbol.depth == parent_depth {
                        if let Some(ph) = candidate.symbol.hash.as_ref() {
                            parents.insert(ph.0.clone());
                            scope.insert(ph.0.clone());
                        }
                        break;
                    }
                    if candidate.symbol.depth < parent_depth {
                        break;
                    }
                }
            }

            // Immediate children: following symbols at depth + 1 until we
            // leave the target's subtree.
            let child_depth = depth.saturating_add(1);
            for next in indexed.iter().take(indexed.len()).skip(idx + 1) {
                if next.symbol.depth <= depth {
                    break;
                }
                if next.symbol.depth == child_depth {
                    if let Some(ch) = next.symbol.hash.as_ref() {
                        children.insert(ch.0.clone());
                        scope.insert(ch.0.clone());
                    }
                }
            }
        }
    }

    // Cone-of-influence companions: when any risk/order boundary is in the
    // seed/parent/child set, include all risk/order boundary hashes so the
    // ENGINE-402 axiom remains checkable without global AST expansion.
    let mut touches_boundary = false;
    for hash in scope.iter().chain(modified.iter()) {
        if let Some(indices) = hash_to_indices.get(hash.as_str()) {
            for &idx in indices {
                let name = indexed[idx].symbol.name.as_deref().unwrap_or("");
                if is_risk_boundary_name(name) || is_order_execution_name(name) {
                    touches_boundary = true;
                }
            }
        }
        // Intent replacement kinds may also introduce boundaries.
    }
    for intent in intents {
        if matches_boundary_intent(intent) {
            touches_boundary = true;
        }
    }
    if touches_boundary {
        for ranked in &stream.symbols {
            let name = ranked.symbol.name.as_deref().unwrap_or("");
            if !matches!(
                ranked.symbol.op,
                IntentOp::Func | IntentOp::Call | IntentOp::Anchor | IntentOp::Decl
            ) {
                continue;
            }
            if is_risk_boundary_name(name) || is_order_execution_name(name) {
                if let Some(hash) = ranked.symbol.hash.as_ref() {
                    scope.insert(hash.0.clone());
                }
            }
        }
    }

    let excluded_global_symbols = stream
        .symbols
        .iter()
        .filter(|ranked| {
            ranked
                .symbol
                .hash
                .as_ref()
                .map(|h| !scope.contains(&h.0))
                .unwrap_or(true)
        })
        .count();

    BmcScope {
        modified_hashes: modified.into_iter().map(NodeHash).collect(),
        parent_hashes: parents.into_iter().map(NodeHash).collect(),
        child_hashes: children.into_iter().map(NodeHash).collect(),
        scope_hashes: scope.into_iter().map(NodeHash).collect(),
        excluded_global_symbols,
        evaluated_global: false,
    }
}

fn matches_boundary_intent(intent: &SurgeryIntent) -> bool {
    use symbotree_core::SurgeryOp;
    match &intent.operation {
        SurgeryOp::Excise => true, // may remove a boundary; keep companions
        SurgeryOp::Inject { replacement_kind } | SurgeryOp::Replace { replacement_kind } => {
            is_risk_boundary_name(replacement_kind) || is_order_execution_name(replacement_kind)
        }
        SurgeryOp::AstSpliceV1 { .. } => false,
    }
}

/// Project a ranked stream down to the BMC-localized symbol set.
///
/// Symbols whose hashes fall outside [`BmcScope::scope_hashes`] are dropped
/// so OfflineSmtBackend never sees global application state.
pub fn localize_stream(stream: &RankedSymbolStream, scope: &BmcScope) -> RankedSymbolStream {
    let scope_set: HashSet<&str> = scope.scope_hashes.iter().map(|h| h.as_str()).collect();
    let symbols: Vec<RankedSymbol> = stream
        .symbols
        .iter()
        .filter(|ranked| {
            ranked
                .symbol
                .hash
                .as_ref()
                .map(|h| scope_set.contains(h.as_str()))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let anchor_count = symbols.iter().filter(|s| s.is_anchor).count();
    RankedSymbolStream {
        path: stream.path.clone(),
        language: stream.language,
        symbols,
        source_node_count: stream.source_node_count,
        threshold_percentile: stream.threshold_percentile,
        cutoff_score: stream.cutoff_score,
        pre_threshold_count: stream.pre_threshold_count,
        anchor_count,
        threshold_floor_applied: stream.threshold_floor_applied,
        pre_had_control_flow: stream.pre_had_control_flow,
        pre_had_func: stream.pre_had_func,
    }
}

/// Number of free Boolean variables injected by the NP-hard stress path.
///
/// Sized so cooperative DPLL exploration exceeds the 50ms budget on CI
/// runners while remaining deterministic and offline-testable.
pub const NP_HARD_FREE_VARS: usize = 36;

/// Append an intentionally hard (exponential DPLL) CNF fragment.
///
/// The fragment is a chain of pairwise XOR-style constraints over many free
/// atoms with no unit propagation shortcuts, forcing deep search that the
/// 50ms watchdog must abort.
pub fn inject_np_hard_constraints(formula: &mut crate::smt::encode::CnfFormula) {
    use crate::smt::encode::{Atom, Clause, Literal};

    let base = formula.atoms.len() as u32;
    for i in 0..NP_HARD_FREE_VARS {
        // Re-use OrderExecution as a stand-in Boolean sort; the offline
        // solver only cares about atom cardinality / clause structure.
        formula.atoms.push(Atom::OrderExecution);
        let _ = i;
    }
    // Dense 3-SAT-like clauses without units: for each triple of consecutive
    // free vars emit (a ∨ b ∨ c) and (¬a ∨ ¬b ∨ ¬c) so neither polarity is
    // forced and the search tree fans out.
    let free: Vec<u32> = (0..NP_HARD_FREE_VARS as u32).map(|i| base + i).collect();
    if free.len() < 3 {
        return;
    }
    for window in free.windows(3) {
        let (a, b, c) = (window[0], window[1], window[2]);
        formula.clauses.push(Clause {
            literals: vec![Literal::pos(a), Literal::pos(b), Literal::pos(c)],
        });
        formula.clauses.push(Clause {
            literals: vec![Literal::neg(a), Literal::neg(b), Literal::neg(c)],
        });
        formula.clauses.push(Clause {
            literals: vec![Literal::pos(a), Literal::neg(b), Literal::pos(c)],
        });
        formula.clauses.push(Clause {
            literals: vec![Literal::neg(a), Literal::pos(b), Literal::neg(c)],
        });
    }
    // Extra interlocking clauses to defeat early SAT shortcuts.
    for i in 0..free.len().saturating_sub(1) {
        formula.clauses.push(Clause {
            literals: vec![Literal::pos(free[i]), Literal::pos(free[i + 1])],
        });
        formula.clauses.push(Clause {
            literals: vec![Literal::neg(free[i]), Literal::neg(free[i + 1])],
        });
        formula.clauses.push(Clause {
            literals: vec![Literal::pos(free[i]), Literal::neg(free[i + 1])],
        });
    }
    formula.axioms.push(format!(
        "ENGINE-403 NP-hard BMC stress ({NP_HARD_FREE_VARS} free vars)"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, SurgeryOp};
    use symbotree_stream::{IntentOp, StreamSymbol};

    fn ranked(name: &str, node_id: u64, depth: u32) -> RankedSymbol {
        RankedSymbol {
            symbol: StreamSymbol {
                op: IntentOp::Func,
                kind: "function_definition".into(),
                node_id,
                depth,
                named: true,
                name: Some(name.into()),
                hash: Some(NodeHash::from_bytes(name.as_bytes())),
            },
            score: 1.0,
            is_anchor: is_risk_boundary_name(name) || is_order_execution_name(name),
            anchor_kind: None,
        }
    }

    fn sample_stream() -> RankedSymbolStream {
        // Synthetic DFS: root(0) → risk_check(1) → if(2); order_execute(1); main(1)
        RankedSymbolStream {
            path: "samples/intent/trade.cpp".into(),
            language: Language::Cpp,
            symbols: vec![
                ranked("translation_unit", 0, 0),
                ranked("risk_check", 1, 1),
                ranked("risk_if", 2, 2),
                ranked("order_execute", 3, 1),
                ranked("main", 4, 1),
                ranked("helper_global", 5, 1),
            ],
            source_node_count: 6,
            threshold_percentile: Some(40.0),
            cutoff_score: Some(0.0),
            pre_threshold_count: 6,
            anchor_count: 2,
            threshold_floor_applied: false,
            pre_had_control_flow: true,
            pre_had_func: true,
        }
    }

    #[test]
    fn localization_includes_parent_and_children_excludes_global() {
        let stream = sample_stream();
        let risk = NodeHash::from_bytes(b"risk_check");
        let intents = [SurgeryIntent {
            target_hash: risk.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "risk_guard".into(),
            },
            rationale: "harden".into(),
        }];
        let scope = localize_bmc_scope(&stream, &intents);
        assert!(!scope.evaluated_global);
        assert!(scope.modified_hashes.contains(&risk));
        assert!(
            scope
                .parent_hashes
                .iter()
                .any(|h| h == &NodeHash::from_bytes(b"translation_unit")),
            "expected translation_unit parent in scope, got {:?}",
            scope.parent_hashes
        );
        assert!(
            scope
                .child_hashes
                .iter()
                .any(|h| h == &NodeHash::from_bytes(b"risk_if")),
            "expected risk_if child in scope, got {:?}",
            scope.child_hashes
        );
        // Boundary companions stay (order_execute); unrelated globals drop.
        assert!(scope.contains_hash(&NodeHash::from_bytes(b"order_execute")));
        assert!(!scope.contains_hash(&NodeHash::from_bytes(b"helper_global")));
        assert!(scope.excluded_global_symbols >= 1);

        let local = localize_stream(&stream, &scope);
        assert!(local
            .symbols
            .iter()
            .all(|s| s.symbol.name.as_deref() != Some("helper_global")));
        assert!(local
            .symbols
            .iter()
            .all(|s| s.symbol.name.as_deref() != Some("main")));
    }

    #[test]
    fn cascading_fallback_never_admits_decoder() {
        let fb = CascadingFallback::timeout();
        assert!(!fb.decoder_admitted);
        assert_eq!(fb.reason, CascadingFallbackReason::SmtTimeout);
    }
}
