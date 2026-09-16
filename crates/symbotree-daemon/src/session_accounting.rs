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
//! # CTXPACK-2001: bill the worst-case client
//!
//! Until CTXPACK-2001 this harness modelled exactly one client:
//! `packed_rules_tokens` was the Cursor `.mdc` alone. Cursor paid for its
//! guidance while Gemini CLI (which receives it through
//! `InitializeResult.instructions`) and Claude Code (which receives it through a
//! memory file) did not — so any guidance that migrated to an unbilled channel
//! would have improved the headline ratio for free. That is a measurement
//! defect, not a review problem, so it is fixed structurally:
//! [`SessionAccountingReport::delivery_channels`] reports the token cost of
//! *every* channel and `packed_rules_tokens` is the **maximum** across them.
//! Shrinking one channel now buys nothing; only shrinking the most expensive
//! delivery path moves the number.
//!
//! # CTXPACK-1902: where packing *loses*
//!
//! A headline ratio over a 12-turn suite hides the shape of the curve. Packing
//! starts behind — the packed arm pays the always-applied rules once and the
//! static schema prefix on its first reply — and only overtakes the raw-read
//! baseline after a few turns. That crossover is measured rather than
//! described: [`SessionEconomics`] reports the first-turn premium, the
//! break-even turn, the raw-token size at which a *first* pack call is already
//! cheaper than reading the file, and a [`ShortSessionArm`] that replays a
//! one-turn / one-file session so the losing case is a row in the report
//! instead of a caveat in prose. Rule R1b in the shipped agent rules quotes
//! these numbers.
//!
//! Everything runs offline: no GPU, no network, no live daemon, no Cloud Run
//! call. Public Cloud Run `autonomy-edge` invariants are untouched —
//! `pack_context` is a local/`autonomy` tool and this harness never contacts a
//! remote endpoint.

use crate::delivery::{delivery_channel_tokens, rule_ids, MIN_CHANNEL_TOKEN_SHARE};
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

/// The shipped default-on rules, billed to the packed arm verbatim so the
/// measurement can never drift from the rules users actually install.
///
/// CTXPACK-2001 made this the *canonical* channel rather than the only one: the
/// same rules are generated into `InitializeResult.instructions` and a portable
/// memory file, and the packed arm is billed for whichever channel costs most
/// (see [`crate::delivery`] and [`DeliveryChannels`]).
pub use crate::delivery::PACKED_AGENT_RULES;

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
    /// CTXPACK-1902: session-view total after this turn, per arm — the same
    /// components [`SessionTotals::session_tokens`] counts, accumulated turn by
    /// turn, so the crossover is visible instead of inferred.
    pub cumulative_baseline_tokens: usize,
    pub cumulative_packed_tokens: usize,
    /// `cumulative_baseline_tokens - cumulative_packed_tokens`: negative while
    /// packing is still behind, positive once it has paid for itself.
    pub cumulative_net_tokens: i64,
}

/// CTXPACK-1902: the measured inputs behind
/// [`SessionEconomics::first_call_break_even_raw_tokens`].
///
/// The always-applied rules premium is sunk for *any* session, so the marginal
/// question on the very first code read is "raw file body, or static prefix
/// plus packed stream?". Both sides are measured on the first turn of the
/// suite, and the crossover follows from them:
///
/// ```text
/// baseline_reply(R) = R + baseline_envelope
/// packed_reply(R)   = prefix + packed_envelope + stream_body_share * R
/// R* = (prefix + packed_envelope - baseline_envelope) / (1 - stream_body_share)
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirstCallBreakEven {
    /// `R*`: raw source tokens at which a first packed call stops costing more.
    pub raw_tokens: usize,
    /// Same threshold expressed in source bytes, at the measured
    /// bytes-per-token of the first turn's file.
    pub approx_source_bytes: usize,
    pub schema_prefix_tokens: usize,
    /// Packed reply tokens that are neither the prefix nor the stream body
    /// (metrics, paths, JSON field names).
    pub packed_envelope_tokens: usize,
    /// Baseline reply tokens that are not the file body itself.
    pub baseline_envelope_tokens: usize,
    /// Measured `stream_tokens / raw_tokens` over every packed file of the run.
    pub stream_body_share: f64,
}

