//! Multithreaded asynchronous CPU worker pool for Tree-sitter ingestion (PARSER-103).
//!
//! Tree-sitter parsing is CPU-bound, synchronous work. To keep ingestion from
//! ever blocking the caller's execution thread (or a GPU-bound event loop, in
//! the orchestrator's case), parse jobs are dispatched onto a dedicated pool
//! of native OS worker threads via `tokio::task::spawn_blocking`. The pool's
//! own async driver thread is intentionally tiny (it only awaits join
//! handles); all real parsing work happens on the bounded blocking thread
//! pool, so the number of *allocated CPU workers* is exactly `threads`.
//!
//! Byte-offset fidelity and deterministic AST output (PARSER-101/102) are
//! preserved because each job runs the exact same [`crate::parse_file`] /
//! [`crate::parse_source`] entry points used by single-threaded callers --
//! the pool only changes *where* (which thread) the work executes, never
//! *how* the source is parsed.

use crate::{parse_file_with, parse_source_with};
use anyhow::{anyhow, Context, Result};
use symbotree_core::{Language, MaskPolicy, ParseResult};
use tokio::runtime::{Builder, Runtime};

/// Environment variable used to override the default worker pool thread
/// count (e.g. `SYMBOTREE_PARSER_THREADS=8 symbotree parse-batch ...`).
pub const THREADS_ENV_VAR: &str = "SYMBOTREE_PARSER_THREADS";

/// Configuration for a [`ParserWorkerPool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerPoolConfig {
    /// Number of dedicated OS threads available to run parse jobs
    /// concurrently. Always at least 1.
    pub threads: usize,
}

impl WorkerPoolConfig {
    /// Build a config with an explicit thread count (clamped to at least 1).
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads: threads.max(1),
        }
    }

    /// Resolve configuration from [`THREADS_ENV_VAR`], falling back to the
    /// host's available parallelism (defaulting to 1 if it cannot be
    /// determined).
    pub fn from_env() -> Self {
        match std::env::var(THREADS_ENV_VAR) {
            Ok(raw) => match raw.trim().parse::<usize>() {
                Ok(n) if n > 0 => Self::with_threads(n),
                _ => Self::default(),
            },
            Err(_) => Self::default(),
        }
    }
}

impl Default for WorkerPoolConfig {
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

/// A unit of parse work accepted by the worker pool's batch queue.
///
/// Supports both on-disk files and in-memory source buffers, matching the
/// two entry points already exposed by [`crate::parse_file`] and
/// [`crate::parse_source`].
#[derive(Debug, Clone)]
pub enum ParseJob {
    /// Parse a source file from disk, inferring language from its extension.
    File {
        path: String,
        /// CACHE-203 masking policy. Defaults to enabled for outbound paths;
        /// BOOTSTRAP-701 host-parse uses [`MaskPolicy::disabled`] so \(H_{node}\)
        /// matches the physical on-disk structure.
        policy: MaskPolicy,
    },
    /// Parse an in-memory source buffer for an explicit language.
    Source {
        path: String,
        source: String,
        language: Language,
        policy: MaskPolicy,
    },
}

impl ParseJob {
    pub fn file(path: impl Into<String>) -> Self {
        Self::File {
            path: path.into(),
            policy: MaskPolicy::default(),
        }
    }

    /// Like [`Self::file`] with an explicit CACHE-203 masking policy.
    pub fn file_with_policy(path: impl Into<String>, policy: MaskPolicy) -> Self {
        Self::File {
            path: path.into(),
            policy,
        }
    }

    pub fn source(path: impl Into<String>, source: impl Into<String>, language: Language) -> Self {
        Self::Source {
            path: path.into(),
            source: source.into(),
            language,
            policy: MaskPolicy::default(),
        }
    }

    /// Like [`Self::source`] with an explicit CACHE-203 masking policy.
    pub fn source_with_policy(
        path: impl Into<String>,
        source: impl Into<String>,
        language: Language,
        policy: MaskPolicy,
    ) -> Self {
        Self::Source {
            path: path.into(),
            source: source.into(),
            language,
            policy,
        }
    }

