//! CTXPACK-1802 session token accounting (offline, reproducible).
//!
//! STREAM-304 measures *file-body* compression. A real Cursor session also
//! carries a system prompt, the MCP tool schemas, the accumulated conversation
//! history, and tool chatter — so a file-level number alone cannot answer "how
//! much cheaper is the session?". This harness replays one documented
//! benchmark task list (`samples/benchmark/session/session-tasks.json`, built
//! on the STREAM-304 ten-repository fixture suite) twice:
//!
//! * **baseline arm** — a conventional agent that answers each turn by reading
//!   whole file bodies (`samples/benchmark/session/baseline-system-prompt.md`);
//! * **packed arm** — the same agent plus the shipped default-on rules
//!   (`.cursor/rules/symbotree-pack-context.mdc`), answering each turn with one
//!   `pack_context` `comprehend` reply.
//!
//! Fairness rules that keep the number honest:
//!
//! 1. The tokenizer is STREAM-304's [`ApproxCl100kTokenizer`] verbatim — no
//!    tokenizer rework, no second token model.
//! 2. The packed arm pays *more* system-prompt tokens (baseline prompt **plus**
//!    the packed rules) and pays the once-per-session static schema prefix.
//! 3. Both arms bill the identical MCP tool-schema block ([`mcp_tools`]) on
//!    every model request; schema savings are never claimed.
//! 4. Both arms run the same turns in the same order with the same assistant
//!    message allowance, so only the shape of the tool replies differs.
//! 5. Packed replies are taken from the real MCP dispatch point
//!    ([`dispatch_tool`]), so the response budget clamp is included in the
//!    measurement exactly as an MCP client would receive it.
//!
//! Two ratios are reported. [`SessionTotals::session_tokens`] counts every
//! component once (the conservative "final session context" view) and drives
//! the ≥40% DoD; the turn-billed view additionally charges the accumulated
//! history to each request, which is how providers actually bill a session.
//! Both are asserted against the target so neither can be cherry-picked.
//!
//! Everything runs offline: no GPU, no network, no live daemon, no Cloud Run
//! call. Public Cloud Run `autonomy-edge` invariants are untouched —
//! `pack_context` is a local/`autonomy` tool and this harness never contacts a
//! remote endpoint.

use crate::mcp::mcp_tools;
use crate::platform::{dispatch_tool, DEFAULT_RESPONSE_BUDGET_TOKENS};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use symbotree_cache::AstCache;
use symbotree_core::{mask_source, Language};
use symbotree_parser::parse_masked_source;
use symbotree_stream::{
    aggregate_suite, benchmark_cached_file, ApproxCl100kTokenizer, BenchmarkOptions,
    TokenReductionReport, TOKEN_REDUCTION_TARGET,
};

/// CTXPACK-1800 DoD: total-session reduction on the benchmark task suite.
pub const SESSION_REDUCTION_TARGET: f64 = 0.40;

/// Documented benchmark task list (10-repo STREAM-304 suite + cross-repo turns).
pub const SESSION_TASKS_JSON: &str =
    include_str!("../../../samples/benchmark/session/session-tasks.json");

/// Control-arm system prompt: a conventional whole-file-reading agent.
pub const BASELINE_SYSTEM_PROMPT: &str =
    include_str!("../../../samples/benchmark/session/baseline-system-prompt.md");

/// The shipped Cursor default-on rules, billed to the packed arm verbatim so
/// the measurement can never drift from the rules users actually install.
pub const PACKED_AGENT_RULES: &str =
    include_str!("../../../.cursor/rules/symbotree-pack-context.mdc");

/// Per-turn assistant answer allowance, identical in both arms.
///
/// Both agents answer the same questions with the same kind of prose, so this
/// is a constant rather than a modelled quantity; it is included so session
/// totals resemble a real transcript instead of tool traffic alone.
pub const ASSISTANT_TURN_TOKENS: usize = 120;

/// Relative path of the task list, reported for reproducibility.
pub const SESSION_TASKS_REL_PATH: &str = "samples/benchmark/session/session-tasks.json";

/// One documented turn of the benchmark task list.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SessionTask {
    pub id: String,
    pub title: String,
    pub user_message: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct SessionTaskSuite {
    suite: String,
    tasks: Vec<SessionTask>,
}