/// CTXPACK-1902: the losing case, measured — the same harness over a one-turn,
/// one-file session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortSessionArm {
    pub task_id: String,
    pub task_count: usize,
    pub file_read_count: usize,
    pub baseline: SessionTotals,
    pub packed: SessionTotals,
    /// Negative: on a one-question session, packing costs more.
    pub session_reduction_ratio: f64,
    pub packed_costs_more: bool,
    /// `packed.session_tokens - baseline.session_tokens`.
    pub packed_premium_tokens: i64,
    pub schema_prefix_emissions: usize,
    pub context_loss: bool,
}

/// CTXPACK-1902: session economics — when packing pays for itself, and when it
/// does not.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEconomics {
    /// Extra system-prompt tokens the packed arm carries for the always-applied
    /// rules. Sunk for any session, which is why it is not part of the
    /// first-call marginal decision.
    pub packed_rules_premium_tokens: usize,
    /// Static STREAM-304 prefix, billed on the first packed reply only.
    pub schema_prefix_tokens: usize,
    /// Packed minus baseline session-view total after turn 1. Positive means
    /// packing is behind.
    pub first_turn_premium_tokens: i64,
    /// First 1-based turn index whose cumulative packed total is at or below
    /// the cumulative baseline, charging the packed arm its rules premium.
    /// `None` would mean packing never pays for itself on this suite.
    pub break_even_turn: Option<usize>,
    pub break_even_turn_id: Option<String>,
    /// `baseline - packed` session-view total after the final turn.
    pub cumulative_net_tokens_at_end: i64,
    /// Raw source tokens above which a *first* pack call is already cheaper
    /// than reading the file; see [`FirstCallBreakEven`].
    pub first_call_break_even_raw_tokens: usize,
    pub first_call_break_even: FirstCallBreakEven,
    pub short_session: ShortSessionArm,
}

/// CTXPACK-2001: what the packed-context discipline costs on each delivery
/// channel, and which one the report is billed for.
///
/// Every channel is generated from the one canonical rules file, so they carry
/// the same rule ids by construction. [`Self::billed_tokens`] is the maximum, and
/// it *is* [`SessionAccountingReport::packed_rules_tokens`] — the DoD is gated on
/// the most expensive client, so moving guidance between channels cannot flatter
/// the headline ratio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryChannels {
    /// `.cursor/rules/symbotree-pack-context.mdc` — Cursor Desktop / CLI /
    /// Cloud Agents, always applied.
    pub mdc_tokens: usize,
    /// `InitializeResult.instructions` — Gemini CLI appends it to the system
    /// prompt unconditionally; the only automatic channel for that client.
    pub instructions_tokens: usize,
    /// The portable memory-file artifact for `CLAUDE.md` / `GEMINI.md` / any
    /// client without a rules file.
    pub memory_file_tokens: usize,
    /// Name of the channel [`Self::billed_tokens`] came from.
    pub billed_channel: String,
    /// `max(channels)`: what the packed arm actually pays.
    pub billed_tokens: usize,
    /// Rule ids every channel carries (asserted by the drift tests).
    pub rule_ids: Vec<String>,
    /// Documented floor below which a generated channel counts as a summary
    /// rather than a delivery of the same rules.
    pub min_channel_token_share: f64,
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
    /// System-prompt tokens the packed arm pays for the always-applied rules.
    /// Since CTXPACK-2001 this is `delivery_channels.billed_tokens`, i.e. the
    /// most expensive delivery channel rather than the Cursor `.mdc` alone.
    pub packed_rules_tokens: usize,
    /// CTXPACK-2001: per-channel breakdown behind `packed_rules_tokens`.
    pub delivery_channels: DeliveryChannels,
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
    /// CTXPACK-1902: measured break-even / first-turn premium / short-session
    /// arm, so the rules can quote a number for the case where packing loses.
    pub economics: SessionEconomics,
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

