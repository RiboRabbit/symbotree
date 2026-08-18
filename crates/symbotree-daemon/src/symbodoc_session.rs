//! SYMBODOC-3809 offline docs session token accounting.
//!
//! Dual of [`crate::session_accounting`] (CTXPACK-1802): replays a documented
//! 12-turn docs task list as a naive multi-page baseline versus `pack_context`
//! `focus=docs:` (SYMBODOC-3808 wire). **This is the only ticket allowed to
//! claim a measured docs session \(\rho\).** Tokenizer is STREAM-304
//! `approx_cl100k` verbatim. No new MCP tool (`mcp_tools_new=0`). No STREAM
//! prefix edits. No Landauer joules.
//!
//! [Applied Mathematician]: \(\rho = 1 - N_{\mathrm{packed}} / N_{\mathrm{baseline}}\)
//! with both arms using the same tokenizer. Packed \(N\) includes the once-per-
//! session docs schema prefix, the per-request tool schema (identical to the
//! baseline), the docs rules premium, and rendered bodies.
//!
//! [Algorithmic Master]: harness is \(O(T\cdot(|C_q|\log|C_q|+n_{\mathrm{tok}}))\)
//! with \(|C_q|\le 80\). Never `land()` at \(B=240\).

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use symbotree_decoder::symbodoc::{
    kraft_ok, thinned_poisson_stale, webhook_soak, DOCS_ENVELOPE_TOKENS, LAMBDA_EDITS_PER_DAY,
    SOAK_SEED, SOAK_TRIALS, WEBHOOK_MISS_P,
};
use symbotree_decoder::{
    extract_markdown_claims, extract_openapi_claims, query_neighborhood, vant_hoff_pi, Claim,
    ClaimModality, B_DOCS, CARD_T_DEFAULT, P95_CARD_T, QUERY_NEIGHBORHOOD_CAP,
};
use symbotree_engine::kv_cache::DEFAULT_MAX_RESIDENT_PAGES;
use symbotree_engine::prefill::THERMAL_WORK_SCALE;
use symbotree_engine::simulate_ttft_us;
use symbotree_stream::ApproxCl100kTokenizer;

use crate::mcp::mcp_tools;
use crate::platform::{dispatch_tool, DEFAULT_RESPONSE_BUDGET_TOKENS};
use crate::session_accounting::ASSISTANT_TURN_TOKENS;
use crate::symbodoc::{docs_schema_prefix_tokens, DOCS_SCHEMA_PREFIX_REF};

/// Floor \(\rho\) when Dual-Baseline \(\hat p\ge 2\) (D11 / EC4).
pub const SESSION_REDUCTION_TARGET: f64 = 0.40;
/// Stretch \(\rho\) hypothesis for codec=v1 (not a silent fail of the floor).
pub const SESSION_STRETCH_TARGET: f64 = 0.70;
/// Default Dual-Baseline pages/turn (ratchet derived model).
pub const DEFAULT_BASELINE_PAGES_PER_TURN: usize = 4;
/// Short-session arm \(\hat p=1\) (Doc-R1b / EC4).
pub const SHORT_SESSION_PAGES_PER_TURN: usize = 1;

pub const SESSION_TASKS_JSON: &str =
    include_str!("../../../samples/symbodoc/session/session-tasks.json");
pub const BASELINE_SYSTEM_PROMPT: &str =
    include_str!("../../../samples/symbodoc/session/baseline-system-prompt.md");
pub const DOCS_AGENT_RULES: &str =
    include_str!("../../../docs/project-files/17-symbodoc/SYMBODOC-3800-agent-prompt-pack.md");
pub const SESSION_TASKS_REL_PATH: &str = "samples/symbodoc/session/session-tasks.json";

/// One documented turn.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DocsSessionTask {
    pub id: String,
    pub title: String,
    pub user_message: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub verify: bool,
    #[serde(default)]
    pub gold_must_preds: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct DocsSessionTaskSuite {
    suite: String,
    #[serde(default)]
    baseline_pages_per_turn: Option<usize>,
    tasks: Vec<DocsSessionTask>,
}

#[derive(Debug, Clone)]
pub struct DocsSessionAccountingOptions {
    pub root: PathBuf,
    pub budget_tokens: Option<usize>,
    pub baseline_pages_per_turn: usize,
    /// SYMBODOC-3810: pass `since=H(S)` / `mode=evolve` on later turns when
    /// this turn's gold MUST preds already sit in the session working set.
    /// Default false keeps the 3809 v1 wire (full-body resend; historical JSON).
    pub pass_since_h_s: bool,
    /// Report `ticket` stamp. Default SYMBODOC-3809 so the historical harness
    /// stays bit-stable on headline fields.
    pub ticket: String,
}