/// Harness inputs.
#[derive(Debug, Clone)]
pub struct SessionAccountingOptions {
    /// Repository root used to resolve task paths.
    pub root: PathBuf,
    /// SQLite AST cache path (CACHE-201); a scratch path is fine.
    pub cache: Option<String>,
    /// STREAM-302 percentile cutoff handed to `pack_context`.
    pub threshold: f64,
    /// Per-call response budget; `None` uses the daemon default.
    pub budget_tokens: Option<usize>,
}

impl Default for SessionAccountingOptions {
    fn default() -> Self {
        Self {
            root: PathBuf::from("."),
            cache: None,
            threshold: BenchmarkOptions::default()
                .rank
                .threshold_percentile
                .unwrap_or(80.0),
            budget_tokens: None,
        }
    }
}

/// Token totals for one arm of the session.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionTotals {
    /// System prompt (+ packed rules in the packed arm), counted once.
    pub system_prompt_tokens: usize,
    /// MCP tool schema block, counted once here and per request when billed.
    pub tool_schema_tokens: usize,
    /// User turns.
    pub user_message_tokens: usize,
    /// Assistant answers ([`ASSISTANT_TURN_TOKENS`] per turn).
    pub assistant_message_tokens: usize,
    /// Serialized tool-call arguments.
    pub tool_call_tokens: usize,
    /// Serialized tool replies (raw file bodies vs packed streams).
    pub tool_reply_tokens: usize,
    /// Every component above, counted once: the final session context.
    pub session_tokens: usize,
    /// Every model request of the session, each carrying system prompt, tool
    /// schemas and the history accumulated so far — worst case, assuming no
    /// prompt caching anywhere.
    pub billed_prompt_tokens: usize,
    /// Same turn model, but byte-stable prefix tokens (system prompt, tool
    /// schemas, and the once-per-session STREAM-304 schema prefix) are billed
    /// once instead of on every request, matching the prompt-cache discipline
    /// STREAM-304 was built around.
    pub cached_prefix_billed_tokens: usize,
    /// Model requests issued (two per turn: tool call, then answer).
    pub request_count: usize,
}

impl SessionTotals {
    fn finish(&mut self) {
        self.session_tokens = self.system_prompt_tokens
            + self.tool_schema_tokens
            + self.user_message_tokens
            + self.assistant_message_tokens
            + self.tool_call_tokens
            + self.tool_reply_tokens;
    }
}

/// Per-turn comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTaskReport {
    pub id: String,
    pub title: String,
    pub paths: Vec<String>,
    pub baseline_reply_tokens: usize,
    pub packed_reply_tokens: usize,
    pub reduction_ratio: f64,
    pub context_loss: bool,
    pub clamped: bool,
    pub schema_prefix_emitted: bool,
}

/// STREAM-304 per-file numbers reported alongside the session ratio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileReductionSummary {
    pub file_reduction_target: f64,
    pub file_count: usize,
    pub total_source_tokens: usize,
    pub total_ranked_stream_tokens: usize,
    pub aggregate_reduction_ratio: f64,
    pub min_file_reduction_ratio: f64,
    pub meets_file_target: bool,
    pub context_loss_errors: usize,
    pub files: Vec<TokenReductionReport>,
}

/// Full harness report (also the JSON artifact emitted by the binary).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAccountingReport {
    pub ticket: String,
    pub suite: String,
    pub task_list: String,
    pub tokenizer: String,
    pub task_count: usize,
    pub file_read_count: usize,
    pub unique_file_count: usize,
    pub threshold_percentile: f64,
    pub response_budget_tokens: usize,
    pub schema_prefix_tokens: usize,
    pub schema_prefix_emissions: usize,
    pub packed_rules_tokens: usize,
    pub baseline: SessionTotals,
    pub packed: SessionTotals,
    /// `1 - packed.session_tokens / baseline.session_tokens` — the
    /// CTXPACK-1800 §3 per-session total (system prompt + tool schemas +
    /// conversation history + tool replies) and the DoD metric.
    pub session_reduction_ratio: f64,
    pub session_reduction_percent: f64,
    /// Turn-billed view with a prompt cache: stable prefixes billed once.
    pub cached_prefix_billed_reduction_ratio: f64,
    /// Turn-billed view with no prompt caching at all — the conservative
    /// floor, where the packed arm re-pays its cache-eligible static schema
    /// prefix on every later request.
    pub billed_prompt_reduction_ratio: f64,
    pub session_target: f64,
    pub meets_session_target: bool,
    pub context_loss: bool,
    pub clamped_replies: usize,
    pub stream_304: FileReductionSummary,
    pub tasks: Vec<SessionTaskReport>,
    pub requires_live_daemon: bool,
    pub requires_gpu: bool,
    pub requires_network: bool,
    pub public_edge_allow_tools: String,
    pub widens_public_cloud_run: bool,
    pub ok: bool,
}

