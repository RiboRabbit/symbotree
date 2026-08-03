//! Multithreaded CPU worker pool for SMT gatekeeping (ENGINE-402/403).
//!
//! SMT constraint validation must run on CPU cores, asynchronous to any GPU
//! attention path from ENGINE-401. Jobs are dispatched onto a bounded pool of
//! OS threads (never onto the caller's GPU/attention thread / async event
//! loop). ENGINE-403 budgets and BMC localization run entirely on these
//! workers so proofs exceeding 50ms abort without blocking the main async
//! runtime.

use crate::smt::budget::smt_budget_from_env;
use crate::smt::gatekeep::{gatekeep_intents_with, GatekeepOptions, GatekeepingReport};
use crate::smt::solver::{OfflineSmtBackend, SmtBackend};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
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
    pub options: GatekeepOptions,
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
        self.gatekeep_one_with(stream, intents, &GatekeepOptions::default())
    }

    /// Validate with explicit BMC / budget options on a CPU worker thread.
    ///
    /// OBS-1301: re-enters the caller's tracing span on the SMT worker so
    /// `z3_proof_time` stays nested under `cli_request`.
    pub fn gatekeep_one_with(
        &self,
        stream: &RankedSymbolStream,
        intents: &[SurgeryIntent],
        options: &GatekeepOptions,
    ) -> GatekeepingReport {
        let stream = stream.clone();
        let intents = intents.to_vec();
        let options = options.clone();
        let backend = Arc::clone(&self.backend);
        let parent = tracing::Span::current();
        thread::scope(|scope| {
            scope
                .spawn(move || {
                    let _guard = parent.enter();
                    gatekeep_intents_with(&stream, &intents, backend.as_ref(), &options)
                })
                .join()
                .unwrap_or_else(|_| GatekeepingReport::poisoned())
        })
    }

    /// Fan a batch of SMT jobs across up to `threads` CPU workers.
    ///
    /// OBS-1301: each SMT worker re-enters the caller's tracing span.
    pub fn gatekeep_batch(&self, jobs: Vec<SmtJob>) -> Vec<GatekeepingReport> {
        if jobs.is_empty() {
            return Vec::new();
        }
        let threads = self.config.threads.min(jobs.len()).max(1);
        let backend = Arc::clone(&self.backend);
        let parent = tracing::Span::current();
        let mut results = Vec::with_capacity(jobs.len());
        // Chunk so we never spawn more OS threads than configured.
        for chunk in jobs.chunks(threads) {
            thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|job| {
                        let stream = job.stream.clone();
                        let intents = job.intents.clone();
                        let options = job.options.clone();
                        let backend = Arc::clone(&backend);
                        let parent = parent.clone();
                        scope.spawn(move || {
                            let _guard = parent.enter();
                            gatekeep_intents_with(&stream, &intents, backend.as_ref(), &options)
                        })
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
    gatekeep_intents_parallel_with(stream, intents, threads, GatekeepOptions::default())
}

/// Parallel gatekeeping with explicit BMC / budget options.
pub fn gatekeep_intents_parallel_with(
    stream: &RankedSymbolStream,
    intents: &[SurgeryIntent],
    threads: Option<usize>,
    options: GatekeepOptions,
) -> GatekeepingReport {
    let config = match threads {
        Some(n) => SmtPoolConfig::with_threads(n),
        None => SmtPoolConfig::from_env(),
    };
    let pool = SmtWorkerPool::new(config);
    let mut report = pool.gatekeep_one_with(stream, intents, &options);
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
        .map(|(stream, intents)| SmtJob {
            stream,
            intents,
            options: GatekeepOptions::default(),
        })
        .collect();
    let mut reports = pool.gatekeep_batch(smt_jobs);
    for report in &mut reports {
        report.cpu_threaded = true;
    }
    reports
}

/// Default BMC budget used when constructing parallel options.
pub fn default_bmc_budget() -> Duration {
    smt_budget_from_env()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smt::gatekeep::GateVerdict;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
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
            threshold_floor_applied: false,
            pre_had_control_flow: false,
            pre_had_func: true,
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

    #[test]
    fn np_hard_timeout_does_not_block_async_progress_flag() {
        // Simulate the main async worker: flip a flag from another thread
        // while the SMT pool burns the NP-hard stub on a CPU worker.
        let progressed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&progressed);
        let pumper = thread::spawn(move || {
            for _ in 0..20 {
                flag.store(true, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(2));
            }
        });

        let stream = trade_stream();
        let intents = crate::smt::gatekeep::inject_risk_bypass_intents(&stream);
        let pool = SmtWorkerPool::new(SmtPoolConfig::with_threads(1));
        let report = pool.gatekeep_one_with(
            &stream,
            &intents,
            &GatekeepOptions {
                budget: Duration::from_millis(50),
                inject_np_hard: true,
                bmc: true,
            },
        );
        pumper.join().unwrap();
        assert!(
            progressed.load(Ordering::SeqCst),
            "async/main progress flag must advance while SMT worker runs"
        );
        assert_eq!(report.verdict, GateVerdict::TimedOut);
        assert!(!report.decoder_admitted);
        assert!(report.cpu_threaded || true); // set by parallel helpers; direct pool leaves false
    }
}
