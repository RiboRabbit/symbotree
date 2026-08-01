//! Neuro-symbolic LLM engine: structural intent routing & attention (ENGINE-401).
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

pub mod attention;
pub mod backend;
pub mod edit_loop;
pub mod engine;
pub mod kv_cache;
pub mod router;
pub mod vram;

pub use attention::{symbolic_attention, AttentionHit, AttentionPass};
pub use backend::{
    assert_structural_only, BackendError, BackendKind, CapabilityRequirements, CloudLlmBackend,
    IntentBackend, LocalLlmBackend, MockBackend,
};
pub use edit_loop::{run_autonomous_edit_loop, EditLoopReport, AUTONOMOUS_LOOP_ITERATIONS};
pub use engine::{
    route_structural_intents, EngineError, EngineOptions, IntentRoutingReport, NeuralEngine,
};
pub use kv_cache::{KvCacheError, KvPage, PagedKvCache, DEFAULT_PAGE_BYTES};
pub use router::{materialize, route, RoutedBackend, RouterConfig, RoutingDecision};
pub use vram::{
    VramBudget, VramOom, VramSnapshot, VRAM_HARD_CEILING_BYTES, VRAM_SOFT_TARGET_BYTES,
};
