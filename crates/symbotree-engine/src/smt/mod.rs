//! Z3 SMT structural gatekeeping (ENGINE-402) with Bounded Model Checking
//! and time budgeting (ENGINE-403).
//!
//! Before any LLM-generated [`SurgeryIntent`] is admitted to the Local AST
//! Surgery Decoder, it must be mathematically verified against Boolean
//! control-flow boundaries extracted from the STREAM-302/303 ranked symbol
//! stream (risk-check / order-execution Semantic Anchors).
//!
//! # Pipeline placement
//!
//! ```text
//! ENGINE-401 (GPU attention / LLM routing)
//!        │ SurgeryIntent[]
//!        ▼
//! ENGINE-402/403 (CPU SMT pool — BMC-localized + 50ms budget)
//!        │ approved intents only
//!        ▼
//! DECODER-* (out of scope for this ticket)
//! ```
//!
//! # Solver backend
//!
//! Constraints are encoded as CNF over structural atoms (the same shape a Z3
//! Boolean fragment would consume). The default [`OfflineSmtBackend`] is a
//! deterministic, offline-testable propositional solver so CI never needs a
//! system `libz3`. ENGINE-403 restricts each proof to the localized AST
//! subtree (modified node + immediate parent + children) and aborts any
//! attempt exceeding 50ms via the Cascading Constraint Fallback Protocol.

mod bmc;
mod budget;
mod encode;
mod gatekeep;
mod names;
mod pool;
mod solver;

pub use bmc::{
    inject_np_hard_constraints, localize_bmc_scope, localize_stream, BmcReport, BmcScope,
    CascadingFallback, CascadingFallbackReason, BMC_TIME_BUDGET, NP_HARD_FREE_VARS,
};
pub use budget::{
    smt_budget_from_env, BudgetExceeded, BudgetStats, SmtDeadline, SMT_BUDGET_MS_ENV_VAR,
    SMT_TIME_BUDGET,
};
pub use encode::{
    encode_structural_constraints, Atom, AtomId, Clause, CnfFormula, Literal, StructuralWorld,
};
pub use gatekeep::{
    emit_stage4_ring_telemetry, gatekeep_intents, gatekeep_intents_with, gatekeep_offline,
    gatekeep_offline_with, inject_risk_bypass_intent, inject_risk_bypass_intents, GateDecision,
    GateVerdict, GatekeepOptions, GatekeepingReport, IntentGateResult,
};
pub use names::{is_order_execution_name, is_risk_boundary_name};
pub use pool::{
    default_bmc_budget, gatekeep_intents_parallel, gatekeep_intents_parallel_with,
    gatekeep_jobs_parallel, SmtPoolConfig, SmtWorkerPool, SMT_THREADS_ENV_VAR,
};
pub use solver::{OfflineSmtBackend, SatResult, SmtBackend, SmtBackendKind, SmtError, SolverStats};
