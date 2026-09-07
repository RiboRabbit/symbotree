//! Neuro-symbolic LLM engine: structural intent routing, attention (ENGINE-401),
//! Z3 SMT structural gatekeeping (ENGINE-402), Bounded Model Checking & time
//! budgeting (ENGINE-403), and constrained decoding with logit masking
//! (ENGINE-404).
//!
//! # Contract
//!
//! 1. **Input**: STREAM-302/303 thresholded [`RankedSymbolStream`] (punctuation
//!    already omitted; Semantic Anchors retained).
//! 2. **Output**: abstract [`symbotree_core::SurgeryIntent`] /
//!    [`symbotree_core::SurgeryOp`] against [`symbotree_core::NodeHash`]
//!    targets — never raw syntax.
//! 3. **GPU / attention**: compact symbolic attention over modified AST nodes
//!    only, with PagedAttention-style KV-cache pages bounded by a 24 GiB VRAM
//!    hard ceiling (mockable for CI).
//! 4. **Routing**: Local (Llama-3/Mistral class) ↔ Cloud (GPT-4o/Claude class)
//!    toggled by dynamic capability requirements; defaults to a deterministic
//!    mock backend when hardware/credentials are absent.
//! 5. **SMT gatekeeping (ENGINE-402)**: before any intent is admitted to the
//!    Local AST Surgery Decoder, a CPU-bound Z3-compatible solver verifies
//!    Boolean control-flow boundaries (e.g. OrderExecution ⇒ RiskCheckPassed),
//!    asynchronous to the GPU attention path.
//! 6. **BMC & time budgeting (ENGINE-403)**: SMT validation is restricted to
//!    the localized AST subtree (modified node + immediate parent + children)
//!    with a hard 50ms budget; timeouts trigger Cascading Constraint Fallback
//!    and never admit the decoder. Stage 4 Deny telemetry is routed into the
//!    INSTRUMENT-604 lock-free eBPF ring buffer without blocking GPU/async paths.
//! 7. **Constrained decoding (ENGINE-404)**: at the generation/routing layer,
//!    Outlines-style schema masking maps the LLM token distribution onto the
//!    SurgeryIntent Protocol Buffer contract; logit masking forces invalid
//!    structural tokens (Markdown, raw syntax) to absolute zero probability
//!    even at hallucination-inducing temperatures (`T = 1.5`).
//! 8. **Prefill / TTFT (STREAM-304)**: offline-safe Time-To-First-Token
//!    validation when feeding thresholded streams into the local neural path.

pub mod attention;
pub mod backend;
pub mod constrained;
pub mod edit_loop;
pub mod engine;
pub mod kv_cache;
pub mod prefill;
pub mod router;
pub mod smt;
pub mod vram;

pub use attention::{symbolic_attention, AttentionHit, AttentionPass};
pub use backend::{
    assert_structural_only, BackendError, BackendKind, CapabilityRequirements, CloudLlmBackend,
    IntentBackend, LocalLlmBackend, MockBackend, EXPLABS_CHAT_BASE_URL, EXPLABS_MODEL_ID,
};
pub use constrained::{
    constrained_interpret, constrained_interpret_with, schema_compliant, validate_intent_batch,
    ConstrainedDecodeReport, ConstrainedDecoder, DecodeState, LogitMask, MaskStats,
    SurgeryIntentSchema, HALLUCINATION_STRESS_TEMPERATURE, HALLUCINATION_TOKENS,
};
pub use edit_loop::{run_autonomous_edit_loop, EditLoopReport, AUTONOMOUS_LOOP_ITERATIONS};
pub use engine::{
    route_and_gatekeep, route_structural_intents, EngineError, EngineOptions, GatedIntentReport,
    IntentRoutingReport, NeuralEngine,
};
pub use kv_cache::{KvCacheError, KvPage, PagedKvCache, DEFAULT_PAGE_BYTES};
pub use prefill::{
    aggregate_prefill_suite, measure_prefill_latency, simulate_ttft_us, PrefillError,
    PrefillLatencyReport, PrefillMeasurementKind, PrefillSuiteReport, SIMULATED_BASE_OVERHEAD_US,
    SIMULATED_US_PER_TOKEN,
};
pub use router::{materialize, route, RoutedBackend, RouterConfig, RoutingDecision};
pub use smt::{
    emit_stage4_ring_telemetry, encode_structural_constraints, gatekeep_intents,
    gatekeep_intents_parallel, gatekeep_intents_parallel_with, gatekeep_offline,
    gatekeep_offline_with, inject_np_hard_constraints, inject_risk_bypass_intent,
    inject_risk_bypass_intents, is_order_execution_name, is_risk_boundary_name, localize_bmc_scope,
    localize_stream, Atom, BmcReport, BmcScope, CascadingFallback, CascadingFallbackReason, Clause,
    CnfFormula, GateDecision, GateVerdict, GatekeepOptions, GatekeepingReport, Literal,
    OfflineSmtBackend, SatResult, SmtBackend, SmtBackendKind, SmtDeadline, SmtPoolConfig,
    SmtWorkerPool, StructuralWorld, BMC_TIME_BUDGET, SMT_BUDGET_MS_ENV_VAR, SMT_THREADS_ENV_VAR,
    SMT_TIME_BUDGET,
};
pub use vram::{
    VramBudget, VramOom, VramSnapshot, VRAM_HARD_CEILING_BYTES, VRAM_SOFT_TARGET_BYTES,
};