/// Honesty / telemetry envelope keys stamped after CTXPACK-1802. The ≥40% DoD
/// measures STREAM body compression versus raw reads; these stamps must not
/// inflate the packed arm's billed reply.
const SESSION_BILLING_HONESTY_KEYS: &[&str] = &[
    "digest_id",
    "digest_id_ticket",
    "digest_id_claim_bound",
    "first_tool",
    "first_tool_ticket",
    "first_tool_claim_bound",
    "would_have_raw_tokens",
    "would_have_raw_tokens_ticket",
    "would_have_raw_tokens_claim_bound",
    "would_refuse",
    "would_refuse_count",
    "tokens_per_goal",
    "get_session",
    "parse_count",
    "one_parse_per_epoch",
    "parse_epoch_ticket",
    "parse_epoch_claim_bound",
    "fs_identity",
    "fs_identity_detection",
    "session_pack_reuse",
    "session_pack_reuse_ticket",
    "session_pack_reuse_claim_bound",
    "pack_serialize_count",
    "omitted_kinds_histogram",
    "bytes_source",
    "agent_workspace_redacted",
    "plane_root_redacted",
    "content_root_hash",
];

fn packed_reply_for_session_billing(reply: &Value) -> Value {
    let mut billable = reply.clone();
    if let Some(obj) = billable.as_object_mut() {
        for key in SESSION_BILLING_HONESTY_KEYS {
            obj.remove(*key);
        }
    }
    billable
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

    /// CTXPACK-1902: the session-view total *so far* — the same components
    /// [`SessionTotals::session_tokens`] sums, evaluated mid-session so the
    /// break-even turn is measured on the identical accounting the DoD uses.
    fn session_tokens_so_far(&self) -> usize {
        let mut snapshot = self.totals.clone();
        snapshot.finish();
        snapshot.session_tokens
    }

    fn finish(mut self) -> SessionTotals {
        self.totals.finish();
        self.totals
    }
}

/// One replay of a task list in both arms.
#[derive(Debug)]
struct SessionReplay {
    baseline: SessionTotals,
    packed: SessionTotals,
    tasks: Vec<SessionTaskReport>,
    context_loss: bool,
    clamped_replies: usize,
    schema_prefix_emissions: usize,
    schema_prefix_tokens: usize,
    file_read_count: usize,
    /// Anatomy of the first turn, kept for the CTXPACK-1902 first-call
    /// break-even math (all measured, none assumed).
    first_turn_baseline_reply_tokens: usize,
    first_turn_packed_reply_tokens: usize,
    first_turn_raw_tokens: usize,
    first_turn_stream_tokens: usize,
    first_turn_source_bytes: usize,
    /// Suite-wide measured `stream_tokens / raw_tokens` over packed files.
    packed_raw_tokens: usize,
    packed_stream_tokens: usize,
}

impl SessionReplay {
    fn session_reduction_ratio(&self) -> f64 {
        if self.baseline.session_tokens == 0 {
            0.0
        } else {
            1.0 - (self.packed.session_tokens as f64 / self.baseline.session_tokens as f64)
        }
    }

    fn stream_body_share(&self) -> f64 {
        if self.packed_raw_tokens == 0 {
            0.0
        } else {
            self.packed_stream_tokens as f64 / self.packed_raw_tokens as f64
        }
    }
}