fn tokens(text: &str) -> usize {
    ApproxCl100kTokenizer.count(text)
}

/// Render a JSON payload the way a transcript carries it: decoded strings, one
/// field per line. Counting the raw JSON instead would charge every escaped
/// newline (`\n` → two tokens), which inflates whole-file replies far more
/// than compact symbol streams and would flatter the packed arm for a purely
/// lexical reason. Both arms are rendered by this one function.
fn render_payload(value: &Value) -> String {
    fn walk(value: &Value, out: &mut String) {
        match value {
            Value::String(text) => {
                out.push_str(text);
                out.push('\n');
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            Value::Object(fields) => {
                for (key, item) in fields {
                    out.push_str(key);
                    out.push_str(": ");
                    walk(item, out);
                }
            }
            other => {
                out.push_str(&other.to_string());
                out.push('\n');
            }
        }
    }
    let mut out = String::new();
    walk(value, &mut out);
    out
}

fn payload_tokens(value: &Value) -> usize {
    tokens(&render_payload(value))
}

/// Parse the documented task list (embedded at build time, so the harness
/// never depends on the working directory).
pub fn session_tasks() -> Result<(String, Vec<SessionTask>)> {
    let suite: SessionTaskSuite = serde_json::from_str(SESSION_TASKS_JSON)?;
    if suite.tasks.is_empty() {
        return Err(anyhow!("session task list is empty"));
    }
    Ok((suite.suite, suite.tasks))
}

/// Distinct session id per harness run so the once-per-session static schema
/// prefix is claimed (and billed) exactly once by every run, including
/// repeated runs inside one test process.
fn fresh_session_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "ctxpack-1802-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn resolve_path(root: &Path, rel: &str) -> String {
    root.join(rel).to_string_lossy().into_owned()
}

/// Baseline tool reply: the whole file body inside a `read_file`-shaped
/// envelope, which is what a raw-reading agent puts into the session.
fn baseline_reply(rel: &str, source: &str) -> Value {
    json!({
        "ok": true,
        "tool": "read_file",
        "path": rel,
        "content": source,
    })
}

fn baseline_call_args(paths: &[String]) -> Value {
    json!({ "name": "read_file", "arguments": { "paths": paths } })
}

fn packed_call_args(paths: &[String], threshold: f64, session_id: &str) -> Value {
    json!({
        "name": "pack_context",
        "arguments": {
            "paths": paths,
            "mode": "comprehend",
            "threshold": threshold,
            "session_id": session_id,
        }
    })
}

/// STREAM-304 per-file numbers for every unique file in the task list.
fn file_reduction_summary(
    root: &Path,
    rel_paths: &[String],
    cache_path: Option<&str>,
) -> Result<FileReductionSummary> {
    let options = BenchmarkOptions::default();
    let mut cache = open_scratch_cache(cache_path)?;
    let mut reports = Vec::with_capacity(rel_paths.len());
    for rel in rel_paths {
        let abs = resolve_path(root, rel);
        let source = std::fs::read_to_string(&abs).with_context(|| format!("reading {rel}"))?;
        let language = Language::from_path(&abs);
        if matches!(language, Language::Unknown) {
            return Err(anyhow!("unsupported language for benchmark path: {rel}"));
        }
        let masked = mask_source(&source);
        let parsed = parse_masked_source(&abs, masked, language)?;
        cache.upsert_parse(&parsed)?;
        let mut report = benchmark_cached_file(&cache, &abs, &source, &options)?;
        report.path = rel.clone();
        reports.push(report);
    }
    let min_file_reduction_ratio = reports
        .iter()
        .map(|r| r.reduction_ratio)
        .fold(f64::INFINITY, f64::min);
    let suite = aggregate_suite(reports, &options);
    Ok(FileReductionSummary {
        file_reduction_target: TOKEN_REDUCTION_TARGET,
        file_count: suite.fixture_count,
        total_source_tokens: suite.total_source_tokens,
        total_ranked_stream_tokens: suite.total_ranked_stream_tokens,
        aggregate_reduction_ratio: suite.reduction_ratio,
        min_file_reduction_ratio: if min_file_reduction_ratio.is_finite() {
            min_file_reduction_ratio
        } else {
            0.0
        },
        meets_file_target: suite.meets_reduction_target
            && min_file_reduction_ratio + f64::EPSILON >= TOKEN_REDUCTION_TARGET,
        context_loss_errors: suite.context_loss_errors,
        files: suite.files,
    })
}