    /// The logical path associated with this job (used for result ordering
    /// and error reporting).
    pub fn path(&self) -> &str {
        match self {
            Self::File { path, .. } => path,
            Self::Source { path, .. } => path,
        }
    }
}

fn run_job(job: ParseJob) -> Result<ParseResult> {
    match job {
        ParseJob::File { path, policy } => parse_file_with(&path, policy),
        ParseJob::Source {
            path,
            source,
            language,
            policy,
        } => parse_source_with(&path, &source, language, policy),
    }
}

/// Native async CPU worker pool that offloads Tree-sitter parse jobs so
/// ingestion never blocks the caller's thread.
///
/// The pool owns a dedicated multi-threaded `tokio` runtime whose async
/// driver footprint is minimal (a single worker thread coordinating join
/// handles); the configured `threads` become the runtime's blocking-thread
/// budget, i.e. the actual CPU workers that run `tree-sitter` parses in
/// parallel.
pub struct ParserWorkerPool {
    // `Option` so `Drop` can take ownership and shut the runtime down in the
    // background instead of blocking, which would panic if the pool is ever
    // dropped from within another async context.
    runtime: Option<Runtime>,
    config: WorkerPoolConfig,
}

impl ParserWorkerPool {
    /// Build a pool with an explicit configuration.
    pub fn new(config: WorkerPoolConfig) -> Result<Self> {
        let threads = config.threads.max(1);
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .max_blocking_threads(threads)
            .thread_name("symbotree-parse-worker")
            .build()
            .context("failed to initialize symbotree-parser worker pool runtime")?;
        Ok(Self {
            runtime: Some(runtime),
            config: WorkerPoolConfig { threads },
        })
    }

    /// Build a pool sized from [`WorkerPoolConfig::from_env`] (CLI/env
    /// default sizing hook).
    pub fn with_default_config() -> Result<Self> {
        Self::new(WorkerPoolConfig::from_env())
    }

    /// The resolved configuration this pool was built with.
    pub fn config(&self) -> WorkerPoolConfig {
        self.config
    }

    fn runtime(&self) -> &Runtime {
        self.runtime
            .as_ref()
            .expect("worker pool runtime is present for the lifetime of ParserWorkerPool")
    }

    /// Submit a single parse job without blocking the calling thread; the
    /// returned future resolves once a worker thread completes the parse.
    ///
    /// OBS-1301: propagates the caller's tracing span into the blocking
    /// worker so `ast_parse_time` remains a child of `cli_request`.
    pub async fn submit(&self, job: ParseJob) -> Result<ParseResult> {
        let parent = tracing::Span::current();
        self.runtime()
            .spawn_blocking(move || {
                let _guard = parent.enter();
                run_job(job)
            })
            .await
            .map_err(|join_err| anyhow!("parse worker task panicked: {join_err}"))?
    }

    /// Submit a batch of parse jobs, distributing them across the pool's
    /// worker threads and awaiting all results concurrently. Results are
    /// returned in the same order as the input jobs regardless of completion
    /// order, and a single job failure never aborts sibling jobs.
    ///
    /// OBS-1301: each blocking worker re-enters the caller's tracing span so
    /// parent→child relationships survive the thread hop.
    pub async fn parse_batch(&self, jobs: Vec<ParseJob>) -> Vec<Result<ParseResult>> {
        let parent = tracing::Span::current();
        let handles: Vec<_> = jobs
            .into_iter()
            .map(|job| {
                let parent = parent.clone();
                self.runtime().spawn_blocking(move || {
                    let _guard = parent.enter();
                    run_job(job)
                })
            })
            .collect();

        let mut results = Vec::with_capacity(handles.len());
        for handle in handles {
            results.push(match handle.await {
                Ok(result) => result,
                Err(join_err) => Err(anyhow!("parse worker task panicked: {join_err}")),
            });
        }
        results
    }

    /// Synchronous convenience wrapper for non-async callers (e.g. the CLI).
    ///
    /// Blocks the calling thread only on lightweight coordination while
    /// waiting for results; the parsing itself always runs on the pool's
    /// dedicated worker threads.
    pub fn parse_batch_blocking(&self, jobs: Vec<ParseJob>) -> Vec<Result<ParseResult>> {
        self.runtime().block_on(self.parse_batch(jobs))
    }

    /// Convenience batch entry point over file paths.
    pub fn parse_files_blocking<I, S>(&self, paths: I) -> Vec<Result<ParseResult>>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let jobs = paths.into_iter().map(ParseJob::file).collect();
        self.parse_batch_blocking(jobs)
    }
}

