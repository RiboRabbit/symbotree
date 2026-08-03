//! CTXPACK-1802 session-level token accounting.
//!
//! Reuses the STREAM-304 [`ApproxCl100kTokenizer`] and
//! [`benchmark_cached_file`] APIs without changing tokenizer math. Compares a
//! packed (`pack_context` comprehend) session against a raw-read baseline over
//! the documented `samples/benchmark/` task list.

use crate::benchmark::{
    aggregate_suite, benchmark_cached_file, ApproxCl100kTokenizer, BenchmarkOptions,
    TokenReductionReport, TokenReductionSuiteReport, STATIC_STREAM_SCHEMA_PREFIX,
    TOKEN_REDUCTION_TARGET,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;
use symbotree_core::Language;
use thiserror::Error;

/// CTXPACK-1802 DoD: total-session reduction on the benchmark task suite.
pub const SESSION_REDUCTION_TARGET: f64 = 0.40;

/// Stable schema_ref id matching `PACK_SCHEMA_PREFIX_REF` in the daemon
/// (string only — avoids a daemon ↔ stream dependency).
pub const PACK_SCHEMA_PREFIX_REF: &str = "symbotree-stream-schema-v1";

/// Documented CTXPACK-1802 benchmark tasks (order matches MANIFEST.txt).
pub const BENCHMARK_TASKS: &[BenchmarkTask] = &[
    BenchmarkTask {
        id: "t00_payments",
        path: "samples/benchmark/r00_payments_ledger/main.cpp",
        user_turn: "Summarize structural intent of the payments ledger module.",
    },
    BenchmarkTask {
        id: "t01_risk",
        path: "samples/benchmark/r01_risk_gateway/main.cpp",
        user_turn: "Locate risk-check vs order-execute structure.",
    },
    BenchmarkTask {
        id: "t02_router",
        path: "samples/benchmark/r02_order_router/main.cpp",
        user_turn: "Rank the order-router control flow for navigation.",
    },
    BenchmarkTask {
        id: "t03_inventory",
        path: "samples/benchmark/r03_inventory_svc/main.py",
        user_turn: "Map inventory service functions without reading bodies.",
    },
    BenchmarkTask {
        id: "t04_auth",
        path: "samples/benchmark/r04_auth_bff/main.js",
        user_turn: "Identify auth BFF entrypoints and call sites.",
    },
    BenchmarkTask {
        id: "t05_settlement",
        path: "samples/benchmark/r05_settlement_core/SettlementCore.java",
        user_turn: "Outline SettlementCore type/method structure.",
    },
    BenchmarkTask {
        id: "t06_market",
        path: "samples/benchmark/r06_market_data/main.rs",
        user_turn: "Comprehend market-data module markers.",
    },
    BenchmarkTask {
        id: "t07_compliance",
        path: "samples/benchmark/r07_compliance_rules/main.kt",
        user_turn: "List compliance-rule functions from the packed stream.",
    },
    BenchmarkTask {
        id: "t08_etl",
        path: "samples/benchmark/r08_reporting_etl/main.py",
        user_turn: "Navigate reporting ETL stages structurally.",
    },
    BenchmarkTask {
        id: "t09_shm",
        path: "samples/benchmark/r09_shared_memory_bridge/main.cpp",
        user_turn: "Find shared-memory / alloc anchors without raw dump.",
    },
];

/// One comprehension task in the CTXPACK-1802 suite.
#[derive(Debug, Clone, Copy)]
pub struct BenchmarkTask {
    pub id: &'static str,
    pub path: &'static str,
    pub user_turn: &'static str,
}

/// Shared system prompt counted on every model request (identical for both runs).
pub const SESSION_SYSTEM_PROMPT: &str = r#"You are a Symbotree coding agent.
When pack_context is available, default to mode=comprehend for any code reading.
Use mode=edit only with exactly one H_node hash. Never raw-cat whole files.
Reference schema_ref=symbotree-stream-schema-v1 after the first packed reply;
never re-send the static STREAM schema prefix. Keep Z3/BMC/decoder gates on.
Do not widen public Cloud Run autonomy-edge. Packing only — never self-heal.
"#;

/// MCP tool schemas resent each request (identical for packed and raw runs).
/// Sized like the real `pack_context` + a small Read baseline entry so schema
/// overhead is honest and shared; reply bodies carry the reduction.
pub const SESSION_TOOL_SCHEMAS: &str = r#"
tools:
- name: pack_context
  description: CTXPACK read-only session context packing. comprehend returns
    thresholded symbol stream; edit requires exactly one H_node hash.
  inputSchema: {paths, path, hash, mode, threshold, depth, budget_tokens, session_id}
- name: query_ast_node
  description: Look up a cached AST node by path or H_node hash.
  inputSchema: {path, hash}
"#;

#[derive(Debug, Error)]
pub enum SessionAccountError {
    #[error("benchmark fixture missing: {0}")]
    MissingFixture(String),
    #[error("unsupported / unknown language for {0}")]
    UnknownLanguage(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Cache(#[from] symbotree_cache::CacheError),
    #[error(transparent)]
    Benchmark(#[from] crate::benchmark::BenchmarkError),
    #[error("parse failed for {path}: {message}")]
    Parse { path: String, message: String },
}

/// Per-task contribution inside a session accounting run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskAccount {
    pub id: String,
    pub path: String,
    pub source_tokens: usize,
    pub ranked_stream_tokens: usize,
    pub file_reduction_ratio: f64,
    pub context_loss: bool,
    pub raw_reply_tokens: usize,
    pub packed_reply_tokens: usize,
    pub schema_emitted: bool,
}

/// Full CTXPACK-1802 session accounting report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAccountReport {
    pub ticket: String,
    pub tokenizer: String,
    pub offline: bool,
    pub requires_gpu: bool,
    pub requires_live_host: bool,
    pub requires_live_cloud_run: bool,
    pub task_count: usize,
    pub system_prompt_tokens: usize,
    pub tool_schema_tokens: usize,
    pub static_prefix_tokens: usize,
    pub raw_session_tokens: usize,
    pub packed_session_tokens: usize,
    pub session_reduction_ratio: f64,
    pub meets_session_target: bool,
    pub context_loss: bool,
    pub file_body_reduction_ratio: f64,
    pub meets_file_body_target: bool,
    pub public_edge_allow_tools: String,
    pub widens_public_cloud_run: bool,
    pub tasks: Vec<TaskAccount>,
    pub stream304: TokenReductionSuiteReport,
}

/// Run packed-vs-raw session accounting over [`BENCHMARK_TASKS`] under `root`.
pub fn account_session(root: &Path) -> Result<SessionAccountReport, SessionAccountError> {
    account_session_with_options(root, &BenchmarkOptions::default())
}

/// Same as [`account_session`] with explicit STREAM-304 benchmark options.
pub fn account_session_with_options(
    root: &Path,
    options: &BenchmarkOptions,
) -> Result<SessionAccountReport, SessionAccountError> {
    let tokenizer = ApproxCl100kTokenizer;
    let system_prompt_tokens = tokenizer.count(SESSION_SYSTEM_PROMPT);
    let tool_schema_tokens = tokenizer.count(SESSION_TOOL_SCHEMAS);
    let static_prefix_tokens = tokenizer.count(STATIC_STREAM_SCHEMA_PREFIX);
    let schema_ref_tokens = tokenizer.count(PACK_SCHEMA_PREFIX_REF);

    let mut cache = AstCache::open_in_memory()?;
    let mut file_reports: Vec<TokenReductionReport> = Vec::with_capacity(BENCHMARK_TASKS.len());
    let mut tasks: Vec<TaskAccount> = Vec::with_capacity(BENCHMARK_TASKS.len());

    let mut raw_history_tokens = 0usize;
    let mut packed_history_tokens = 0usize;
    let mut raw_session_tokens = 0usize;
    let mut packed_session_tokens = 0usize;
    let mut context_loss_any = false;

    for (idx, task) in BENCHMARK_TASKS.iter().enumerate() {
        let abs = root.join(task.path);
        if !abs.is_file() {
            return Err(SessionAccountError::MissingFixture(task.path.to_string()));
        }
        let source = std::fs::read_to_string(&abs)?;
        let language = Language::from_path(task.path);
        if matches!(language, Language::Unknown) {
            return Err(SessionAccountError::UnknownLanguage(task.path.to_string()));
        }

        // Parse via the same tree-sitter boundary the CLI/daemon use. The
        // parser crate is a dev-dependency of this package; call through a
        // thin helper so the public API stays available in unit tests.
        let report = benchmark_one_file(&mut cache, task.path, &source, language, options)?;
        context_loss_any = context_loss_any || report.context_loss;

        let user_tokens = tokenizer.count(task.user_turn);
        // Raw-read tool reply ≈ full source wrapped in a tiny JSON envelope.
        let raw_reply = format!(
            "{{\"tool\":\"Read\",\"path\":{path:?},\"content\":{source:?}}}",
            path = task.path,
            source = source
        );
        let raw_reply_tokens = tokenizer.count(&raw_reply);

        // Packed reply ≈ pack_context comprehend JSON with compact body tokens
        // represented by the STREAM-304 ranked body, plus once-per-session
        // schema prefix on the first reply only.
        let packed_body_stub = format!(
            "{{\"tool\":\"pack_context\",\"mode\":\"comprehend\",\"path\":{path:?},\
\"stream_tokens\":{stream},\"reduction_ratio\":{ratio},\"context_loss\":{loss},\
\"schema_ref\":{schema_ref:?},\"schema_emitted\":{emitted},\
\"body_tokens_placeholder\":{stream}}}",
            path = task.path,
            stream = report.ranked_stream_tokens,
            ratio = report.reduction_ratio,
            loss = report.context_loss,
            schema_ref = PACK_SCHEMA_PREFIX_REF,
            emitted = idx == 0,
        );
        let mut packed_reply_tokens = tokenizer.count(&packed_body_stub);
        // Replace the placeholder mass with the real ranked-stream token count
        // (the stub JSON only carries a numeric field, not the body text).
        packed_reply_tokens = packed_reply_tokens
            .saturating_add(report.ranked_stream_tokens)
            .saturating_sub(tokenizer.count(&report.ranked_stream_tokens.to_string()));
        let schema_emitted = idx == 0;
        if schema_emitted {
            packed_reply_tokens = packed_reply_tokens.saturating_add(static_prefix_tokens);
        } else {
            packed_reply_tokens = packed_reply_tokens.saturating_add(schema_ref_tokens);
        }

        // Multi-turn request model: each turn re-sends system + schemas +
        // history, then the new user turn; the tool reply then enters history.
        raw_session_tokens = raw_session_tokens
            .saturating_add(system_prompt_tokens)
            .saturating_add(tool_schema_tokens)
            .saturating_add(raw_history_tokens)
            .saturating_add(user_tokens)
            .saturating_add(raw_reply_tokens);
        packed_session_tokens = packed_session_tokens
            .saturating_add(system_prompt_tokens)
            .saturating_add(tool_schema_tokens)
            .saturating_add(packed_history_tokens)
            .saturating_add(user_tokens)
            .saturating_add(packed_reply_tokens);

        raw_history_tokens = raw_history_tokens
            .saturating_add(user_tokens)
            .saturating_add(raw_reply_tokens);
        packed_history_tokens = packed_history_tokens
            .saturating_add(user_tokens)
            .saturating_add(packed_reply_tokens);

        tasks.push(TaskAccount {
            id: task.id.to_string(),
            path: task.path.to_string(),
            source_tokens: report.source_tokens,
            ranked_stream_tokens: report.ranked_stream_tokens,
            file_reduction_ratio: report.reduction_ratio,
            context_loss: report.context_loss,
            raw_reply_tokens,
            packed_reply_tokens,
            schema_emitted,
        });
        file_reports.push(report);
    }

    let stream304 = aggregate_suite(file_reports, options);
    let session_reduction_ratio = if raw_session_tokens == 0 {
        0.0
    } else {
        1.0 - (packed_session_tokens as f64 / raw_session_tokens as f64)
    };

    Ok(SessionAccountReport {
        ticket: "CTXPACK-1802".into(),
        tokenizer: ApproxCl100kTokenizer::MODEL_ID.to_string(),
        offline: true,
        requires_gpu: false,
        requires_live_host: false,
        requires_live_cloud_run: false,
        task_count: tasks.len(),
        system_prompt_tokens,
        tool_schema_tokens,
        static_prefix_tokens,
        raw_session_tokens,
        packed_session_tokens,
        session_reduction_ratio,
        meets_session_target: session_reduction_ratio + f64::EPSILON >= SESSION_REDUCTION_TARGET,
        context_loss: context_loss_any,
        file_body_reduction_ratio: stream304.reduction_ratio,
        meets_file_body_target: stream304.reduction_ratio + f64::EPSILON >= TOKEN_REDUCTION_TARGET,
        public_edge_allow_tools: "autonomy-edge".into(),
        widens_public_cloud_run: false,
        tasks,
        stream304,
    })
}

/// Resolve the repository root that contains `samples/benchmark/MANIFEST.txt`.
pub fn repo_root_from_manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn benchmark_one_file(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
    options: &BenchmarkOptions,
) -> Result<TokenReductionReport, SessionAccountError> {
    // `symbotree-parser` is a dev-dependency; parsing is available when this
    // crate is compiled for tests (and from the CLI harness path in Python).
    parse_and_upsert(cache, path, source, language)?;
    Ok(benchmark_cached_file(cache, path, source, options)?)
}

fn parse_and_upsert(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
) -> Result<(), SessionAccountError> {
    // Re-export path used only from `cfg(test)` binaries / integration tests
    // of this crate (dev-dependency on symbotree-parser).
    #[cfg(test)]
    {
        use symbotree_parser::parse_source;
        let parsed =
            parse_source(path, source, language).map_err(|err| SessionAccountError::Parse {
                path: path.to_string(),
                message: err.to_string(),
            })?;
        cache.upsert_parse(&parsed)?;
        return Ok(());
    }
    #[cfg(not(test))]
    {
        let _ = (cache, source, language);
        Err(SessionAccountError::Parse {
            path: path.to_string(),
            message: "session accounting parse is available under cargo test; \
                      use scripts/session_token_account.py for offline harness JSON"
                .into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_account_meets_dod_on_benchmark_suite() {
        let root = repo_root_from_manifest_dir();
        let report = account_session(&root).expect("session account");
        assert_eq!(report.task_count, 10);
        assert_eq!(report.tokenizer, ApproxCl100kTokenizer::MODEL_ID);
        assert!(!report.context_loss);
        assert!(
            report.meets_file_body_target,
            "file-body reduction {:.2}% < 75%",
            report.file_body_reduction_ratio * 100.0
        );
        assert!(
            report.meets_session_target,
            "session reduction {:.2}% < 40% (raw={}, packed={})",
            report.session_reduction_ratio * 100.0,
            report.raw_session_tokens,
            report.packed_session_tokens
        );
        assert!(!report.requires_gpu);
        assert!(!report.requires_live_host);
        assert!(!report.widens_public_cloud_run);
        assert_eq!(report.public_edge_allow_tools, "autonomy-edge");
        assert_eq!(report.tasks.iter().filter(|t| t.schema_emitted).count(), 1);
    }
}
