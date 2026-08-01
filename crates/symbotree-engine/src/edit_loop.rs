//! Autonomous structural-intent editing loop (ENGINE-401 testing strategy).
//!
//! Runs continuous iterations that:
//! 1. Pin compact symbolic attention on the working set of modified nodes
//! 2. Re-route through the LLM backend for fresh [`SurgeryIntent`]s
//! 3. Rotate KV-cache pages (PagedAttention) so VRAM never exceeds 24 GiB
//!
//! The docx asks for 1,000 continuous iterations; CI uses that count with the
//! deterministic mock backend so the suite stays offline and fast.

use crate::backend::BackendKind;
use crate::engine::{EngineError, EngineOptions, IntentRoutingReport, NeuralEngine};
use crate::router::RouterConfig;
use crate::vram::VRAM_HARD_CEILING_BYTES;
use serde::{Deserialize, Serialize};
use symbotree_core::NodeHash;
use symbotree_stream::RankedSymbolStream;

/// Default iteration count matching the ENGINE-401 testing strategy.
pub const AUTONOMOUS_LOOP_ITERATIONS: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditLoopReport {
    pub iterations: usize,
    pub intents_emitted: usize,
    pub peak_vram_bytes: u64,
    pub final_vram_bytes: u64,
    pub ceiling_bytes: u64,
    pub kv_evictions: u64,
    pub oom: bool,
    pub within_hard_ceiling: bool,
    pub backend: BackendKind,
    /// Last iteration's routing report (for DoD inspection).
    pub last: Option<IntentRoutingReport>,
}

/// Run `iterations` autonomous structural-intent passes against `stream`.
///
/// Each iteration treats the previous intents' target hashes as the modified
/// working set, forcing attention + KV traffic to churn without ever asking
/// the backend for raw syntax.
pub fn run_autonomous_edit_loop(
    stream: &RankedSymbolStream,
    iterations: usize,
) -> Result<EditLoopReport, EngineError> {
    let options = EngineOptions {
        router: RouterConfig {
            force: Some(BackendKind::Mock),
            ..RouterConfig::default()
        },
        // Keep pages small so 1k iterations exercise eviction under the ceiling.
        page_bytes: 4 * 1024,
        max_resident_pages: 64,
        vram_ceiling_bytes: VRAM_HARD_CEILING_BYTES,
        max_attention_hits: 8,
        // ENGINE-401 VRAM loop stays ungated; SMT is ENGINE-402's concern.
        smt_gate: false,
        inject_risk_bypass: false,
        ..EngineOptions::default()
    };
    let mut engine = NeuralEngine::new(options);
    let mut modified: Vec<NodeHash> = Vec::new();
    let mut intents_emitted = 0usize;
    let mut last = None;
    let mut oom = false;
    let backend = BackendKind::Mock;

    for i in 0..iterations {
        // Rotate synthetic focus keys so the paged cache must evict, mimicking
        // continuous autonomous iteration without regenerating source.
        if i > 0 && i % 7 == 0 {
            if let Some(hash) = modified.first().cloned() {
                engine.kv_mut().drop_focus(hash.as_str());
            }
            // Inject a transient focus to stress paging; attention still only
            // sees structural hashes from the ranked stream.
            let transient = NodeHash::from_bytes(format!("iter-{i}").as_bytes());
            let _ = engine.kv_mut().pin_focus(transient.as_str(), 16);
        }

        match engine.route_intents(stream, &modified) {
            Ok(report) => {
                intents_emitted = intents_emitted.saturating_add(report.intents.len());
                modified = report
                    .intents
                    .iter()
                    .map(|intent| intent.target_hash.clone())
                    .collect();
                // Cap working set so attention stays compact.
                modified.truncate(8);
                last = Some(report);
            }
            Err(EngineError::Kv(crate::kv_cache::KvCacheError::Vram(_))) => {
                oom = true;
                break;
            }
            Err(err) => return Err(err),
        }

        if !engine.kv().budget().within_hard_ceiling() {
            oom = true;
            break;
        }
    }

    let snap = engine.kv().snapshot();
    Ok(EditLoopReport {
        iterations: if oom {
            last.as_ref().map(|_| iterations).unwrap_or(0)
        } else {
            iterations
        },
        intents_emitted,
        peak_vram_bytes: snap.peak_bytes,
        final_vram_bytes: snap.used_bytes,
        ceiling_bytes: snap.ceiling_bytes,
        kv_evictions: engine.kv().evictions(),
        oom,
        within_hard_ceiling: !oom
            && snap.peak_bytes <= VRAM_HARD_CEILING_BYTES
            && engine.kv().budget().within_hard_ceiling(),
        backend,
        last,
    })
}
