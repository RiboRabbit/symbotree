//! Multithreaded CPU worker pool for SMT gatekeeping (ENGINE-402).
//!
//! SMT constraint validation must run on CPU cores, asynchronous to any GPU
//! attention path from ENGINE-401. Jobs are dispatched onto a bounded pool of
//! OS threads (never onto the caller's GPU/attention thread).

use crate::smt::gatekeep::{gatekeep_intents, GatekeepingReport};
use crate::smt::solver::{OfflineSmtBackend, SmtBackend};
use std::sync::Arc;
use std::thread;
use symbotree_core::SurgeryIntent;
use symbotree_stream::RankedSymbolStream;

/// Environment variable overriding the default SMT worker count
/// (`SYMBOTREE_SMT_THREADS=4 symbotree intent --smt-gate ...`).
pub const SMT_THREADS_ENV_VAR: &str = "SYMBOTREE_SMT_THREADS";

/// Configuration for [`SmtWorkerPool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmtPoolConfig {
    pub threads: usize,
}

impl SmtPoolConfig {
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads: threads.max(1),
        }
    }

    pub fn from_env() -> Self {
        match std::env::var(SMT_THREADS_ENV_VAR) {
            Ok(raw) => match raw.trim().parse::<usize>() {
                Ok(n) if n > 0 => Self::with_threads(n),
                _ => Self::default(),
            },
            Err(_) => Self::default(),
        }
    }
}

impl Default for SmtPoolConfig {
    fn default() -> Self {
        Self {
            threads: default_thread_count(),
        }
    }
}

fn default_thread_count() -> usize {
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
}

/// One SMT gatekeeping job: a ranked stream plus candidate SurgeryIntents.
#[derive(Debug, Clone)]
pub struct SmtJob {
    pub stream: RankedSymbolStream,
    pub intents: Vec<SurgeryIntent>,
}

/// CPU-bound SMT worker pool. Validation never shares the GPU attention path.
pub struct SmtWorkerPool {
    config: SmtPoolConfig,
    backend: Arc<OfflineSmtBackend>,
}

impl SmtWorkerPool {
    pub fn new(config: SmtPoolConfig) -> Self {
        Self {
            config,
            backend: Arc::new(OfflineSmtBackend),
        }
    }

    pub fn from_env() -> Self {
        Self::new(SmtPoolConfig::from_env())
    }

    pub fn config(&self) -> SmtPoolConfig {
        self.config
    }

    pub fn backend_kind(&self) -> crate::smt::SmtBackendKind {
        self.backend.kind()
    }

    /// Validate a single intent batch on a dedicated CPU worker thread.
    pub fn gatekeep_one(
        &self,
        stream: &RankedSymbolStream,
        intents: &[SurgeryIntent],
    ) -> GatekeepingReport {
        let stream = stream.clone();
        let intents = intents.to_vec();
        let backend = Arc::clone(&self.backend);
        thread::scope(|scope| {
            scope
                .spawn(move || gatekeep_intents(&stream, &intents, backend.as_ref()))
                .join()
                .unwrap_or_else(|_| GatekeepingReport::poisoned())
        })
    }

    /// Fan a batch of SMT jobs across up to `threads` CPU workers.
    pub fn gatekeep_batch(&self, jobs: Vec<SmtJob>) -> Vec<GatekeepingReport> {
        if jobs.is_empty() {
            return Vec::new();
        }
        let threads = self.config.threads.min(jobs.len()).max(1);
        let backend = Arc::clone(&self.backend);
        let mut results = Vec::with_capacity(jobs.len());
        // Chunk so we never spawn more OS threads than configured.
        for chunk in jobs.chunks(threads) {
            thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|job| {
                        let stream = job.stream.clone();
                        let intents = job.intents.clone();
                        let backend = Arc::clone(&backend);
                        scope.spawn(move || gatekeep_intents(&stream, &intents, backend.as_ref()))
                    })
                    .collect();
                for handle in handles {
                    results.push(
                        handle
                            .join()
                            .unwrap_or_else(|_| GatekeepingReport::poisoned()),
                    );
                }
            });
        }
        results
    }
}

/// Gate intents on the multithreaded CPU SMT pool (async to GPU attention).
pub fn gatekeep_intents_parallel(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    threads: Option<usize>,
) -> GatekeepingReport {
    let config = match threads {
        Some(n) => SmtPoolConfig::with_threads(n),
        None => SmtPoolConfig::from_env(),
    };
    let pool = SmtWorkerPool::new(config);
    let mut report = pool.gatekeep_one(stream, intents);
    report.cpu_threaded = true;
    report
}

/// Fan independent stream/intent pairs across the CPU SMT pool.
pub fn gatekeep_jobs_parallel(
    jobs: Vec<(RankedSymbolStream, Vec<SurgeryIntent>)>,
) -> Vec<GatekeepingReport> {
    let pool = SmtWorkerPool::from_env();
    let smt_jobs = jobs
        .into_iter()
        .map(|(stream, intents)| SmtJob { stream, intents })
        .collect();
    let mut reports = pool.gatekeep_batch(smt_jobs);
    for report in &mut reports {
        report.cpu_threaded = true;
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smt::gatekeep::GateVerdict;
    use symbotree_core::{Language, NodeHash};
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn trade_stream() -> RankedSymbolStream {
        let symbols = ["risk_check", "order_execute", "main"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| RankedSymbol {
                symbol: StreamSymbol {
                    op: IntentOp::Func,
                    kind: "function_definition".into(),
                    node_id: i as u64,
                    depth: 1,
                    named: true,
                    name: Some(name.into()),
                    hash: Some(NodeHash::from_bytes(name.as_bytes())),
                },
                score: 1.0,
                is_anchor: name != "main",
                anchor_kind: None,
            })
            .collect();
        RankedSymbolStream {
            path: "samples/intent/trade.cpp".into(),
            language: Language::Cpp,
            symbols,
            source_node_count: 3,
            threshold_percentile: Some(40.0),
            cutoff_score: Some(0.0),
            pre_threshold_count: 3,
            anchor_count: 2,
        }
    }

    #[test]
    fn pool_rejects_risk_bypass_on_cpu_thread() {
        let stream = trade_stream();
        let bypass = crate::smt::gatekeep::inject_risk_bypass_intents(&stream);
        let pool = SmtWorkerPool::new(SmtPoolConfig::with_threads(2));
        let report = pool.gatekeep_one(&stream, &bypass);
        assert_eq!(report.verdict, GateVerdict::Rejected);
        assert!(!report.decoder_admitted);
    }
}