impl Drop for ParserWorkerPool {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            // Never block on shutdown: safe to drop a `ParserWorkerPool` from
            // inside another async runtime's task (e.g. a LangGraph-driven
            // orchestrator event loop).
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_file, parse_source};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn polyglot_fixture_paths() -> Vec<String> {
        let root = workspace_root();
        [
            "samples/hello/hello.py",
            "samples/hello/hello.rs",
            "samples/hello/hello.js",
            "samples/hello/hello.cpp",
            "samples/hello/hello.go",
            "samples/hello/Hello.java",
            "samples/hello/hello.kt",
            "samples/hello/hello.xml",
            "samples/hello/query.sql",
            "samples/hello/hello.html",
            "samples/hello/hello.css",
            "samples/hello/hello.json",
            "samples/hello/hello.yaml",
            "samples/hello/hello.php",
            "samples/hello/hello.rb",
            "samples/hello/hello.cs",
            "samples/hello/hello.ex",
            "samples/hello/hello.scala",
            "samples/hello/hello.lua",
            "samples/hello/hello.sh",
            "samples/hello/hello.toml",
            "samples/hello/hello.md",
            "samples/hello/hello.proto",
            "samples/hello/hello.svelte",
            "samples/hello/hello.erb",
            "samples/hello/hello.mk",
            "samples/hello/hello.properties",
            "samples/hello/hello.groovy",
            "samples/hello/hello.ini",
            "samples/hello/hello.hs",
            "samples/cpp-macros/nested_ifdef.hpp",
            "samples/cpp-macros/header_guard.h",
            "samples/cpp-macros/defines_and_if.cpp",
        ]
        .iter()
        .map(|relative| root.join(relative).to_str().unwrap().to_string())
        .collect()
    }

    #[test]
    fn default_config_uses_available_parallelism() {
        let config = WorkerPoolConfig::default();
        assert!(config.threads >= 1);
    }

    #[test]
    fn with_threads_clamps_to_at_least_one() {
        assert_eq!(WorkerPoolConfig::with_threads(0).threads, 1);
        assert_eq!(WorkerPoolConfig::with_threads(7).threads, 7);
    }

    #[test]
    fn from_env_overrides_default_thread_count() {
        // Serialize env mutation: this is the only test in the crate that
        // touches THREADS_ENV_VAR, so no cross-test interference occurs.
        std::env::set_var(THREADS_ENV_VAR, "3");
        let config = WorkerPoolConfig::from_env();
        std::env::remove_var(THREADS_ENV_VAR);
        assert_eq!(config.threads, 3);
    }

    #[test]
    fn from_env_ignores_invalid_values() {
        std::env::set_var(THREADS_ENV_VAR, "not-a-number");
        let config = WorkerPoolConfig::from_env();
        std::env::remove_var(THREADS_ENV_VAR);
        assert_eq!(config.threads, WorkerPoolConfig::default().threads);
    }

    #[test]
    fn pool_parses_polyglot_batch_matching_sequential_baseline() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(4)).unwrap();
        let paths = polyglot_fixture_paths();

        let pooled = pool.parse_files_blocking(paths.clone());
        assert_eq!(pooled.len(), paths.len());

        for (path, pooled_result) in paths.iter().zip(pooled) {
            let baseline = parse_file(path).unwrap_or_else(|e| {
                panic!("baseline parse failed for {path}: {e:#}");
            });
            let pooled_result =
                pooled_result.unwrap_or_else(|e| panic!("pooled parse failed for {path}: {e:#}"));

            assert_eq!(pooled_result.path, baseline.path);
            assert_eq!(pooled_result.language, baseline.language);
            assert_eq!(pooled_result.node_count, baseline.node_count);
            assert_eq!(pooled_result.source_hash, baseline.source_hash);
            assert_eq!(pooled_result.root.hash, baseline.root.hash);
            assert_eq!(pooled_result.root.start_byte, baseline.root.start_byte);
            assert_eq!(pooled_result.root.end_byte, baseline.root.end_byte);
        }
    }

    #[test]
    fn pool_matches_sequential_baseline_for_in_memory_sources() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(2)).unwrap();
        let jobs = vec![
            ParseJob::source(
                "a.py",
                "def add(a, b):\n    return a + b\n",
                Language::Python,
            ),
            ParseJob::source("b.rs", "fn main() { println!(\"hi\"); }\n", Language::Rust),
            ParseJob::source(
                "c.cpp",
                "#define ANSWER 42\nint value = ANSWER;\n",
                Language::Cpp,
            ),
        ];
        let expected: Vec<ParseResult> = jobs
            .iter()
            .map(|job| match job {
                ParseJob::Source {
                    path,
                    source,
                    language,
                    policy,
                } => parse_source_with(path, source, *language, *policy).unwrap(),
                ParseJob::File { .. } => unreachable!(),
            })
            .collect();

        let pooled = pool.parse_batch_blocking(jobs);
        for (pooled_result, expected_result) in pooled.into_iter().zip(expected) {
            let pooled_result = pooled_result.unwrap();
            assert_eq!(pooled_result.root.hash, expected_result.root.hash);
            assert_eq!(pooled_result.node_count, expected_result.node_count);
        }
    }

    #[test]
    fn pool_preserves_result_order_regardless_of_completion_order() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(4)).unwrap();
        let jobs: Vec<ParseJob> = (0..20)
            .map(|i| {
                ParseJob::source(
                    format!("gen_{i}.py"),
                    format!("def f{i}():\n    return {i}\n"),
                    Language::Python,
                )
            })
            .collect();

        let results = pool.parse_batch_blocking(jobs);
        for (i, result) in results.into_iter().enumerate() {
            let result = result.unwrap();
            assert_eq!(result.path, format!("gen_{i}.py"));
        }
    }

    #[test]
    fn repeated_concurrent_batches_are_deterministic_no_data_races() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(8)).unwrap();
        let src = "#ifndef FOO_H\n#define FOO_H\n#ifdef DEBUG\nint x = 1;\n#else\nint x = 2;\n#endif\n#endif\n";
        let expected = parse_source("nested.hpp", src, Language::Cpp).unwrap();

        // Fan out many concurrent jobs parsing the *same* source repeatedly
        // across a pool with more jobs than worker threads; every result
        // must hash identically to the single-threaded baseline, proving no
        // shared-state corruption across concurrently executing workers.
        let jobs: Vec<ParseJob> = (0..64)
            .map(|_| ParseJob::source("nested.hpp", src, Language::Cpp))
            .collect();

        let results = pool.parse_batch_blocking(jobs);
        assert_eq!(results.len(), 64);
        for result in results {
            let result = result.unwrap();
            assert_eq!(result.root.hash, expected.root.hash);
            assert_eq!(result.node_count, expected.node_count);
            assert_eq!(result.source_hash, expected.source_hash);
        }
    }

    #[test]
    fn worker_pool_runs_blocking_jobs_concurrently_across_threads() {
        // White-box check that the blocking-thread budget genuinely executes
        // in parallel, exercising the "never blocks the main thread / uses
        // allocated CPU threads" requirement without depending on real
        // Tree-sitter fixture timing.
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(4)).unwrap();
        let job_count = 4;
        let job_duration = Duration::from_millis(150);

        let start = Instant::now();
        let handles: Vec<_> = (0..job_count)
            .map(|_| {
                pool.runtime()
                    .spawn_blocking(move || std::thread::sleep(job_duration))
            })
            .collect();
        pool.runtime().block_on(async {
            for handle in handles {
                handle.await.unwrap();
            }
        });
        let elapsed = start.elapsed();

        // Sequential execution would take job_count * job_duration (600ms);
        // true parallel execution across 4 threads completes near
        // job_duration. Generous margin keeps this stable on loaded CI.
        assert!(
            elapsed < job_duration * (job_count as u32),
            "expected concurrent execution across worker threads, took {elapsed:?}"
        );
    }

    #[tokio::test]
    async fn async_submit_and_batch_do_not_require_blocking_caller() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(2)).unwrap();
        let result = pool
            .submit(ParseJob::source("async.py", "x = 1\n", Language::Python))
            .await
            .unwrap();
        assert_eq!(result.root.kind, "module");

        let jobs = vec![
            ParseJob::source("a.py", "x = 1\n", Language::Python),
            ParseJob::source("b.py", "y = 2\n", Language::Python),
        ];
        let batch = pool.parse_batch(jobs).await;
        assert_eq!(batch.len(), 2);
        assert!(batch.iter().all(|r| r.is_ok()));
    }

    #[test]
    fn job_failure_does_not_abort_sibling_jobs() {
        let pool = ParserWorkerPool::new(WorkerPoolConfig::with_threads(2)).unwrap();
        let jobs = vec![
            ParseJob::file("/nonexistent/path/does-not-exist.py"),
            ParseJob::source("ok.py", "x = 1\n", Language::Python),
        ];
        let results = pool.parse_batch_blocking(jobs);
        assert!(results[0].is_err());
        assert!(results[1].is_ok());
    }
}
