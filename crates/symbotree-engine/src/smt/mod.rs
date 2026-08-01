//! Z3 SMT structural gatekeeping (ENGINE-402).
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
//! ENGINE-402 (CPU SMT pool — asynchronous to GPU)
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
//! system `libz3`. The encoding + accept/reject paths are exercised fully;
//! a future `z3` feature can swap the backend without changing the gate API.

mod encode;
mod gatekeep;
mod names;
mod pool;
mod solver;

pub use encode::{
    encode_structural_constraints, Atom, AtomId, Clause, CnfFormula, Literal, StructuralWorld,
};
pub use gatekeep::{
    gatekeep_intents, gatekeep_offline, inject_risk_bypass_intent, inject_risk_bypass_intents,
    GateDecision, GateVerdict, GatekeepingReport, IntentGateResult,
};
pub use names::{is_order_execution_name, is_risk_boundary_name};
pub use pool::{
    gatekeep_intents_parallel, gatekeep_jobs_parallel, SmtPoolConfig, SmtWorkerPool,
    SMT_THREADS_ENV_VAR,
};
pub use solver::{OfflineSmtBackend, SatResult, SmtBackend, SmtBackendKind, SmtError, SolverStats};