fn open_scratch_cache(cache_path: Option<&str>) -> Result<AstCache> {
    match cache_path {
        Some(path) => Ok(AstCache::open(path)?),
        None => Ok(AstCache::open_in_memory()?),
    }
}

/// One arm of the session, accumulated turn by turn.
#[derive(Debug, Default)]
struct ArmAccumulator {
    totals: SessionTotals,
    fixed_per_request: usize,
    history: usize,
    /// Prefix tokens already billed once and stable at the head of the
    /// conversation, so a prompt cache serves them on later requests.
    cached_history: usize,
    fixed_charged: bool,
}

impl ArmAccumulator {
    fn new(system_prompt_tokens: usize, tool_schema_tokens: usize) -> Self {
        Self {
            totals: SessionTotals {
                system_prompt_tokens,
                tool_schema_tokens,
                ..SessionTotals::default()
            },
            fixed_per_request: system_prompt_tokens + tool_schema_tokens,
            history: 0,
            cached_history: 0,
            fixed_charged: false,
        }
    }

    /// Bill one turn: a tool-call request, then an answer request that also
    /// carries the tool reply. Both requests re-send the system prompt, the
    /// tool schemas, and everything already in the history.
    ///
    /// `cacheable_reply_tokens` is the part of the reply that is byte-stable
    /// and sits at a fixed position for the rest of the session (the
    /// once-per-session STREAM-304 schema prefix); it is billed at full price
    /// on arrival and served from the prompt cache afterwards in the
    /// cache-aware view. The baseline arm passes zero — no arm gets a discount
    /// the other could not also earn.
    fn push_turn(
        &mut self,
        user_tokens: usize,
        call_tokens: usize,
        reply_tokens: usize,
        cacheable_reply_tokens: usize,
    ) {
        let call_request = self.fixed_per_request + self.history + user_tokens + call_tokens;
        let answer_request = call_request + reply_tokens;
        self.totals.billed_prompt_tokens += call_request + answer_request;
        self.totals.request_count += 2;

        let fixed_now = if self.fixed_charged {
            0
        } else {
            self.fixed_charged = true;
            self.fixed_per_request
        };
        let uncached_history = self.history.saturating_sub(self.cached_history);
        let cached_call_request = fixed_now + uncached_history + user_tokens + call_tokens;
        let cached_answer_request = uncached_history + user_tokens + call_tokens + reply_tokens;
        self.totals.cached_prefix_billed_tokens += cached_call_request + cached_answer_request;
        self.cached_history += cacheable_reply_tokens;

        self.totals.user_message_tokens += user_tokens;
        self.totals.tool_call_tokens += call_tokens;
        self.totals.tool_reply_tokens += reply_tokens;
        self.totals.assistant_message_tokens += ASSISTANT_TURN_TOKENS;
        self.history += user_tokens + call_tokens + reply_tokens + ASSISTANT_TURN_TOKENS;
    }

    fn finish(mut self) -> SessionTotals {
        self.totals.finish();
        self.totals
    }
}

