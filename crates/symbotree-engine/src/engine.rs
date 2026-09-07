//! Neural engine entry point: ranked stream → structural intents (ENGINE-401)
//! with optional constrained decoding (ENGINE-404) and Z3 SMT gatekeeping
//! (ENGINE-402).
//!
//! The engine is deliberately stripped of syntax generation. It ingests a
//! STREAM-302/303 thresholded [`RankedSymbolStream`], runs compact symbolic
//! attention (paged KV), routes to a Local/Cloud/Mock LLM backend, optionally
//! re-emits intents through Outlines-style constrained decoding + logit
//! masking, and emits [`SurgeryIntent`] values only. ENGINE-402 then verifies
//! those intents on CPU SMT worker threads before any decoder admission.

use crate::attention::{symbolic_attention, AttentionPass};
use crate::backend::{assert_structural_only, BackendError, BackendKind, CapabilityRequirements};
use crate::constrained::{
    ConstrainedDecodeReport, ConstrainedDecoder, HALLUCINATION_STRESS_TEMPERATURE,
};
use crate::kv_cache::{PagedKvCache, DEFAULT_MAX_RESIDENT_PAGES, DEFAULT_PAGE_BYTES};
use crate::router::{materialize, route, RoutedBackend, RouterConfig, RoutingDecision};
use crate::smt::{
    gatekeep_intents_parallel_with, inject_risk_bypass_intents, smt_budget_from_env, GateVerdict,
    GatekeepOptions, GatekeepingReport, SMT_TIME_BUDGET,
};
use crate::vram::{VramBudget, VramSnapshot, VRAM_HARD_CEILING_BYTES};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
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
    /// When true, run ENGINE-402 SMT gatekeeping after routing (CPU pool).
    pub smt_gate: bool,
    /// Optional override for `SYMBOTREE_SMT_THREADS`.
    pub smt_threads: Option<usize>,
    /// Testing strategy: after routing, inject a malformed Excise of the
    /// pre-trade risk-check node so Z3 must reject the batch.
    pub inject_risk_bypass: bool,
    /// ENGINE-403: restrict SMT validation to the localized BMC subtree
    /// (modified node + immediate parent + children). Default `true`.
    pub bmc: bool,
    /// ENGINE-403 hard SMT wall/CPU budget (default 50ms).
    pub smt_budget: Duration,
    /// Testing strategy: inject an NP-hard CNF fragment so the 50ms budget
    /// must fire and Cascading Constraint Fallback rejects the command.
    pub inject_np_hard: bool,
    /// ENGINE-404: re-emit backend intents through constrained decoding with
    /// logit masking (Outlines/Guidance-style schema enforcement).
    pub constrained_decoding: bool,
    /// Inference temperature for constrained decoding. DoD stress default is
    /// [`HALLUCINATION_STRESS_TEMPERATURE`] (`1.5`).
    pub temperature: f64,
    /// Optional RNG seed for the mockable constrained sampler.
    pub constrained_seed: u64,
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
            smt_gate: false,
            smt_threads: None,
            inject_risk_bypass: false,
            bmc: true,
            smt_budget: smt_budget_from_env(),
            inject_np_hard: false,
            constrained_decoding: false,
            temperature: HALLUCINATION_STRESS_TEMPERATURE,
            constrained_seed: 0xE404_C0DE,
        }
    }
}

fn default_actual_backend() -> BackendKind {
    BackendKind::Mock
}

/// Full report from one routing pass (CLI / orchestrator facing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentRoutingReport {
    pub path: String,
    pub language: String,
    /// Requested / selected backend (router decision).
    pub backend: BackendKind,
    /// Interpreter that actually produced intents (ENGINE-405).
    #[serde(default = "default_actual_backend")]
    pub actual_backend: BackendKind,
    pub routing: RoutingDecision,
    pub intents: Vec<SurgeryIntent>,
    /// Successful empty search: no supported insecure/alloc/risk pattern.
    #[serde(default)]
    pub no_supported_match: bool,
    /// STREAM-302 dropped nodes; the ranked view is not the whole program.
    #[serde(default)]
    pub observation_partial: bool,
    pub attention: AttentionPass,
    pub vram: VramSnapshot,
    pub symbol_count: usize,
    pub pre_threshold_count: usize,
    pub anchor_count: usize,
    /// Always false: the engine never regenerates syntax.
    pub emitted_syntax: bool,
    /// ENGINE-402 SMT gatekeeping result when `--smt-gate` / `smt_gate` is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gatekeeping: Option<GatekeepingReport>,
    /// Intents approved for decoder admission after SMT (subset of `intents`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoder_intents: Option<Vec<SurgeryIntent>>,
    /// ENGINE-404 constrained-decoding report when enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constrained: Option<ConstrainedDecodeReport>,
}

