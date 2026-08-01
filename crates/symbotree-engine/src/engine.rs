//! Neural engine entry point: ranked stream → structural intents (ENGINE-401).
//!
//! The engine is deliberately stripped of syntax generation. It ingests a
//! STREAM-302/303 thresholded [`RankedSymbolStream`], runs compact symbolic
//! attention (paged KV), routes to a Local/Cloud/Mock LLM backend, and emits
//! [`SurgeryIntent`] values only.

use crate::attention::{symbolic_attention, AttentionPass};
use crate::backend::{assert_structural_only, BackendError, BackendKind, CapabilityRequirements};
use crate::kv_cache::{PagedKvCache, DEFAULT_MAX_RESIDENT_PAGES, DEFAULT_PAGE_BYTES};
use crate::router::{materialize, route, RoutedBackend, RouterConfig, RoutingDecision};
use crate::vram::{VramBudget, VramSnapshot, VRAM_HARD_CEILING_BYTES};
use serde::{Deserialize, Serialize};
use symbotree_core::{NodeHash, SurgeryIntent};
use symbotree_stream::RankedSymbolStream;
use thiserror::Error;

/// Tunables for a single structural-intent routing pass.
#[derive(Debug, Clone)]
pub struct EngineOptions {
    pub router: RouterConfig,
    pub max_attention_hits: usize,
    pub page_bytes: u64,
    pub max_resident_pages: usize,
    pub vram_ceiling_bytes: u64,
    /// Optional capability overrides (else derived from the stream).
    pub capabilities: Option<CapabilityRequirements>,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            router: RouterConfig {
                // CI-safe default: deterministic mock unless the caller opts in.
                force: Some(BackendKind::Mock),
                ..RouterConfig::default()
            },
            max_attention_hits: 16,
            page_bytes: DEFAULT_PAGE_BYTES,
            max_resident_pages: DEFAULT_MAX_RESIDENT_PAGES,
            vram_ceiling_bytes: VRAM_HARD_CEILING_BYTES,
            capabilities: None,
        }
    }
}

/// Full report from one routing pass (CLI / orchestrator facing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentRoutingReport {
    pub path: String,
    pub language: String,
    pub backend: BackendKind,
    pub routing: RoutingDecision,
    pub intents: Vec<SurgeryIntent>,
    pub attention: AttentionPass,
    pub vram: VramSnapshot,
    pub symbol_count: usize,
    pub pre_threshold_count: usize,
    pub anchor_count: usize,
    /// Always false: the engine never regenerates syntax.
    pub emitted_syntax: bool,
}

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Backend(#[from] BackendError),
    #[error(transparent)]
    Kv(#[from] crate::kv_cache::KvCacheError),
    #[error("ranked stream for `{0}` carries no hashed symbols; cannot emit SurgeryIntent")]
    NoHashedSymbols(String),
}

/// Stateful neural engine with a paged KV cache and VRAM ledger.
pub struct NeuralEngine {
    options: EngineOptions,
    kv: PagedKvCache,
}

impl NeuralEngine {
    pub fn new(options: EngineOptions) -> Self {
        let budget = VramBudget::with_ceiling(options.vram_ceiling_bytes);
        let kv = PagedKvCache::new(options.page_bytes, options.max_resident_pages, budget);
        Self { options, kv }
    }

    pub fn options(&self) -> &EngineOptions {
        &self.options
    }

    pub fn kv(&self) -> &PagedKvCache {
        &self.kv
    }

    pub fn kv_mut(&mut self) -> &mut PagedKvCache {
        &mut self.kv
    }

    /// Ingest a thresholded ranked symbol stream and emit structural intents.
    pub fn route_intents(
        &mut self,
        stream: &RankedSymbolStream,
        modified: &[NodeHash],
    ) -> Result<IntentRoutingReport, EngineError> {
        if !stream.symbols.iter().any(|s| s.symbol.hash.is_some()) {
            return Err(EngineError::NoHashedSymbols(stream.path.clone()));
        }

        let caps = self
            .options
            .capabilities
            .clone()
            .unwrap_or_else(|| CapabilityRequirements::from_stream(stream));
        let decision = route(&caps, &self.options.router);
        let backend = materialize(&decision);

        let attention = symbolic_attention(
            &stream.symbols,
            modified,
            &mut self.kv,
            self.options.max_attention_hits,
        )?;

        let intents = self.interpret_with(&backend, stream, &attention.hits)?;
        assert_structural_only(&intents)?;

        Ok(IntentRoutingReport {
            path: stream.path.clone(),
            language: stream.language.as_str().to_string(),
            backend: backend.kind(),
            routing: decision,
            intents,
            attention,
            vram: self.kv.snapshot(),
            symbol_count: stream.symbols.len(),
            pre_threshold_count: stream.pre_threshold_count,
            anchor_count: stream.anchor_count,
            emitted_syntax: false,
        })
    }

    fn interpret_with(
        &self,
        backend: &RoutedBackend,
        stream: &RankedSymbolStream,
        hits: &[crate::attention::AttentionHit],
    ) -> Result<Vec<SurgeryIntent>, BackendError> {
        backend.as_intent_backend().interpret(stream, hits)
    }
}

/// Convenience: one-shot routing with default (mock-forced) options.
pub fn route_structural_intents(
    stream: &RankedSymbolStream,
) -> Result<IntentRoutingReport, EngineError> {
    let mut engine = NeuralEngine::new(EngineOptions::default());
    engine.route_intents(stream, &[])
}