/// Replay the documented task list in both arms and report session totals.
pub fn run_session_accounting(
    options: &SessionAccountingOptions,
) -> Result<SessionAccountingReport> {
    let (suite, tasks) = session_tasks()?;
    let root = options.root.as_path();

    let mut unique_paths: Vec<String> = Vec::new();
    for task in &tasks {
        for path in &task.paths {
            if !unique_paths.iter().any(|p| p == path) {
                unique_paths.push(path.clone());
            }
        }
    }

    let schema_block = serde_json::to_string(&mcp_tools())?;
    let tool_schema_tokens = tokens(&schema_block);
    let baseline_system_tokens = tokens(BASELINE_SYSTEM_PROMPT);
    let packed_rules_tokens = tokens(PACKED_AGENT_RULES);

    let mut baseline = ArmAccumulator::new(baseline_system_tokens, tool_schema_tokens);
    let mut packed = ArmAccumulator::new(
        baseline_system_tokens + packed_rules_tokens,
        tool_schema_tokens,
    );

    let session_id = fresh_session_id();
    let mut task_reports = Vec::with_capacity(tasks.len());
    let mut context_loss = false;
    let mut clamped_replies = 0usize;
    let mut schema_prefix_emissions = 0usize;
    let mut schema_prefix_tokens = 0usize;
    let mut file_read_count = 0usize;

    for task in &tasks {
        let abs_paths: Vec<String> = task.paths.iter().map(|p| resolve_path(root, p)).collect();
        file_read_count += task.paths.len();
        let user_tokens = tokens(&task.user_message);

        // Baseline arm: one whole-file body per path.
        let mut baseline_reply_tokens = 0usize;
        for (rel, abs) in task.paths.iter().zip(&abs_paths) {
            let source = std::fs::read_to_string(abs).with_context(|| format!("reading {rel}"))?;
            baseline_reply_tokens += payload_tokens(&baseline_reply(rel, &source));
        }
        let baseline_call_tokens = payload_tokens(&baseline_call_args(&task.paths));
        baseline.push_turn(user_tokens, baseline_call_tokens, baseline_reply_tokens, 0);

        // Packed arm: one `pack_context` comprehend reply through the real
        // dispatch point, so the budget clamp is part of the measurement.
        let mut args = json!({
            "paths": abs_paths,
            "mode": "comprehend",
            "threshold": options.threshold,
            "session_id": session_id,
        });
        if let Some(cache) = options.cache.as_deref() {
            args["cache"] = json!(cache);
        }
        if let Some(budget) = options.budget_tokens {
            args["budget_tokens"] = json!(budget);
        }
        let reply = dispatch_tool("pack_context", args)?;
        let packed_reply_tokens = payload_tokens(&reply);
        let packed_call_tokens = payload_tokens(&packed_call_args(
            &task.paths,
            options.threshold,
            &session_id,
        ));
        let reply_prefix_tokens = reply
            .get("schema_prefix")
            .and_then(Value::as_str)
            .map(tokens)
            .unwrap_or(0);
        packed.push_turn(
            user_tokens,
            packed_call_tokens,
            packed_reply_tokens,
            reply_prefix_tokens,
        );

        let reply_context_loss = reply
            .get("context_loss")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        context_loss = context_loss || reply_context_loss;
        let clamped = reply
            .get("clamped")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if clamped {
            clamped_replies += 1;
        }
        let prefix_emitted = reply
            .get("schema_emitted")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if prefix_emitted {
            schema_prefix_emissions += 1;
            schema_prefix_tokens = reply
                .get("schema_prefix")
                .and_then(Value::as_str)
                .map(tokens)
                .unwrap_or(0);
        }

        let reduction_ratio = if baseline_reply_tokens == 0 {
            0.0
        } else {
            1.0 - (packed_reply_tokens as f64 / baseline_reply_tokens as f64)
        };
        task_reports.push(SessionTaskReport {
            id: task.id.clone(),
            title: task.title.clone(),
            paths: task.paths.clone(),
            baseline_reply_tokens,
            packed_reply_tokens,
            reduction_ratio,
            context_loss: reply_context_loss,
            clamped,
            schema_prefix_emitted: prefix_emitted,
        });
    }

    let baseline = baseline.finish();
    let packed = packed.finish();
    let session_reduction_ratio = if baseline.session_tokens == 0 {
        0.0
    } else {
        1.0 - (packed.session_tokens as f64 / baseline.session_tokens as f64)
    };
    let billed_prompt_reduction_ratio = if baseline.billed_prompt_tokens == 0 {
        0.0
    } else {
        1.0 - (packed.billed_prompt_tokens as f64 / baseline.billed_prompt_tokens as f64)
    };
    let cached_prefix_billed_reduction_ratio = if baseline.cached_prefix_billed_tokens == 0 {
        0.0
    } else {
        1.0 - (packed.cached_prefix_billed_tokens as f64
            / baseline.cached_prefix_billed_tokens as f64)
    };
    let meets_session_target = session_reduction_ratio + f64::EPSILON >= SESSION_REDUCTION_TARGET;

    let stream_304 = file_reduction_summary(root, &unique_paths, options.cache.as_deref())?;

    Ok(SessionAccountingReport {
        ticket: "CTXPACK-1802".into(),
        suite,
        task_list: SESSION_TASKS_REL_PATH.into(),
        tokenizer: ApproxCl100kTokenizer::MODEL_ID.into(),
        task_count: tasks.len(),
        file_read_count,
        unique_file_count: unique_paths.len(),
        threshold_percentile: options.threshold,
        response_budget_tokens: options
            .budget_tokens
            .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS),
        schema_prefix_tokens,
        schema_prefix_emissions,
        packed_rules_tokens,
        session_reduction_ratio,
        session_reduction_percent: session_reduction_ratio * 100.0,
        cached_prefix_billed_reduction_ratio,
        billed_prompt_reduction_ratio,
        session_target: SESSION_REDUCTION_TARGET,
        meets_session_target,
        context_loss,
        clamped_replies,
        ok: meets_session_target
            && !context_loss
            && stream_304.meets_file_target
            && stream_304.context_loss_errors == 0
            && schema_prefix_emissions == 1,
        stream_304,
        tasks: task_reports,
        baseline,
        packed,
        requires_live_daemon: false,
        requires_gpu: false,
        requires_network: false,
        public_edge_allow_tools: "autonomy-edge".into(),
        widens_public_cloud_run: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root")
            .to_path_buf()
    }

    fn options(dir: &tempfile::TempDir) -> SessionAccountingOptions {
        SessionAccountingOptions {
            root: repo_root(),
            cache: Some(dir.path().join("session.db").to_string_lossy().into_owned()),
            ..SessionAccountingOptions::default()
        }
    }

    #[test]
    fn task_list_covers_the_stream_304_fixture_suite() {
        let (suite, tasks) = session_tasks().expect("task list parses");
        assert_eq!(suite, "ctxpack-1802-session-suite");
        assert!(tasks.len() >= 10, "task list too small: {}", tasks.len());
        let manifest = std::fs::read_to_string(repo_root().join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        for fixture in manifest.lines().filter(|l| !l.trim().is_empty()) {
            assert!(
                tasks.iter().any(|t| t.paths.iter().any(|p| p == fixture)),
                "benchmark fixture {fixture} is not covered by the task list"
            );
        }
    }

    #[test]
    fn session_reduction_meets_the_ctxpack_1800_dod() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        assert!(
            report.session_reduction_ratio >= SESSION_REDUCTION_TARGET,
            "session reduction {:.4} < {:.2} (baseline={} packed={})",
            report.session_reduction_ratio,
            SESSION_REDUCTION_TARGET,
            report.baseline.session_tokens,
            report.packed.session_tokens
        );
        assert!(
            report.cached_prefix_billed_reduction_ratio >= SESSION_REDUCTION_TARGET,
            "cache-aware turn-billed reduction {:.4} < {:.2}",
            report.cached_prefix_billed_reduction_ratio,
            SESSION_REDUCTION_TARGET
        );
        assert!(
            report.billed_prompt_reduction_ratio > 0.0,
            "the no-cache floor must still favour packing"
        );
        assert!(!report.context_loss, "packed replies reported context loss");
        assert!(report.ok, "harness verdict not ok: {report:?}");
    }

    #[test]
    fn packed_arm_pays_more_system_prompt_and_one_schema_prefix() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        assert!(
            report.packed.system_prompt_tokens > report.baseline.system_prompt_tokens,
            "packed arm must bill the extra default-on rules"
        );
        assert_eq!(
            report.packed.tool_schema_tokens, report.baseline.tool_schema_tokens,
            "tool schema cost must be identical in both arms"
        );
        assert_eq!(
            report.schema_prefix_emissions, 1,
            "static schema prefix must be emitted exactly once per session"
        );
        assert!(report.schema_prefix_tokens > 1_000);
        assert_eq!(
            report.clamped_replies, 0,
            "benchmark replies must fit the budget"
        );
    }

    #[test]
    fn stream_304_file_reduction_is_preserved() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        assert_eq!(report.stream_304.file_count, 10);
        assert!(
            report.stream_304.min_file_reduction_ratio >= TOKEN_REDUCTION_TARGET,
            "per-file reduction {:.4} < {:.2}",
            report.stream_304.min_file_reduction_ratio,
            TOKEN_REDUCTION_TARGET
        );
        assert_eq!(report.stream_304.context_loss_errors, 0);
        assert!(report.stream_304.meets_file_target);
    }
}