/// Routing + SMT gatekeeping composite report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatedIntentReport {
    pub routing: IntentRoutingReport,
    pub gatekeeping: GatekeepingReport,
    /// False when Z3 rejects — decoder must not see these intents.
    pub decoder_admitted: bool,
}

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Backend(#[from] BackendError),
    #[error(transparent)]
    Kv(#[from] crate::kv_cache::KvCacheError),
    #[error("ranked stream for `{0}` carries no hashed symbols; cannot emit SurgeryIntent")]
    NoHashedSymbols(String),
    #[error("SMT structural gatekeeping rejected intents for `{path}`: {violations:?}")]
    SmtRejected {
        path: String,
        violations: Vec<String>,
    },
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
    ///
    /// When [`EngineOptions::constrained_decoding`] is set, ENGINE-404 logit
    /// masking re-emits backend candidates under the SurgeryIntent schema.
    /// When [`EngineOptions::smt_gate`] is set, ENGINE-402 SMT validation runs
    /// on the CPU worker pool after routing (asynchronous to GPU attention).
    pub fn route_intents(
        &mut self,
        stream: &RankedSymbolStream,
        modified: &[NodeHash],
    ) -> Result<IntentRoutingReport, EngineError> {
        let mut report = self.route_intents_ungated(stream, modified)?;
        if self.options.smt_gate || self.options.inject_risk_bypass || self.options.inject_np_hard {
            let mut candidates = report.intents.clone();
            if self.options.inject_risk_bypass {
                // Drop any sound risk_guard injections so the malformed Excise
                // batch is the sole proposal under test (DoD reject path).
                candidates.retain(|intent| {
                    !intent.rationale.contains("risk_guard")
                        && !matches!(
                            &intent.operation,
                            SurgeryOp::Inject { replacement_kind }
                                if replacement_kind == "risk_guard"
                        )
                });
                candidates.extend(inject_risk_bypass_intents(stream));
            }
            let gate_opts = GatekeepOptions {
                budget: if self.options.smt_budget == Duration::ZERO {
                    SMT_TIME_BUDGET
                } else {
                    self.options.smt_budget
                },
                inject_np_hard: self.options.inject_np_hard,
                bmc: self.options.bmc,
            };
            let gate = gatekeep_intents_parallel_with(
                stream,
                &candidates,
                self.options.smt_threads,
                gate_opts,
            );
            report.intents = candidates;
            report.decoder_intents = Some(gate.approved_intents.clone());
            report.gatekeeping = Some(gate);
        }
        Ok(report)
    }

    /// ENGINE-401 routing (+ optional ENGINE-404 constrained decoding); no SMT.
    pub fn route_intents_ungated(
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

        // GPU / attention path — completes before any CPU SMT work.
        let attention = symbolic_attention(
            &stream.symbols,
            modified,
            &mut self.kv,
            self.options.max_attention_hits,
        )?;

        let (intents, constrained) = if self.options.constrained_decoding {
            let decoder = ConstrainedDecoder::default()
                .with_temperature(self.options.temperature)
                .with_seed(self.options.constrained_seed);
            let (intents, report) = crate::constrained::constrained_interpret_with(
                backend.as_intent_backend(),
                stream,
                &attention.hits,
                &decoder,
            )?;
            (intents, Some(report))
        } else {
            let intents = self.interpret_with(&backend, stream, &attention.hits)?;
            (intents, None)
        };
        assert_structural_only(&intents)?;

        let emitted_syntax = constrained
            .as_ref()
            .map(|c| c.emitted_syntax)
            .unwrap_or(false);

        Ok(IntentRoutingReport {
            path: stream.path.clone(),
            language: stream.language.as_str().to_string(),
            backend: backend.kind(),
            actual_backend: backend.actual_kind(),
            routing: decision,
            no_supported_match: intents.is_empty(),
            observation_partial: stream.pre_threshold_count > stream.symbols.len(),
            intents,
            attention,
            vram: self.kv.snapshot(),
            symbol_count: stream.symbols.len(),
            pre_threshold_count: stream.pre_threshold_count,
            anchor_count: stream.anchor_count,
            emitted_syntax,
            gatekeeping: None,
            decoder_intents: None,
            constrained,
        })
    }

    /// Route then SMT-gate; returns a composite report. Rejected batches never
    /// set `decoder_admitted`.
    pub fn route_and_gatekeep(
        &mut self,
        stream: &RankedSymbolStream,
        modified: &[NodeHash],
    ) -> Result<GatedIntentReport, EngineError> {
        let mut options = self.options.clone();
        options.smt_gate = true;
        let prior = std::mem::replace(&mut self.options, options);
        let routing = self.route_intents(stream, modified);
        self.options = prior;
        let routing = routing?;
        let gatekeeping = routing
            .gatekeeping
            .clone()
            .expect("smt_gate always attaches gatekeeping");
        let decoder_admitted =
            gatekeeping.decoder_admitted && matches!(gatekeeping.verdict, GateVerdict::Approved);
        Ok(GatedIntentReport {
            routing,
            gatekeeping,
            decoder_admitted,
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

/// Convenience: route + CPU SMT gatekeeping (ENGINE-402).
pub fn route_and_gatekeep(stream: &RankedSymbolStream) -> Result<GatedIntentReport, EngineError> {
    let mut engine = NeuralEngine::new(EngineOptions {
        smt_gate: true,
        ..EngineOptions::default()
    });
    engine.route_and_gatekeep(stream, &[])
}