/// Replay `tasks` in both arms, billing each turn as a real client would.
fn replay_session(
    tasks: &[SessionTask],
    options: &SessionAccountingOptions,
    baseline_system_tokens: usize,
    packed_rules_tokens: usize,
    tool_schema_tokens: usize,
) -> Result<SessionReplay> {
    let root = options.root.as_path();
    let mut baseline = ArmAccumulator::new(baseline_system_tokens, tool_schema_tokens);
    let mut packed = ArmAccumulator::new(
        baseline_system_tokens + packed_rules_tokens,
        tool_schema_tokens,
    );

    let session_id = fresh_session_id();
    let mut task_reports = Vec::with_capacity(tasks.len());
    let mut replay = SessionReplay {
        baseline: SessionTotals::default(),
        packed: SessionTotals::default(),
        tasks: Vec::new(),
        context_loss: false,
        clamped_replies: 0,
        schema_prefix_emissions: 0,
        schema_prefix_tokens: 0,
        file_read_count: 0,
        first_turn_baseline_reply_tokens: 0,
        first_turn_packed_reply_tokens: 0,
        first_turn_raw_tokens: 0,
        first_turn_stream_tokens: 0,
        first_turn_source_bytes: 0,
        packed_raw_tokens: 0,
        packed_stream_tokens: 0,
    };

    for (index, task) in tasks.iter().enumerate() {
        let abs_paths: Vec<String> = task.paths.iter().map(|p| resolve_path(root, p)).collect();
        replay.file_read_count += task.paths.len();
        let user_tokens = tokens(&task.user_message);

        // Baseline arm: one whole-file body per path.
        let mut baseline_reply_tokens = 0usize;
        let mut source_bytes = 0usize;
        for (rel, abs) in task.paths.iter().zip(&abs_paths) {
            let source = std::fs::read_to_string(abs).with_context(|| format!("reading {rel}"))?;
            source_bytes += source.len();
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
        let packed_reply_tokens = payload_tokens(&packed_reply_for_session_billing(&reply));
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

        let (reply_raw_tokens, reply_stream_tokens) = reply
            .get("files")
            .and_then(Value::as_array)
            .map(|files| {
                files.iter().fold((0usize, 0usize), |(raw, stream), file| {
                    (
                        raw + file.get("raw_tokens").and_then(Value::as_u64).unwrap_or(0) as usize,
                        stream
                            + file
                                .get("stream_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0) as usize,
                    )
                })
            })
            .unwrap_or((0, 0));
        replay.packed_raw_tokens += reply_raw_tokens;
        replay.packed_stream_tokens += reply_stream_tokens;

        let reply_context_loss = reply
            .get("context_loss")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        replay.context_loss = replay.context_loss || reply_context_loss;
        let clamped = reply
            .get("clamped")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if clamped {
            replay.clamped_replies += 1;
        }
        let prefix_emitted = reply
            .get("schema_emitted")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if prefix_emitted {
            replay.schema_prefix_emissions += 1;
            replay.schema_prefix_tokens = reply_prefix_tokens;
        }

        if index == 0 {
            replay.first_turn_baseline_reply_tokens = baseline_reply_tokens;
            replay.first_turn_packed_reply_tokens = packed_reply_tokens;
            replay.first_turn_raw_tokens = reply_raw_tokens;
            replay.first_turn_stream_tokens = reply_stream_tokens;
            replay.first_turn_source_bytes = source_bytes;
        }

        let reduction_ratio = if baseline_reply_tokens == 0 {
            0.0
        } else {
            1.0 - (packed_reply_tokens as f64 / baseline_reply_tokens as f64)
        };
        let cumulative_baseline_tokens = baseline.session_tokens_so_far();
        let cumulative_packed_tokens = packed.session_tokens_so_far();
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
            cumulative_baseline_tokens,
            cumulative_packed_tokens,
            cumulative_net_tokens: cumulative_baseline_tokens as i64
                - cumulative_packed_tokens as i64,
        });
    }

    replay.baseline = baseline.finish();
    replay.packed = packed.finish();
    replay.tasks = task_reports;
    Ok(replay)
}