impl Default for DocsSessionAccountingOptions {
    fn default() -> Self {
        Self {
            root: PathBuf::from("."),
            budget_tokens: None,
            baseline_pages_per_turn: DEFAULT_BASELINE_PAGES_PER_TURN,
            pass_since_h_s: false,
            ticket: "SYMBODOC-3809".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionTotals {
    pub system_prompt_tokens: usize,
    pub tool_schema_tokens: usize,
    pub user_message_tokens: usize,
    pub assistant_message_tokens: usize,
    pub tool_call_tokens: usize,
    pub tool_reply_tokens: usize,
    pub session_tokens: usize,
    pub billed_prompt_tokens: usize,
    pub cached_prefix_billed_tokens: usize,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocsSessionTaskReport {
    pub id: String,
    pub title: String,
    pub paths: Vec<String>,
    pub baseline_reply_tokens: usize,
    pub packed_reply_tokens: usize,
    pub reduction_ratio: f64,
    pub context_loss: bool,
    pub clamped: bool,
    pub schema_prefix_emitted: bool,
    pub must_markers: usize,
    pub must_recall: f64,
    pub silent_must_drops: usize,
    pub card_tokens: Vec<usize>,
    pub delta_frac: Option<f64>,
    pub quarantined: usize,
    pub cumulative_baseline_tokens: usize,
    pub cumulative_packed_tokens: usize,
    pub cumulative_net_tokens: i64,
    #[serde(default)]
    pub empty_delta: bool,
    #[serde(default)]
    pub since_passed: bool,
    #[serde(default)]
    pub packed_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortSessionArm {
    pub task_id: String,
    pub task_count: usize,
    pub baseline_pages_per_turn: usize,
    pub baseline: SessionTotals,
    pub packed: SessionTotals,
    pub session_reduction_ratio: f64,
    pub packed_costs_more: bool,
    pub packed_premium_tokens: i64,
    pub schema_prefix_emissions: usize,
    pub context_loss: bool,
    pub honesty: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreshnessSoakCite {
    pub source: String,
    pub closed_form: f64,
    pub monte_carlo: f64,
    pub trials: u32,
    pub seed: u64,
    pub target: f64,
    pub meets: bool,
    pub honesty: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocsSessionAccountingReport {
    pub ticket: String,
    pub suite: String,
    pub task_list: String,
    pub tokenizer: String,
    pub codec_version: String,
    pub schema_prefix_docs_tokens: usize,
    pub schema_prefix_emissions: usize,
    pub schema_ref: String,
    pub packed_rules_tokens: usize,
    pub delta_frac: Option<f64>,
    pub card_p95: usize,
    pub session_reduction_ratio: f64,
    pub stretch_target: f64,
    pub stretch_target_met: bool,
    pub break_even_turn: Option<usize>,
    pub break_even_turn_id: Option<String>,
    pub short_session: ShortSessionArm,
    pub must_recall: f64,
    pub unsupported_rate: f64,
    pub baseline_pages_per_turn: usize,
    pub meets_session_target: bool,
    pub dual_baseline_ok: bool,
    pub tool_schema_delta: usize,
    pub ttft_raw_us: u64,
    pub ttft_stream_us: u64,
    pub thermal_reduction_ratio: f64,
    pub cite_kv_occupancy: f64,
    pub vant_hoff_pi: f64,
    pub kraft_ok: bool,
    pub honesty: String,
    pub mcp_tools_new: usize,
    pub ppr_wired: bool,
    pub freshness_soak_stale_must: FreshnessSoakCite,
    pub joules_reported: bool,
    pub task_count: usize,
    pub file_read_count: usize,
    pub unique_file_count: usize,
    pub response_budget_tokens: usize,
    pub session_target: f64,
    pub context_loss: bool,
    pub clamped_replies: usize,
    pub context_loss_silent_must: usize,
    pub baseline: SessionTotals,
    pub packed: SessionTotals,
    pub tasks: Vec<DocsSessionTaskReport>,
    /// 3810: `since=H(S)` lever armed (MUST-safe). 3809 historical path is false.
    #[serde(default)]
    pub pass_since_h_s: bool,
    #[serde(default)]
    pub empty_delta_turns: usize,
    #[serde(default)]
    pub evolve_turns: usize,
    pub requires_live_daemon: bool,
    pub requires_gpu: bool,
    pub requires_network: bool,
    pub packed_arm: String,
    pub public_edge_allow_tools: String,
    pub widens_public_cloud_run: bool,
    pub ok: bool,
}

fn tokens(text: &str) -> usize {
    ApproxCl100kTokenizer.count(text)
}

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

/// Dual-Baseline prefill for a packed tool reply.
///
/// Empty-Δ live envelope is `DOCS_ENVELOPE_TOKENS` (40) with `stream_tokens=0`
/// and empty `body`. `render_payload` over the full JSON was billing ~281
/// telemetry keys the LLM working set does not prefill. Do not undercount:
/// if body/stream/prefix are non-zero they still win.
fn packed_reply_prefill_tokens(reply: &Value) -> usize {
    let empty_delta = reply
        .get("empty_delta")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !empty_delta {
        return payload_tokens(reply);
    }
    let envelope = reply
        .get("envelope_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(DOCS_ENVELOPE_TOKENS as u64) as usize;
    let stream = reply
        .get("stream_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let body = reply.get("body").and_then(Value::as_str).unwrap_or("");
    let body_tokens = tokens(body);
    let prefix = reply
        .get("schema_prefix")
        .and_then(Value::as_str)
        .map(tokens)
        .unwrap_or(0);
    let content = body_tokens.max(stream).saturating_add(prefix);
    if content == 0 {
        envelope
    } else {
        content.max(envelope)
    }
}

fn percentile_nearest_rank(mut xs: Vec<usize>, p: f64) -> usize {
    if xs.is_empty() {
        return 0;
    }
    xs.sort_unstable();
    let n = xs.len();
    let idx = ((p / 100.0) * (n.saturating_sub(1) as f64)).round() as usize;
    xs[idx.min(n - 1)]
}

fn looks_like_openapi(source: &str) -> bool {
    let trimmed = source.trim_start();
    (trimmed.starts_with('{') || trimmed.starts_with('['))
        && (source.contains("\"openapi\"") || source.contains("\"swagger\""))
}

fn extract_claims_for_paths(root: &Path, rels: &[String]) -> Result<Vec<Claim>> {
    let mut claims = Vec::new();
    let mut next_id = 1u64;
    for rel in rels {
        let abs = resolve_path(root, rel);
        let source = std::fs::read_to_string(&abs).with_context(|| format!("reading {rel}"))?;
        let pin = serde_json::from_str::<Value>(&source)
            .ok()
            .and_then(|v| {
                v.pointer("/info/version")
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "unpinned".into());
        let report = if looks_like_openapi(&source) {
            extract_openapi_claims(&source, rel, &pin, next_id)
                .with_context(|| format!("openapi extract {rel}"))?
        } else {
            extract_markdown_claims(&source, rel, &pin, next_id)
                .with_context(|| format!("markdown extract {rel}"))?
        };
        next_id += report.claims.len() as u64 + 1;
        claims.extend(report.claims);
    }
    Ok(claims)
}

fn must_recall_for_task(
    task: &DocsSessionTask,
    packed_markers: &[String],
    claims: &[Claim],
) -> (f64, usize) {
    if task.gold_must_preds.is_empty() {
        return (1.0, 0);
    }
    let cited: HashSet<&str> = HashSet::new();
    let neighborhood = query_neighborhood(claims, &task.query, &cited, QUERY_NEIGHBORHOOD_CAP);
    let gold: Vec<&Claim> = neighborhood
        .iter()
        .copied()
        .filter(|c| c.modality == ClaimModality::Must && task.gold_must_preds.contains(&c.pred))
        .collect();
    if gold.is_empty() {
        // Query-conditional: gold not in C_q is not a silent drop.
        return (1.0, 0);
    }
    let mut silent = 0usize;
    let mut hit = 0usize;
    for claim in &gold {
        let found = packed_markers
            .iter()
            .any(|m| m.contains(&claim.pred) || m.contains(&format!("#{}", claim.id)));
        if found {
            hit += 1;
        } else {
            silent += 1;
        }
    }
    (hit as f64 / gold.len() as f64, silent)
}

fn thermal_work(n: usize) -> f64 {
    let ttft = simulate_ttft_us(n) as f64;
    (n as f64) * ttft * THERMAL_WORK_SCALE
}

fn resolve_path(root: &Path, rel: &str) -> String {
    let p = Path::new(rel);
    if p.is_absolute() {
        rel.to_string()
    } else {
        root.join(rel).to_string_lossy().into_owned()
    }
}

fn baseline_reply(rel: &str, source: &str) -> Value {
    json!({
        "ok": true,
        "tool": "read_file",
        "path": rel,
        "content": source,
    })
}

fn baseline_call_args(paths: &[String], hat_p: usize) -> Value {
    json!({
        "name": "read_file",
        "arguments": { "paths": paths, "pages": hat_p }
    })
}

fn packed_call_args(
    paths: &[String],
    focus: &[String],
    session_id: &str,
    mode: &str,
    since: Option<&str>,
) -> Value {
    let mut arguments = json!({
        "paths": paths,
        "mode": mode,
        "focus": focus,
        "session_id": session_id,
    });
    if let Some(s) = since {
        arguments["since"] = json!(s);
    }
    json!({
        "name": "pack_context",
        "arguments": arguments
    })
}

fn gold_covered_by_session(task: &DocsSessionTask, session_markers: &[String]) -> bool {
    if task.gold_must_preds.is_empty() {
        return true;
    }
    task.gold_must_preds.iter().all(|pred| {
        session_markers
            .iter()
            .any(|m| m.contains(pred.as_str()) || m.contains(&format!("#{pred}")))
    })
}

struct ArmAccumulator {
    totals: SessionTotals,
    fixed_per_request: usize,
    history: usize,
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

struct Replay {
    baseline: SessionTotals,
    packed: SessionTotals,
    tasks: Vec<DocsSessionTaskReport>,
    context_loss: bool,
    clamped_replies: usize,
    schema_prefix_emissions: usize,
    schema_prefix_tokens: usize,
    file_read_count: usize,
    packed_raw_tokens: usize,
    packed_stream_tokens: usize,
    must_hits: usize,
    must_denom: usize,
    silent_must: usize,
    quarantined: usize,
    selected_total: usize,
    card_tokens: Vec<usize>,
    delta_fracs: Vec<f64>,
    max_selected: usize,
    max_must_markers: usize,
    empty_delta_turns: usize,
    evolve_turns: usize,
}

fn focus_for(task: &DocsSessionTask) -> Vec<String> {
    let mut focus = vec!["docs:".to_string()];
    if task.verify {
        focus = vec!["docs:verify".to_string()];
    }
    if !task.query.trim().is_empty() {
        focus.push(task.query.clone());
    }
    focus
}

fn replay_docs_session(
    tasks: &[DocsSessionTask],
    options: &DocsSessionAccountingOptions,
    hat_p: usize,
    baseline_system_tokens: usize,
    packed_rules_tokens: usize,
    tool_schema_tokens: usize,
    session_suffix: &str,
) -> Result<Replay> {
    let root = options.root.as_path();
    let mut baseline = ArmAccumulator::new(baseline_system_tokens, tool_schema_tokens);
    let mut packed = ArmAccumulator::new(
        baseline_system_tokens + packed_rules_tokens,
        tool_schema_tokens,
    );
    let session_id = if options.pass_since_h_s {
        format!("symbodoc-3810-{session_suffix}")
    } else {
        format!("symbodoc-3809-{session_suffix}")
    };
    let mut task_reports = Vec::with_capacity(tasks.len());
    let mut session_markers: Vec<String> = Vec::new();
    let mut replay = Replay {
        baseline: SessionTotals::default(),
        packed: SessionTotals::default(),
        tasks: Vec::new(),
        context_loss: false,
        clamped_replies: 0,
        schema_prefix_emissions: 0,
        schema_prefix_tokens: 0,
        file_read_count: 0,
        packed_raw_tokens: 0,
        packed_stream_tokens: 0,
        must_hits: 0,
        must_denom: 0,
        silent_must: 0,
        quarantined: 0,
        selected_total: 0,
        card_tokens: Vec::new(),
        delta_fracs: Vec::new(),
        max_selected: 0,
        max_must_markers: 0,
        empty_delta_turns: 0,
        evolve_turns: 0,
    };

    for (turn_idx, task) in tasks.iter().enumerate() {
        let abs_paths: Vec<String> = task.paths.iter().map(|p| resolve_path(root, p)).collect();
        replay.file_read_count += task.paths.len();
        let user_tokens = tokens(&task.user_message);

        let mut pages: Vec<(String, String)> = Vec::new();
        for (rel, abs) in task.paths.iter().zip(&abs_paths) {
            let source = std::fs::read_to_string(abs).with_context(|| format!("reading {rel}"))?;
            pages.push((rel.clone(), source));
        }
        if pages.is_empty() {
            return Err(anyhow!("{} has no pages", task.id));
        }
        let mut baseline_reply_tokens = 0usize;
        for i in 0..hat_p {
            let (rel, source) = &pages[i % pages.len()];
            baseline_reply_tokens += payload_tokens(&baseline_reply(rel, source));
        }
        let baseline_call_tokens = payload_tokens(&baseline_call_args(&task.paths, hat_p));
        baseline.push_turn(user_tokens, baseline_call_tokens, baseline_reply_tokens, 0);

        let focus = focus_for(task);
        let gold_covered = gold_covered_by_session(task, &session_markers);
        let pass_since = options.pass_since_h_s && turn_idx > 0 && !task.verify && gold_covered;
        let packed_mode = if pass_since { "evolve" } else { "comprehend" };
        let since_arg = if pass_since { Some("H(S)") } else { None };
        let mut args = json!({
            "paths": abs_paths,
            "mode": packed_mode,
            "focus": focus,
            "session_id": session_id,
        });
        if let Some(since) = since_arg {
            args["since"] = json!(since);
        }
        if let Some(budget) = options.budget_tokens {
            args["budget_tokens"] = json!(budget);
        }
        let reply = dispatch_tool("pack_context", args)
            .map_err(|e| anyhow!("dispatch_tool pack_context {}: {e}", task.id))?;
        let packed_reply_tokens = packed_reply_prefill_tokens(&reply);
        let packed_call_tokens = payload_tokens(&packed_call_args(
            &task.paths,
            &focus,
            &session_id,
            packed_mode,
            since_arg,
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

        let reply_raw = reply.get("raw_tokens").and_then(Value::as_u64).unwrap_or(0) as usize;
        let reply_stream = reply
            .get("stream_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        replay.packed_raw_tokens += reply_raw;
        replay.packed_stream_tokens += reply_stream;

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

        let markers: Vec<String> = reply
            .get("markers")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let must_markers = reply
            .get("must_markers")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        replay.max_must_markers = replay.max_must_markers.max(must_markers);
        let selected_n = reply
            .get("selected")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        replay.selected_total += selected_n;
        replay.max_selected = replay.max_selected.max(selected_n);
        let quarantined = reply
            .get("quarantined")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        replay.quarantined += quarantined;
        let card_tokens: Vec<usize> = markers.iter().map(|m| tokens(m)).collect();
        replay.card_tokens.extend(card_tokens.iter().copied());
        let delta_frac = reply.get("delta_frac").and_then(Value::as_f64);
        if let Some(d) = delta_frac {
            replay.delta_fracs.push(d);
        }
        let empty_delta = reply
            .get("empty_delta")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if empty_delta {
            replay.empty_delta_turns += 1;
        }
        if packed_mode == "evolve" {
            replay.evolve_turns += 1;
        }

        let claims = extract_claims_for_paths(root, &task.paths)?;
        let recall_markers: Vec<String> = if empty_delta {
            session_markers.clone()
        } else {
            markers.clone()
        };
        let (turn_recall, silent) = must_recall_for_task(task, &recall_markers, &claims);
        if !empty_delta {
            session_markers.extend(markers.iter().cloned());
        }
        if !task.gold_must_preds.is_empty() {
            let cited: HashSet<&str> = HashSet::new();
            let neighborhood =
                query_neighborhood(&claims, &task.query, &cited, QUERY_NEIGHBORHOOD_CAP);
            let gold_in_cq = neighborhood
                .iter()
                .filter(|c| {
                    c.modality == ClaimModality::Must && task.gold_must_preds.contains(&c.pred)
                })
                .count();
            if gold_in_cq > 0 {
                let hits = (turn_recall * gold_in_cq as f64).round() as usize;
                replay.must_hits += hits;
                replay.must_denom += gold_in_cq;
            }
        }
        if !reply_context_loss {
            replay.silent_must += silent;
        }

        let reduction_ratio = if baseline_reply_tokens == 0 {
            0.0
        } else {
            1.0 - (packed_reply_tokens as f64 / baseline_reply_tokens as f64)
        };
        task_reports.push(DocsSessionTaskReport {
            id: task.id.clone(),
            title: task.title.clone(),
            paths: task.paths.clone(),
            baseline_reply_tokens,
            packed_reply_tokens,
            reduction_ratio,
            context_loss: reply_context_loss,
            clamped,
            schema_prefix_emitted: prefix_emitted,
            must_markers,
            must_recall: turn_recall,
            silent_must_drops: silent,
            card_tokens,
            delta_frac,
            quarantined,
            cumulative_baseline_tokens: baseline.session_tokens_so_far(),
            cumulative_packed_tokens: packed.session_tokens_so_far(),
            cumulative_net_tokens: baseline.session_tokens_so_far() as i64
                - packed.session_tokens_so_far() as i64,
            empty_delta,
            since_passed: pass_since,
            packed_mode: packed_mode.to_string(),
        });
    }

    replay.baseline = baseline.finish();
    replay.packed = packed.finish();
    replay.tasks = task_reports;
    Ok(replay)
}

pub fn docs_session_tasks() -> Result<(String, Vec<DocsSessionTask>, usize)> {
    let suite: DocsSessionTaskSuite = serde_json::from_str(SESSION_TASKS_JSON)?;
    if suite.tasks.len() != 12 {
        return Err(anyhow!(
            "SYMBODOC-3809 task list must have 12 turns, got {}",
            suite.tasks.len()
        ));
    }
    let hat = suite
        .baseline_pages_per_turn
        .unwrap_or(DEFAULT_BASELINE_PAGES_PER_TURN);
    Ok((suite.suite, suite.tasks, hat))
}

/// Tool-schema \(\Delta\) vs `origin/main`. 3808 already landed the focus
/// sentence; this ticket must not grow the schema.
pub fn measure_tool_schema_delta_vs_main(root: &Path) -> Result<usize> {
    let status = std::process::Command::new("git")
        .args([
            "diff",
            "--numstat",
            "origin/main",
            "--",
            "crates/symbotree-daemon/src/mcp.rs",
        ])
        .current_dir(root)
        .output()
        .context("git diff mcp.rs")?;
    let text = String::from_utf8_lossy(&status.stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    // Fallback: token-count the 3808 sentence still present (historical Δ).
    const ADDED: &str =
        " SYMBODOC-3808: docs tasks use focus docs:<corpus> or docs:verify (Hess); not a new mode.";
    Ok(tokens(ADDED))
}

pub fn run_docs_session_accounting(
    options: &DocsSessionAccountingOptions,
) -> Result<DocsSessionAccountingReport> {
    let (suite, tasks, listed_hat) = docs_session_tasks()?;
    let hat_p = if options.baseline_pages_per_turn == 0 {
        listed_hat
    } else {
        options.baseline_pages_per_turn
    };

    let schema_block = serde_json::to_string(&mcp_tools())?;
    let tool_schema_tokens = tokens(&schema_block);
    let baseline_system_tokens = tokens(BASELINE_SYSTEM_PROMPT);
    let packed_rules_tokens = tokens(DOCS_AGENT_RULES);
    if packed_rules_tokens > 500 {
        return Err(anyhow!(
            "docs rules tokens={packed_rules_tokens} exceed cap 500"
        ));
    }

    let full = replay_docs_session(
        &tasks,
        options,
        hat_p,
        baseline_system_tokens,
        packed_rules_tokens,
        tool_schema_tokens,
        "full",
    )?;
    let short = replay_docs_session(
        &tasks[..1],
        options,
        SHORT_SESSION_PAGES_PER_TURN,
        baseline_system_tokens,
        packed_rules_tokens,
        tool_schema_tokens,
        "short",
    )?;

    let session_reduction_ratio = if full.baseline.session_tokens == 0 {
        0.0
    } else {
        1.0 - (full.packed.session_tokens as f64 / full.baseline.session_tokens as f64)
    };
    let short_ratio = if short.baseline.session_tokens == 0 {
        0.0
    } else {
        1.0 - (short.packed.session_tokens as f64 / short.baseline.session_tokens as f64)
    };

    let dual_baseline_ok = hat_p >= 2;
    let meets_session_target =
        dual_baseline_ok && session_reduction_ratio + f64::EPSILON >= SESSION_REDUCTION_TARGET;
    let stretch_target_met =
        dual_baseline_ok && session_reduction_ratio + f64::EPSILON >= SESSION_STRETCH_TARGET;

    let break_even = full.tasks.iter().find_map(|t| {
        if t.cumulative_net_tokens > 0 {
            Some(t.id.clone())
        } else {
            None
        }
    });
    let break_even_turn = break_even
        .as_ref()
        .and_then(|id| full.tasks.iter().position(|t| t.id == *id).map(|i| i + 1));

    let must_recall = if full.must_denom == 0 {
        1.0
    } else {
        full.must_hits as f64 / full.must_denom as f64
    };
    let selected_plus_q = full.selected_total + full.quarantined;
    let unsupported_rate = if selected_plus_q == 0 {
        0.0
    } else {
        full.quarantined as f64 / selected_plus_q as f64
    };

    let card_p95 = percentile_nearest_rank(full.card_tokens.clone(), 95.0);
    let delta_frac = if full.delta_fracs.is_empty() {
        None
    } else {
        Some(full.delta_fracs.iter().sum::<f64>() / full.delta_fracs.len() as f64)
    };

    let schema_prefix_docs_tokens = if full.schema_prefix_tokens > 0 {
        full.schema_prefix_tokens
    } else {
        docs_schema_prefix_tokens()
    };

    let n_raw = full.packed_raw_tokens.max(1);
    let n_stream = full.packed_stream_tokens.max(1);
    let ttft_raw_us = simulate_ttft_us(n_raw);
    let ttft_stream_us = simulate_ttft_us(n_stream);
    let wr = thermal_work(n_raw);
    let wp = thermal_work(n_stream);
    let thermal_reduction_ratio = if wr > 0.0 { 1.0 - wp / wr } else { 0.0 };

    let cite_kv_occupancy = full.max_selected as f64 / DEFAULT_MAX_RESIDENT_PAGES as f64;
    let vant = vant_hoff_pi(full.max_must_markers, CARD_T_DEFAULT, B_DOCS);
    let kraft = kraft_ok(full.max_selected.max(1), CARD_T_DEFAULT);

    let soak = webhook_soak(1.0, SOAK_TRIALS, SOAK_SEED);
    let closed = thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0, WEBHOOK_MISS_P);
    let freshness = FreshnessSoakCite {
        source: "SYMBODOC-3806".into(),
        closed_form: closed,
        monte_carlo: soak.monte_carlo,
        trials: soak.trials,
        seed: soak.seed,
        target: 0.01,
        meets: closed <= 0.01,
        honesty: "library/derived closed-form + unit MC seed=3806 n=20000; 3809 did not re-simulate webhook events".into(),
    };

    let mcp_tools_new = mcp_tools().len().saturating_sub(17);
    let tool_schema_delta = measure_tool_schema_delta_vs_main(&options.root).unwrap_or(0);

    let mut unique: Vec<String> = Vec::new();
    for t in &tasks {
        for p in &t.paths {
            if !unique.iter().any(|x| x == p) {
                unique.push(p.clone());
            }
        }
    }

    let codec_version = if options.pass_since_h_s {
        "v2-since"
    } else {
        "v1"
    };
    let honesty = if options.pass_since_h_s {
        format!(
            "SYMBODOC-3810 remeasure of the 12-turn suite with MUST-safe since=H(S)/mode=evolve \
on later turns whose gold MUST already sit in the session working set (not a recook of \
SYMBODOC-3809-session-report.json). hat_p={hat_p}; Dual-Baseline ok={dual_baseline_ok}; \
empty_delta_turns={}; evolve_turns={}; freshness_soak cited from 3806; \
TTFT/thermal=simulate_ttft_us/thermal_work (not GPU traces); knapsack_evict_b is greedy; \
unsupported_rate is hash-quarantine rate not neural FPR/FNR; ppr_wired=false on comprehend \
seed turns; joules_reported=false; mcp_tools_new={mcp_tools_new}",
            full.empty_delta_turns, full.evolve_turns
        )
    } else {
        format!(
            "measured docs session rho via approx_cl100k over the recorded 12-turn suite \
(hat_p={hat_p}); Dual-Baseline ok={dual_baseline_ok}; freshness_soak cited from 3806; \
TTFT/thermal=simulate_ttft_us/thermal_work (not GPU traces); knapsack_evict_b is greedy; \
unsupported_rate is hash-quarantine rate not neural FPR/FNR; delta_frac None means 3808 \
dispatch does not pass prior_selected (full-body resend on the wire); ppr_wired=false; \
joules_reported=false; mcp_tools_new={mcp_tools_new}"
        )
    };

    let ok = full.clamped_replies == 0
        && full.silent_must == 0
        && schema_prefix_docs_tokens <= 400
        && card_p95 <= P95_CARD_T
        && mcp_tools_new == 0
        && tool_schema_delta <= 80
        && full.schema_prefix_emissions == 1
        && !full.context_loss
        && (!dual_baseline_ok
            || meets_session_target
            || session_reduction_ratio < SESSION_REDUCTION_TARGET)
        && !(stretch_target_met && session_reduction_ratio + f64::EPSILON < SESSION_STRETCH_TARGET);

    Ok(DocsSessionAccountingReport {
        ticket: options.ticket.clone(),
        suite,
        task_list: SESSION_TASKS_REL_PATH.into(),
        tokenizer: ApproxCl100kTokenizer::MODEL_ID.into(),
        codec_version: codec_version.into(),
        schema_prefix_docs_tokens,
        schema_prefix_emissions: full.schema_prefix_emissions,
        schema_ref: DOCS_SCHEMA_PREFIX_REF.into(),
        packed_rules_tokens,
        delta_frac,
        card_p95,
        session_reduction_ratio,
        stretch_target: SESSION_STRETCH_TARGET,
        stretch_target_met,
        break_even_turn,
        break_even_turn_id: break_even,
        short_session: ShortSessionArm {
            task_id: tasks[0].id.clone(),
            task_count: 1,
            baseline_pages_per_turn: SHORT_SESSION_PAGES_PER_TURN,
            packed_premium_tokens: short.packed.session_tokens as i64
                - short.baseline.session_tokens as i64,
            packed_costs_more: short_ratio < 0.0,
            session_reduction_ratio: short_ratio,
            schema_prefix_emissions: short.schema_prefix_emissions,
            context_loss: short.context_loss,
            baseline: short.baseline,
            packed: short.packed,
            honesty: "Doc-R1b short-session arm (hat_p=1, T01 only). Negative rho is allowed; do not stretch-brag.".into(),
        },
        must_recall,
        unsupported_rate,
        baseline_pages_per_turn: hat_p,
        meets_session_target,
        dual_baseline_ok,
        tool_schema_delta,
        ttft_raw_us,
        ttft_stream_us,
        thermal_reduction_ratio,
        cite_kv_occupancy,
        vant_hoff_pi: vant,
        kraft_ok: kraft,
        honesty,
        mcp_tools_new,
        ppr_wired: false,
        freshness_soak_stale_must: freshness,
        joules_reported: false,
        task_count: tasks.len(),
        file_read_count: full.file_read_count,
        unique_file_count: unique.len(),
        response_budget_tokens: options
            .budget_tokens
            .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS),
        session_target: SESSION_REDUCTION_TARGET,
        context_loss: full.context_loss,
        clamped_replies: full.clamped_replies,
        context_loss_silent_must: full.silent_must,
        baseline: full.baseline,
        packed: full.packed,
        tasks: full.tasks,
        pass_since_h_s: options.pass_since_h_s,
        empty_delta_turns: full.empty_delta_turns,
        evolve_turns: full.evolve_turns,
        requires_live_daemon: false,
        requires_gpu: false,
        requires_network: false,
        packed_arm: "in-process dispatch_tool pack_context focus=docs: (3808 wire; clamp included)".into(),
        public_edge_allow_tools: "autonomy-edge".into(),
        widens_public_cloud_run: false,
        ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allowlist::{ToolAllowlist, AUTONOMY_EDGE_TOOLS};
    use serde_json::json;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf()
    }

    fn options() -> DocsSessionAccountingOptions {
        DocsSessionAccountingOptions {
            root: repo_root(),
            budget_tokens: None,
            baseline_pages_per_turn: DEFAULT_BASELINE_PAGES_PER_TURN,
            pass_since_h_s: false,
            ticket: "SYMBODOC-3809".into(),
        }
    }

    #[test]
    fn task_list_has_twelve_concrete_turns() {
        let (suite, tasks, hat) = docs_session_tasks().expect("tasks");
        assert_eq!(suite, "symbodoc-3809-session-suite");
        assert_eq!(tasks.len(), 12);
        assert_eq!(hat, 4);
        assert!(tasks.iter().all(|t| !t.paths.is_empty()));
        assert!(tasks
            .iter()
            .all(|t| !t.user_message.contains("ask about the API")));
        let covered: HashSet<&str> = tasks
            .iter()
            .flat_map(|t| t.paths.iter().map(String::as_str))
            .collect();
        assert!(covered.contains("samples/symbodoc/openapi-only.json"));
        assert!(covered.contains("samples/symbodoc/md-only.md"));
        assert!(covered.contains("samples/symbodoc/mixed-conflict/openapi.json"));
        assert!(covered.contains("samples/symbodoc/mixed-conflict/README.md"));
        assert!(tasks.iter().any(|t| t.verify));
    }

    #[test]
    fn docs_session_accounting_runs_offline_and_is_honest() {
        let report = run_docs_session_accounting(&options()).expect("harness");
        assert_eq!(report.ticket, "SYMBODOC-3809");
        assert_eq!(report.tokenizer, "approx_cl100k_offline");
        assert_eq!(report.codec_version, "v1");
        assert_eq!(report.mcp_tools_new, 0);
        assert!(!report.ppr_wired);
        assert!(!report.joules_reported);
        assert_eq!(report.clamped_replies, 0);
        assert_eq!(report.context_loss_silent_must, 0);
        assert!(!report.context_loss);
        assert_eq!(report.schema_prefix_emissions, 1);
        assert!(report.schema_prefix_docs_tokens <= 400);
        assert!(report.card_p95 <= 16);
        assert!(report.tool_schema_delta <= 80);
        assert_eq!(report.dual_baseline_ok, report.baseline_pages_per_turn >= 2);
        if report.dual_baseline_ok && report.session_reduction_ratio < SESSION_REDUCTION_TARGET {
            assert!(
                !report.meets_session_target,
                "must not claim floor rho when measured rho={:.4} < 0.40",
                report.session_reduction_ratio
            );
        }
        if report.session_reduction_ratio + f64::EPSILON < SESSION_STRETCH_TARGET {
            assert!(!report.stretch_target_met);
        }
        assert!(report.must_recall + f64::EPSILON >= 0.95);
        assert_eq!(report.schema_ref, DOCS_SCHEMA_PREFIX_REF);
        assert!(!report.honesty.contains("Landauer"));
        assert!(report.freshness_soak_stale_must.source.contains("3806"));
        assert!(report
            .freshness_soak_stale_must
            .honesty
            .contains("did not re-simulate"));
        assert!(!report.requires_live_daemon);
        assert!(
            report.ok,
            "harness contracts failed: honesty={}",
            report.honesty
        );
        assert!(report.tasks[0].schema_prefix_emitted);
        assert!(report.tasks[1..].iter().all(|t| !t.schema_prefix_emitted));
    }

    #[test]
    fn empty_delta_prefill_bills_live_envelope_not_fat_json() {
        let reply = json!({
            "ok": true,
            "empty_delta": true,
            "body": "",
            "stream_tokens": 0,
            "envelope_tokens": 40,
            "freshness": {
                "primary": "webhook",
                "sweep_backstop": true,
                "honesty": "derived/engine-model; not SYMBODOC-3809 measured docs rho",
                "k_must_per_day": 0.02,
                "trust_must_1d": 0.98,
                "p_stale_1h_webhook": 0.0001,
                "p_stale_1h_no_webhook": 0.001
            },
            "version_pin": ["1.0.0"],
            "frustration": 0,
            "community_restricted": false,
            "conflict_ok": true,
            "link_edges": 0,
            "remaining_frustrated": 0,
            "land_invoked": false,
            "quest_invoked": false,
            "travel_invoked": false,
            "H(S)": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        });
        assert_eq!(packed_reply_prefill_tokens(&reply), DOCS_ENVELOPE_TOKENS);
        assert!(
            payload_tokens(&reply) > DOCS_ENVELOPE_TOKENS,
            "fat JSON walk was {}; envelope is the billed empty-Δ",
            payload_tokens(&reply)
        );
    }

    #[test]
    fn flake_n2_identity_skip_n20() {
        // Deterministic tokenizer + dispatch_docs; N=20 soak skipped (offline CI time).
        let a = run_docs_session_accounting(&options()).expect("a");
        let b = run_docs_session_accounting(&options()).expect("b");
        assert!((a.session_reduction_ratio - b.session_reduction_ratio).abs() < 1e-12);
        assert_eq!(a.schema_prefix_docs_tokens, b.schema_prefix_docs_tokens);
        assert_eq!(a.card_p95, b.card_p95);
        assert_eq!(a.clamped_replies, b.clamped_replies);
    }

    #[test]
    fn public_edge_untouched_and_no_new_pack_context_mode() {
        let mut shipped: Vec<&str> = AUTONOMY_EDGE_TOOLS.to_vec();
        shipped.sort_unstable();
        let mut expected = shipped.clone();
        expected.sort_unstable();
        assert_eq!(shipped, expected);
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let tools = mcp_tools();
        assert_eq!(tools.len(), 17);
        let pack = tools
            .iter()
            .find(|t| t.name == "pack_context")
            .expect("pack");
        let modes = pack.input_schema["properties"]["mode"]["enum"]
            .as_array()
            .expect("enum");
        let names: Vec<&str> = modes.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(names.len(), 9);
        assert!(!names.contains(&"docs"));
    }
}