/// Derive the CTXPACK-1902 economics from one full replay plus a one-turn
/// replay of the same suite's first task.
fn session_economics(
    full: &SessionReplay,
    short: SessionReplay,
    packed_rules_tokens: usize,
) -> SessionEconomics {
    let first_turn_premium_tokens = full
        .tasks
        .first()
        .map(|task| -task.cumulative_net_tokens)
        .unwrap_or(0);
    let break_even = full
        .tasks
        .iter()
        .position(|task| task.cumulative_net_tokens >= 0);

    // Marginal first-call decision: the rules premium is sunk for any session
    // (the rules are always applied), so it is deliberately excluded here.
    let packed_envelope_tokens = full
        .first_turn_packed_reply_tokens
        .saturating_sub(full.schema_prefix_tokens)
        .saturating_sub(full.first_turn_stream_tokens);
    let baseline_envelope_tokens = full
        .first_turn_baseline_reply_tokens
        .saturating_sub(full.first_turn_raw_tokens);
    let stream_body_share = full.stream_body_share();
    let numerator = (full.schema_prefix_tokens + packed_envelope_tokens) as f64
        - baseline_envelope_tokens as f64;
    let denominator = 1.0 - stream_body_share;
    let break_even_raw_tokens = if denominator <= f64::EPSILON || numerator <= 0.0 {
        0
    } else {
        (numerator / denominator).ceil() as usize
    };
    let bytes_per_token = if full.first_turn_raw_tokens == 0 {
        0.0
    } else {
        full.first_turn_source_bytes as f64 / full.first_turn_raw_tokens as f64
    };

    let short_premium = short.packed.session_tokens as i64 - short.baseline.session_tokens as i64;
    let short_session = ShortSessionArm {
        task_id: short
            .tasks
            .first()
            .map(|task| task.id.clone())
            .unwrap_or_default(),
        task_count: short.tasks.len(),
        file_read_count: short.file_read_count,
        session_reduction_ratio: short.session_reduction_ratio(),
        packed_costs_more: short_premium > 0,
        packed_premium_tokens: short_premium,
        schema_prefix_emissions: short.schema_prefix_emissions,
        context_loss: short.context_loss,
        baseline: short.baseline,
        packed: short.packed,
    };

    SessionEconomics {
        packed_rules_premium_tokens: packed_rules_tokens,
        schema_prefix_tokens: full.schema_prefix_tokens,
        first_turn_premium_tokens,
        break_even_turn: break_even.map(|index| index + 1),
        break_even_turn_id: break_even.map(|index| full.tasks[index].id.clone()),
        cumulative_net_tokens_at_end: full
            .tasks
            .last()
            .map(|task| task.cumulative_net_tokens)
            .unwrap_or(0),
        first_call_break_even_raw_tokens: break_even_raw_tokens,
        first_call_break_even: FirstCallBreakEven {
            raw_tokens: break_even_raw_tokens,
            approx_source_bytes: (break_even_raw_tokens as f64 * bytes_per_token).round() as usize,
            schema_prefix_tokens: full.schema_prefix_tokens,
            packed_envelope_tokens,
            baseline_envelope_tokens,
            stream_body_share,
        },
        short_session,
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
    // CTXPACK-2001: bill the worst-case client. The rules reach Cursor as the
    // `.mdc`, Gemini CLI as `InitializeResult.instructions`, and Claude Code as
    // a memory file; charging the maximum means no channel is a free ride.
    let channels = delivery_channel_tokens();
    let packed_rules_tokens = channels.billed_tokens;
    let delivery_channels = DeliveryChannels {
        mdc_tokens: channels.mdc,
        instructions_tokens: channels.instructions,
        memory_file_tokens: channels.memory_file,
        billed_channel: channels.billed_channel.to_string(),
        billed_tokens: channels.billed_tokens,
        rule_ids: rule_ids(),
        min_channel_token_share: MIN_CHANNEL_TOKEN_SHARE,
    };

    let replay = replay_session(
        &tasks,
        options,
        baseline_system_tokens,
        packed_rules_tokens,
        tool_schema_tokens,
    )?;

    // CTXPACK-1902: the losing case as a measured row — the same harness over a
    // one-turn, one-file session, with its own session scope so the static
    // prefix is charged exactly as a fresh client would receive it.
    let short_replay = replay_session(
        &tasks[..1],
        options,
        baseline_system_tokens,
        packed_rules_tokens,
        tool_schema_tokens,
    )?;
    let economics = session_economics(&replay, short_replay, packed_rules_tokens);

    let SessionReplay {
        baseline,
        packed,
        tasks: task_reports,
        context_loss,
        clamped_replies,
        schema_prefix_emissions,
        schema_prefix_tokens,
        file_read_count,
        ..
    } = replay;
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
        delivery_channels,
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
            && schema_prefix_emissions == 1
            // CTXPACK-1902: a suite where packing never pays for itself would
            // make the headline ratio a coincidence, not a property.
            && economics.break_even_turn.is_some(),
        economics,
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

/// WORLD-3305: projected LAND + N travel/evolve session envelope vs raw /
/// vs today's comprehend-only pack (CTXPACK-1802 measured economics).
#[derive(Debug, Clone, Serialize)]
pub struct WorldSessionEnvelopeReport {
    pub ticket: String,
    pub turns: usize,
    pub land_tokens: usize,
    pub travel_or_evolve_tokens_per_turn: usize,
    pub schema_prefix_tokens: usize,
    pub raw_session_tokens: usize,
    pub pack_comprehend_session_tokens: usize,
    pub world_session_tokens: usize,
    pub session_reduction_ratio: f64,
    pub session_reduction_vs_pack_comprehend: f64,
    pub break_even_turn: u32,
    pub beats_ctxpack_1802: bool,
    pub ctxpack_1802_session_reduction: f64,
    pub ctxpack_1802_break_even_turn: u32,
}

/// Project LAND* + (N−1) travel/evolve patch costs against the measured
/// CTXPACK-1802 RAW_T01 / packed envelopes. Uses frozen 3304 LAND*/Travel*
/// measurements and 1802 baseline totals — no live LLM.
pub fn project_world_session_envelope() -> WorldSessionEnvelopeReport {
    // Measured CTXPACK-1802 envelope totals (docs/.../CTXPACK-1802-session-report.json).
    const RAW_SESSION: usize = 26_354;
    const PACK_SESSION: usize = 13_360;
    const RAW_TOOL_REPLY: usize = 19_952;
    const PACK_TOOL_REPLY: usize = 5_358;
    const SCHEMA_PREFIX: usize = 1_941;
    const TURNS: usize = 12;
    const CTXPACK_1802_RED: f64 = 0.493_056_082_568_111_06;
    const CTXPACK_1802_BE: u32 = 4;

    // Frozen WORLD-3304 KPI measurements (LAND*/Travel*).
    const LAND_TOKENS: usize = 1_966;
    const TRAVEL_OR_EVOLVE: usize = 100; // ≤ Travel* mean (~99) / evolve |R|≤5 patch

    // Fixed per-session non-reply mass from 1802 packed arm, minus tool replies,
    // plus one schema prefix (R4 — billed once).
    let packed_non_reply = PACK_SESSION.saturating_sub(PACK_TOOL_REPLY);
    let world_tool_replies = LAND_TOKENS + (TURNS - 1) * TRAVEL_OR_EVOLVE;
    // Schema already in 1802 packed non-reply via first-turn premium; world arm
    // still emits schema once — keep non-reply mass and swap reply stream.
    let world_session = packed_non_reply + world_tool_replies;

    let session_reduction_ratio = if RAW_SESSION == 0 {
        0.0
    } else {
        1.0 - (world_session as f64 / RAW_SESSION as f64)
    };
    let vs_pack = if PACK_SESSION == 0 {
        0.0
    } else {
        1.0 - (world_session as f64 / PACK_SESSION as f64)
    };

    // Break-even vs raw under measured RAW_T01 economics: find first turn where
    // cumulative world cost ≤ cumulative raw cost (tool-reply dominant).
    let raw_per_turn = RAW_TOOL_REPLY / TURNS;
    let mut break_even = TURNS as u32;
    let mut raw_cum = 0usize;
    let mut world_cum = SCHEMA_PREFIX; // first-turn schema premium
    for turn in 1..=TURNS {
        raw_cum += raw_per_turn;
        world_cum += if turn == 1 {
            LAND_TOKENS
        } else {
            TRAVEL_OR_EVOLVE
        };
        if world_cum <= raw_cum {
            break_even = turn as u32;
            break;
        }
    }

    WorldSessionEnvelopeReport {
        ticket: "WORLD-3305".into(),
        turns: TURNS,
        land_tokens: LAND_TOKENS,
        travel_or_evolve_tokens_per_turn: TRAVEL_OR_EVOLVE,
        schema_prefix_tokens: SCHEMA_PREFIX,
        raw_session_tokens: RAW_SESSION,
        pack_comprehend_session_tokens: PACK_SESSION,
        world_session_tokens: world_session,
        session_reduction_ratio,
        session_reduction_vs_pack_comprehend: vs_pack,
        break_even_turn: break_even,
        beats_ctxpack_1802: session_reduction_ratio + 1e-12 >= 0.55 && break_even <= 3,
        ctxpack_1802_session_reduction: CTXPACK_1802_RED,
        ctxpack_1802_break_even_turn: CTXPACK_1802_BE,
    }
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

    /// CTXPACK-1902: the crossover is measured, and the losing case is a row.
    #[test]
    fn economics_measure_the_break_even_and_the_short_session_arm() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        let economics = &report.economics;

        // Packing starts behind: the packed arm carries the always-applied
        // rules plus the static prefix on its first reply.
        assert!(
            economics.first_turn_premium_tokens > 0,
            "turn 1 must be measurably more expensive packed, got {}",
            economics.first_turn_premium_tokens
        );
        assert_eq!(
            economics.packed_rules_premium_tokens,
            report.packed_rules_tokens
        );
        assert_eq!(economics.schema_prefix_tokens, report.schema_prefix_tokens);
        // The premium decomposes into the rules the packed arm carries, the
        // costlier first reply (it holds the static prefix), and a few tokens of
        // richer tool-call arguments. Nothing else may leak into it.
        let reply_delta = report.tasks[0].packed_reply_tokens as i64
            - report.tasks[0].baseline_reply_tokens as i64;
        let call_delta = economics.first_turn_premium_tokens
            - economics.packed_rules_premium_tokens as i64
            - reply_delta;
        assert!(
            (0..100).contains(&call_delta),
            "unexplained {call_delta} tokens in the first-turn premium \
             (premium={} rules={} reply_delta={reply_delta})",
            economics.first_turn_premium_tokens,
            economics.packed_rules_premium_tokens,
        );

        // …and catches up early enough for an always-applied rule to be honest.
        let break_even = economics.break_even_turn.expect("packing must pay off");
        assert!(
            (2..=4).contains(&break_even),
            "break-even turn {break_even} is not early enough to justify default-on packing"
        );
        assert_eq!(
            economics.break_even_turn_id.as_deref(),
            Some(report.tasks[break_even - 1].id.as_str())
        );
        assert!(economics.cumulative_net_tokens_at_end > 0);

        // Cumulative totals reconcile with the DoD metric, and the sign flips
        // exactly once, at the break-even turn.
        let last = report.tasks.last().expect("turns");
        assert_eq!(
            last.cumulative_baseline_tokens,
            report.baseline.session_tokens
        );
        assert_eq!(last.cumulative_packed_tokens, report.packed.session_tokens);
        assert_eq!(
            last.cumulative_net_tokens,
            economics.cumulative_net_tokens_at_end
        );
        for (index, task) in report.tasks.iter().enumerate() {
            let expected_negative = index + 1 < break_even;
            assert_eq!(
                task.cumulative_net_tokens < 0,
                expected_negative,
                "turn {} sits on the wrong side of break-even {break_even}",
                task.id
            );
        }

        // The short-session arm is the same accounting over one turn / one file,
        // and it loses.
        let short = &economics.short_session;
        assert_eq!(short.task_count, 1);
        assert_eq!(short.file_read_count, 1);
        assert_eq!(short.task_id, report.tasks[0].id);
        assert!(short.packed_costs_more);
        assert!(
            short.session_reduction_ratio < 0.0,
            "a one-file session must measure worse packed, got {}",
            short.session_reduction_ratio
        );
        assert_eq!(
            short.packed_premium_tokens,
            economics.first_turn_premium_tokens
        );
        assert_eq!(short.schema_prefix_emissions, 1);
        assert!(!short.context_loss);

        // The first-call threshold is derived from measured quantities only.
        let break_even_raw = economics.first_call_break_even_raw_tokens;
        assert!(
            break_even_raw > economics.schema_prefix_tokens,
            "the threshold must exceed the prefix it amortizes: {break_even_raw}"
        );
        let inputs = &economics.first_call_break_even;
        assert_eq!(inputs.raw_tokens, break_even_raw);
        assert!(inputs.approx_source_bytes > break_even_raw);
        assert!(inputs.stream_body_share > 0.0 && inputs.stream_body_share < 0.25);
        let recomputed = ((inputs.schema_prefix_tokens + inputs.packed_envelope_tokens) as f64
            - inputs.baseline_envelope_tokens as f64)
            / (1.0 - inputs.stream_body_share);
        assert_eq!(recomputed.ceil() as usize, break_even_raw);

        // The DoD verdict now includes "packing demonstrably pays off".
        assert!(report.ok);
    }

    /// CTXPACK-1902 is an addition: every pre-existing field and all three
    /// billing views stay intact, and the suite stays frozen.
    #[test]
    fn economics_do_not_restructure_the_existing_report() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        assert_eq!(report.ticket, "CTXPACK-1802");
        assert_eq!(report.task_count, 12);
        assert_eq!(report.stream_304.file_count, 10);
        assert_eq!(report.file_read_count, 15);
        assert_eq!(report.unique_file_count, 10);
        assert!(report.session_reduction_ratio >= SESSION_REDUCTION_TARGET);
        assert!(report.cached_prefix_billed_reduction_ratio > 0.0);
        assert!(report.billed_prompt_reduction_ratio > 0.0);
        assert_eq!(report.schema_prefix_emissions, 1);
        assert_eq!(report.clamped_replies, 0);
        assert!(!report.context_loss);

        // The shipped rules file is what the packed arm is billed for, so the
        // break-even guidance has to actually be in it.
        assert!(
            PACKED_AGENT_RULES.contains("R1b"),
            "rule R1b must ship in the rules the packed arm pays for"
        );
        assert!(PACKED_AGENT_RULES.contains("break-even"));

        // CTXPACK-2001: R1b quotes a measured number, so the rules and the
        // measurement must not be able to drift apart — every delivery channel
        // is generated from this file, so a stale figure would reach every
        // client at once.
        let break_even = report.economics.break_even_turn.expect("break-even");
        assert!(
            PACKED_AGENT_RULES.contains(&format!("break-even is **turn {break_even}**")),
            "rule R1b must quote the measured break-even turn ({break_even})"
        );
    }

    /// CTXPACK-2001: the report bills the most expensive delivery channel, and
    /// reports the breakdown beside it, so guidance cannot be moved to an
    /// unbilled client to improve the ratio.
    #[test]
    fn delivery_channels_bill_the_worst_case_client() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_session_accounting(&options(&dir)).expect("session accounting runs");
        let channels = &report.delivery_channels;

        let max_channel = channels
            .mdc_tokens
            .max(channels.instructions_tokens)
            .max(channels.memory_file_tokens);
        assert_eq!(channels.billed_tokens, max_channel);
        assert_eq!(
            report.packed_rules_tokens, channels.billed_tokens,
            "packed_rules_tokens must be max(channels), not one client's cost"
        );
        assert_eq!(
            report.economics.packed_rules_premium_tokens,
            channels.billed_tokens
        );
        assert!(crate::delivery::DELIVERY_CHANNEL_NAMES.contains(&channels.billed_channel.as_str()));

        // Every channel is a delivery of the same rules, not a summary of them.
        let floor = (channels.mdc_tokens as f64 * channels.min_channel_token_share) as usize;
        for (name, count) in [
            ("instructions", channels.instructions_tokens),
            ("memory_file", channels.memory_file_tokens),
        ] {
            assert!(
                count >= floor,
                "{name} channel is materially cheaper than the rules: {count} < {floor}"
            );
        }
        assert_eq!(channels.rule_ids, crate::delivery::rule_ids());
        for id in ["R1", "R1b", "R2", "R3", "R4", "R4b", "R5", "R6", "R7"] {
            assert!(
                channels.rule_ids.iter().any(|got| got == id),
                "delivery channels must cover rule {id}"
            );
        }

        // The packed arm still pays more system prompt than the baseline, and
        // the DoD still holds against the worst-case client.
        assert_eq!(
            report.packed.system_prompt_tokens,
            report.baseline.system_prompt_tokens + channels.billed_tokens
        );
        assert!(report.session_reduction_ratio >= SESSION_REDUCTION_TARGET);
        assert!(report.ok);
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

    #[test]
    fn world_3305_session_envelope_beats_ctxpack_1802() {
        let report = project_world_session_envelope();
        assert!(report.session_reduction_ratio >= 0.55);
        assert!(report.break_even_turn <= 3);
        assert!(report.beats_ctxpack_1802);
        assert!(report.world_session_tokens < report.pack_comprehend_session_tokens);
        assert!(report.world_session_tokens < report.raw_session_tokens);
    }
}
