//! AUTONOMY-1504: Bug & regression discovery for the durable self-heal queue.
//!
//! Aggregates heal candidates from soak failures, CI flakes, SAST findings,
//! ring-buffer anomalies, and failing tests. Each item is classified
//! (`bug_fix` / `performance_optimize` / `architectural_debt`) with
//! reproduction steps and an owning component. Bugs are first-class heal
//! candidates — not only performance opts. Deduplication is fingerprint-based
//! so benign noise does not enqueue duplicates.
//!
//! Queue discovery only — surgical heal/optimize is AUTONOMY-1505.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::info;

/// Schema version for the durable heal-queue JSON.
pub const HEAL_QUEUE_SCHEMA_VERSION: u32 = 1;

/// Ticket this queue satisfies.
pub const HEAL_QUEUE_TICKET: &str = "AUTONOMY-1504";

/// Default relative path for the durable queue artifact.
pub const DEFAULT_HEAL_QUEUE_PATH: &str = ".symbotree/heal-queue.json";

/// Relative path of the known-bug fixture used by [`inject_known_bug_fixture`].
pub const KNOWN_BUG_FIXTURE_PATH: &str = "samples/heal-queue/known_bug.rs";

/// Marker embedded in the known-bug fixture (DoD inject surface).
pub const KNOWN_BUG_MARKER: &str = "SYMBOTREE_AUTONOMY_1504_KNOWN_BUG";

/// Heal-item classification (AUTONOMY-1504).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealClass {
    BugFix,
    PerformanceOptimize,
    ArchitecturalDebt,
}

impl HealClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BugFix => "bug_fix",
            Self::PerformanceOptimize => "performance_optimize",
            Self::ArchitecturalDebt => "architectural_debt",
        }
    }
}

/// Provenance of a heal-queue item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealSource {
    SoakFailure,
    CiFlake,
    SastFinding,
    RingBufferAnomaly,
    FailingTest,
    BugFixture,
}

impl HealSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SoakFailure => "soak_failure",
            Self::CiFlake => "ci_flake",
            Self::SastFinding => "sast_finding",
            Self::RingBufferAnomaly => "ring_buffer_anomaly",
            Self::FailingTest => "failing_test",
            Self::BugFixture => "bug_fixture",
        }
    }
}

/// One durable self-heal queue item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealItem {
    pub id: String,
    pub fingerprint: String,
    pub classification: HealClass,
    pub source: HealSource,
    /// Owning first-party component (parser, cache, daemon, …).
    pub component: String,
    pub title: String,
    pub detail: String,
    pub reproduction: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub severity: String,
    pub status: String,
    pub enqueued_at: String,
}

/// Durable AUTONOMY-1504 self-heal queue.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealQueue {
    pub ticket: String,
    pub schema_version: u32,
    pub queue_path: String,
    pub items: Vec<HealItem>,
    /// Fingerprints observed during the last ingest (including rejected noise).
    #[serde(default)]
    pub rejected_noise: usize,
    pub ok: bool,
    pub detail: String,
}

impl HealQueue {
    pub fn empty(queue_path: impl Into<String>) -> Self {
        Self {
            ticket: HEAL_QUEUE_TICKET.into(),
            schema_version: HEAL_QUEUE_SCHEMA_VERSION,
            queue_path: queue_path.into(),
            items: Vec::new(),
            rejected_noise: 0,
            ok: true,
            detail: "empty heal queue".into(),
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn fingerprints(&self) -> BTreeSet<String> {
        self.items.iter().map(|i| i.fingerprint.clone()).collect()
    }
}

/// Options for ingest / inject operations.
#[derive(Debug, Clone, Default)]
pub struct HealQueueOptions {
    /// When true, persist the queue after mutations.
    pub persist: bool,
}

/// Load a durable heal queue from disk (or create an empty one).
pub fn load_heal_queue(queue_path: &Path) -> Result<HealQueue> {
    if !queue_path.exists() {
        return Ok(HealQueue::empty(queue_path.display().to_string()));
    }
    let text = fs::read_to_string(queue_path)
        .with_context(|| format!("reading heal queue {}", queue_path.display()))?;
    let mut queue: HealQueue = serde_json::from_str(&text)
        .with_context(|| format!("parsing heal queue {}", queue_path.display()))?;
    queue.queue_path = queue_path.display().to_string();
    Ok(queue)
}

/// Persist the heal queue atomically.
pub fn save_heal_queue(queue: &HealQueue, queue_path: &Path) -> Result<()> {
    if let Some(parent) = queue_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating heal-queue dir {}", parent.display()))?;
    }
    let payload = serde_json::to_string_pretty(queue)?;
    let tmp = queue_path.with_extension("json.tmp");
    fs::write(&tmp, payload.as_bytes())
        .with_context(|| format!("writing heal-queue temp {}", tmp.display()))?;
    fs::rename(&tmp, queue_path)
        .with_context(|| format!("renaming heal-queue to {}", queue_path.display()))?;
    Ok(())
}

/// Resolve the default queue path under `root` (honours `SYMBOTREE_HEAL_QUEUE`).
pub fn default_queue_path(root: &Path) -> PathBuf {
    if let Ok(path) = std::env::var("SYMBOTREE_HEAL_QUEUE") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_absolute() {
                return p;
            }
            return root.join(p);
        }
    }
    root.join(DEFAULT_HEAL_QUEUE_PATH)
}

fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_timestamp(secs)
}

fn format_timestamp(secs: u64) -> String {
    // YYYY-MM-DDTHH:MM:SSZ via civil arithmetic (no chrono dependency).
    const SECS_PER_DAY: u64 = 86_400;
    let days = secs / SECS_PER_DAY;
    let day_secs = secs % SECS_PER_DAY;
    let hour = day_secs / 3600;
    let min = (day_secs % 3600) / 60;
    let sec = day_secs % 60;
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Howard Hinnant civil-from-days (proleptic Gregorian).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

fn fingerprint_of(
    source: HealSource,
    component: &str,
    classification: HealClass,
    path: Option<&str>,
    title: &str,
) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        source.as_str(),
        component,
        classification.as_str(),
        path.unwrap_or(""),
        title
    )
}

#[allow(clippy::too_many_arguments)]
fn make_item(
    source: HealSource,
    component: impl Into<String>,
    classification: HealClass,
    title: impl Into<String>,
    detail: impl Into<String>,
    reproduction: Vec<String>,
    path: Option<String>,
    severity: impl Into<String>,
) -> HealItem {
    let component = component.into();
    let title = title.into();
    let fp = fingerprint_of(source, &component, classification, path.as_deref(), &title);
    // Stable id derived from fingerprint (no crypto dep in bootstrap).
    let id = format!("heal-{:016x}", fnv1a64(fp.as_bytes()));
    HealItem {
        id,
        fingerprint: fp,
        classification,
        source,
        component,
        title,
        detail: detail.into(),
        reproduction,
        path,
        severity: severity.into(),
        status: "pending".into(),
        enqueued_at: now_rfc3339(),
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// Enqueue `item` unless an identical fingerprint already exists.
///
/// Returns `true` when a new item was inserted.
pub fn enqueue_unique(queue: &mut HealQueue, item: HealItem) -> bool {
    if queue
        .items
        .iter()
        .any(|existing| existing.fingerprint == item.fingerprint)
    {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return false;
    }
    queue.items.push(item);
    queue.ok = true;
    queue.detail = format!("{} pending heal item(s)", queue.items.len());
    true
}

/// Infer owning component from a path / label heuristic.
pub fn infer_component(path: &str) -> String {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let mapping = [
        ("symbotree-parser", "parser"),
        ("symbotree-cache", "cache"),
        ("symbotree-stream", "stream"),
        ("symbotree-engine", "engine"),
        ("symbotree-decoder", "decoder"),
        ("symbotree-instrument", "instrument"),
        ("symbotree-bootstrap", "bootstrap"),
        ("symbotree-sast", "sast"),
        ("symbotree-quant", "quant"),
        ("symbotree-cli", "cli"),
        ("symbotree-daemon", "daemon"),
        ("symbotree-core", "core"),
        ("samples/sast", "sast"),
        ("samples/heal-queue", "bootstrap"),
        ("samples/instrument", "instrument"),
        ("soak", "daemon"),
        ("ring", "instrument"),
        ("telemetry", "instrument"),
    ];
    for (needle, component) in mapping {
        if lower.contains(needle) {
            return component.into();
        }
    }
    "bootstrap".into()
}

fn classify_sast_rule(rule_id: &str, level: &str) -> HealClass {
    let rule = rule_id.to_ascii_lowercase();
    let lvl = level.to_ascii_lowercase();
    if rule.contains("perf") || rule.contains("latency") || lvl == "note" {
        HealClass::PerformanceOptimize
    } else if rule.contains("debt") || rule.contains("architect") {
        HealClass::ArchitecturalDebt
    } else {
        // Security / correctness SAST hits are first-class bug-fix candidates.
        HealClass::BugFix
    }
}

fn is_benign_sast_level(level: &str) -> bool {
    matches!(level.to_ascii_lowercase().as_str(), "note" | "none")
}

/// Ingest a soak `summary.json` (AUTONOMY-1501 artifact shape).
pub fn ingest_soak_summary(queue: &mut HealQueue, summary: &Value) -> usize {
    let mut added = 0usize;
    let ok = summary.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    let exit_reason = summary
        .get("exit_reason")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let restart_count = summary
        .get("restart_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let inject_crash = summary
        .get("inject_crash")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    // Benign completed soaks do not enqueue.
    if ok && exit_reason == "completed" && restart_count == 0 && !inject_crash {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }

    let failed =
        !ok || matches!(
            exit_reason,
            "crash" | "max_restarts" | "probe_failed" | "timeout" | "error"
        ) || restart_count > 0
            || inject_crash;

    if !failed {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }

    let component = summary
        .get("component")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| "daemon".into());
    let title = format!("soak failure: {exit_reason} (restarts={restart_count})");
    let detail = format!(
        "AUTONOMY-1501 soak summary reported exit_reason={exit_reason} ok={ok} \
         restart_count={restart_count} inject_crash={inject_crash}"
    );
    let item = make_item(
        HealSource::SoakFailure,
        component,
        HealClass::BugFix,
        title,
        detail,
        vec![
            "Reproduce with: bash scripts/soak_runtime.sh --duration-seconds 60 --inject-crash"
                .into(),
            "Inspect artifacts/soak/summary.json and daemon.log for crash/restart evidence".into(),
            "Confirm /health probe failures and restart_count > 0".into(),
        ],
        Some("scripts/soak_runtime.sh".into()),
        if inject_crash || restart_count > 0 {
            "error"
        } else {
            "warning"
        },
    );
    if enqueue_unique(queue, item) {
        added += 1;
    }
    added
}

/// Ingest a CI flake / failure report JSON.
///
/// Expected shape:
/// ```json
/// { "flakes": [ { "job": "...", "test": "...", "component": "...",
///                 "flaky": true, "passed": false, "detail": "..." } ] }
/// ```
pub fn ingest_ci_report(queue: &mut HealQueue, report: &Value) -> usize {
    let mut added = 0usize;
    let flakes = report
        .get("flakes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if flakes.is_empty() {
        // Also accept a top-level single failure object.
        if let Some(obj) = report.as_object() {
            if obj.contains_key("test") || obj.contains_key("job") {
                added += ingest_one_ci_flake(queue, report);
            } else {
                queue.rejected_noise = queue.rejected_noise.saturating_add(1);
            }
        }
        return added;
    }
    for flake in flakes {
        added += ingest_one_ci_flake(queue, &flake);
    }
    added
}

fn ingest_one_ci_flake(queue: &mut HealQueue, flake: &Value) -> usize {
    let passed = flake
        .get("passed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let flaky = flake
        .get("flaky")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let noise = flake
        .get("benign")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || flake
            .get("noise")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

    // Benign / green CI noise does not enqueue.
    if noise || (passed && !flaky) {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }
    if passed && !flaky {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }

    let test = flake
        .get("test")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown_test");
    let job = flake.get("job").and_then(|v| v.as_str()).unwrap_or("ci");
    let component = flake
        .get("component")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| infer_component(test));
    let detail = flake
        .get("detail")
        .and_then(|v| v.as_str())
        .unwrap_or("CI flake / failure");
    let title = format!("CI {}: {test}", if flaky { "flake" } else { "failure" });
    let item = make_item(
        HealSource::CiFlake,
        component,
        HealClass::BugFix,
        title,
        detail,
        vec![
            format!("Re-run CI job `{job}` targeting test `{test}`"),
            "Compare flake retries; capture failing stdout/stderr".into(),
            "Confirm failure is reproducible outside the flake window".into(),
        ],
        Some(format!(".github/workflows/{job}")),
        if flaky { "warning" } else { "error" },
    );
    usize::from(enqueue_unique(queue, item))
}

/// Filename written beside `act.log` when a local CI run fails (MCPOPS-3001).
pub const LOCAL_CI_FAILURE_REPORT_NAME: &str = ".symbotree-local-ci-failure.json";

/// Inputs for [`build_local_ci_failure_report`] (MCPOPS-3001).
#[derive(Debug, Clone, Copy)]
pub struct LocalCiFailureInput<'a> {
    pub run_id: &'a str,
    pub repo: &'a str,
    pub git_ref: &'a str,
    pub workflow: &'a str,
    pub status: &'a str,
    pub conclusion: Option<&'a str>,
    pub exit_code: Option<i32>,
    pub commit_sha: &'a str,
    pub log_excerpt: &'a str,
}

/// Build a durable local-CI failure report (ci_report-compatible + run metadata).
///
/// When `log_excerpt` contains act lines like `Failure - <Job>`, one flake is
/// emitted per distinct job name; otherwise a single flake keyed by `run_id`.
pub fn build_local_ci_failure_report(input: &LocalCiFailureInput<'_>) -> Value {
    let mut flakes = Vec::new();
    let mut seen = BTreeSet::new();
    for line in input.log_excerpt.lines() {
        if let Some(job) = parse_act_failure_job(line) {
            if seen.insert(job.clone()) {
                flakes.push(serde_json::json!({
                    "job": input.workflow,
                    "test": job,
                    "component": "ciops",
                    "flaky": false,
                    "passed": false,
                    "detail": format!("local CI {} failed job {job}", input.run_id),
                }));
            }
        }
    }
    if flakes.is_empty() {
        flakes.push(serde_json::json!({
            "job": input.workflow,
            "test": input.run_id,
            "component": "ciops",
            "flaky": false,
            "passed": false,
            "detail": truncate_detail(input.log_excerpt, 1500),
        }));
    }
    serde_json::json!({
        "run_id": input.run_id,
        "repo": input.repo,
        "ref": input.git_ref,
        "workflow": input.workflow,
        "status": input.status,
        "conclusion": input.conclusion,
        "exit_code": input.exit_code,
        "commit_sha": input.commit_sha,
        "log_excerpt": truncate_detail(input.log_excerpt, 8000),
        "flakes": flakes,
    })
}

fn parse_act_failure_job(line: &str) -> Option<String> {
    const MARKER: &str = "Failure - ";
    let idx = line.find(MARKER)?;
    let rest = line[idx + MARKER.len()..].trim();
    if rest.is_empty() {
        return None;
    }
    let name = rest
        .split(['|', '\t'])
        .next()
        .unwrap_or(rest)
        .trim()
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn truncate_detail(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.len() <= max {
        return t.to_string();
    }
    t[t.len() - max..].to_string()
}

/// Ingest a local CI failure report produced by [`build_local_ci_failure_report`].
///
/// Success / cancelled conclusions are treated as noise. Failed runs enqueue
/// via [`ingest_ci_report`] (`HealSource::CiFlake`).
pub fn ingest_local_ci_failure(queue: &mut HealQueue, report: &Value) -> usize {
    let conclusion = report
        .get("conclusion")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let status = report.get("status").and_then(|v| v.as_str()).unwrap_or("");
    let failed = conclusion == "failure"
        || status == "failed"
        || report
            .get("exit_code")
            .and_then(|v| v.as_i64())
            .is_some_and(|c| c != 0);
    if !failed || conclusion == "success" || conclusion == "cancelled" || status == "cancelled" {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }
    ingest_ci_report(queue, report)
}

/// Ingest SAST findings from a SARIF document or a `{ "findings": [...] }` JSON.
pub fn ingest_sast_findings(queue: &mut HealQueue, doc: &Value) -> usize {
    let mut added = 0usize;
    if let Some(runs) = doc.get("runs").and_then(|v| v.as_array()) {
        for run in runs {
            let results = run
                .get("results")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for result in results {
                added += ingest_one_sast_result(queue, &result);
            }
        }
        return added;
    }
    if let Some(findings) = doc.get("findings").and_then(|v| v.as_array()) {
        for finding in findings {
            added += ingest_one_sast_finding_obj(queue, finding);
        }
        return added;
    }
    queue.rejected_noise = queue.rejected_noise.saturating_add(1);
    0
}

fn ingest_one_sast_result(queue: &mut HealQueue, result: &Value) -> usize {
    let rule_id = result
        .get("ruleId")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let level = result
        .get("level")
        .and_then(|v| v.as_str())
        .unwrap_or("warning");
    if is_benign_sast_level(level) {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }
    let message = result
        .get("message")
        .and_then(|m| m.get("text"))
        .and_then(|v| v.as_str())
        .or_else(|| result.get("message").and_then(|v| v.as_str()))
        .unwrap_or(rule_id);
    let path = result
        .pointer("/locations/0/physicalLocation/artifactLocation/uri")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let component = infer_component(&path);
    let classification = classify_sast_rule(rule_id, level);
    let title = format!("SAST {rule_id} @ {path}");
    let item = make_item(
        HealSource::SastFinding,
        component,
        classification,
        title,
        message,
        vec![
            format!("Run: symbotree scan --fail-on-findings {path}"),
            format!("Confirm SARIF ruleId={rule_id} level={level}"),
            "Attach owning component from path heuristic / architect inventory".into(),
        ],
        if path.is_empty() { None } else { Some(path) },
        level,
    );
    usize::from(enqueue_unique(queue, item))
}

fn ingest_one_sast_finding_obj(queue: &mut HealQueue, finding: &Value) -> usize {
    let rule_id = finding
        .get("rule_id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let severity = finding
        .get("severity")
        .and_then(|v| v.as_str())
        .unwrap_or("error");
    if is_benign_sast_level(severity) {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }
    let path = finding
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let message = finding
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or(rule_id);
    let component = finding
        .get("component")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| infer_component(&path));
    let classification = classify_sast_rule(rule_id, severity);
    let title = format!("SAST {rule_id} @ {path}");
    let item = make_item(
        HealSource::SastFinding,
        component,
        classification,
        title,
        message,
        vec![
            format!("Run: symbotree scan --fail-on-findings {path}"),
            format!("Inspect matched_name / node_hash for {rule_id}"),
            "Classify as bug-fix when severity is error/warning".into(),
        ],
        if path.is_empty() { None } else { Some(path) },
        severity,
    );
    usize::from(enqueue_unique(queue, item))
}

/// Ingest INSTRUMENT-604 ring-buffer / telemetry.jsonl anomalies.
///
/// Accepts a JSON array of events, `{ "events": [...] }`, or JSONL text
/// already parsed into a `Value::Array`.
pub fn ingest_telemetry_events(queue: &mut HealQueue, doc: &Value) -> usize {
    let events = if let Some(arr) = doc.as_array() {
        arr.clone()
    } else if let Some(arr) = doc.get("events").and_then(|v| v.as_array()) {
        arr.clone()
    } else if doc.is_object() {
        vec![doc.clone()]
    } else {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    };

    let mut added = 0usize;
    for event in events {
        added += ingest_one_telemetry_event(queue, &event);
    }
    added
}

fn ingest_one_telemetry_event(queue: &mut HealQueue, event: &Value) -> usize {
    let kind = event.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let spike = event
        .get("spike")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let frozen = event
        .get("frozen_unoptimizable")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let is_anomaly = matches!(
        kind,
        "stage4_deny"
            | "Stage4Deny"
            | "smt_timeout"
            | "SmtTimeout"
            | "cascading_constraint_fallback"
            | "CascadingConstraintFallback"
            | "staleness_orphan"
            | "StalenessOrphan"
            | "h_node_failure"
            | "HNodeFailure"
    ) || (matches!(kind, "execution_latency" | "ExecutionLatency") && spike)
        || frozen;

    // Benign latency samples / empty kinds are noise.
    if !is_anomaly {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }

    let path = event
        .get("path")
        .and_then(|v| v.as_str())
        .or_else(|| event.get("ast_path").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    let detail = event.get("detail").and_then(|v| v.as_str()).unwrap_or(kind);
    let node_hash = event
        .get("node_hash")
        .and_then(|v| v.as_str())
        .or_else(|| {
            event
                .get("node_hash")
                .and_then(|v| v.get("0"))
                .and_then(|v| v.as_str())
        })
        .unwrap_or("");
    let component = infer_component(if path.is_empty() { "instrument" } else { &path });
    let classification = if matches!(
        kind,
        "execution_latency" | "ExecutionLatency" | "smt_timeout" | "SmtTimeout"
    ) {
        HealClass::PerformanceOptimize
    } else {
        HealClass::BugFix
    };
    let title = format!("ring-buffer anomaly: {kind}");
    let item = make_item(
        HealSource::RingBufferAnomaly,
        component,
        classification,
        title,
        detail,
        vec![
            "Drain via MCP list_telemetry_events / drain_probe_telemetry".into(),
            format!("Locate H_node={node_hash} path={path}"),
            "Confirm Stage4/staleness/h_node_failure is reproducible under soak".into(),
        ],
        if path.is_empty() { None } else { Some(path) },
        if frozen { "error" } else { "warning" },
    );
    usize::from(enqueue_unique(queue, item))
}

/// Ingest a failing-test report JSON.
///
/// Expected shape:
/// ```json
/// { "tests": [ { "name": "...", "passed": false, "component": "...",
///                "detail": "..." } ] }
/// ```
pub fn ingest_test_report(queue: &mut HealQueue, report: &Value) -> usize {
    let tests = report
        .get("tests")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_else(|| {
            if report.get("name").is_some() {
                vec![report.clone()]
            } else {
                Vec::new()
            }
        });
    if tests.is_empty() {
        queue.rejected_noise = queue.rejected_noise.saturating_add(1);
        return 0;
    }
    let mut added = 0usize;
    for test in tests {
        let passed = test
            .get("passed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let noise = test
            .get("benign")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if passed || noise {
            queue.rejected_noise = queue.rejected_noise.saturating_add(1);
            continue;
        }
        let name = test
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown_test");
        let component = test
            .get("component")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| infer_component(name));
        let detail = test
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("test failed");
        let path = test
            .get("path")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let item = make_item(
            HealSource::FailingTest,
            component,
            HealClass::BugFix,
            format!("failing test: {name}"),
            detail,
            vec![
                format!("cargo test {name} -- --nocapture"),
                "Capture assertion diff and owning crate from test path".into(),
                "Enqueue as bug-fix heal candidate (first-class)".into(),
            ],
            path,
            "error",
        );
        if enqueue_unique(queue, item) {
            added += 1;
        }
    }
    added
}

/// Inject the AUTONOMY-1504 known-bug fixture as a heal-queue item.
///
/// DoD: enqueues a heal item with owning component + reproduction steps.
pub fn inject_known_bug_fixture(queue: &mut HealQueue, root: &Path) -> Result<HealItem> {
    let fixture = root.join(KNOWN_BUG_FIXTURE_PATH);
    if !fixture.is_file() {
        bail!(
            "known-bug fixture missing: {} (expected under repo root)",
            fixture.display()
        );
    }
    let source = fs::read_to_string(&fixture)
        .with_context(|| format!("reading known-bug fixture {}", fixture.display()))?;
    if !source.contains(KNOWN_BUG_MARKER) {
        bail!(
            "known-bug fixture does not contain marker {KNOWN_BUG_MARKER}: {}",
            fixture.display()
        );
    }

    let component = "bootstrap";
    let title = format!("known bug fixture: {KNOWN_BUG_MARKER}");
    let item = make_item(
        HealSource::BugFixture,
        component,
        HealClass::BugFix,
        title,
        format!(
            "Injected AUTONOMY-1504 known-bug fixture containing {KNOWN_BUG_MARKER}. \
             Deliberate off-by-one in samples/heal-queue/known_bug.rs for self-heal queue DoD."
        ),
        vec![
            format!("Inspect fixture: {KNOWN_BUG_FIXTURE_PATH}"),
            format!("Confirm marker `{KNOWN_BUG_MARKER}` is present"),
            "symbotree heal-queue --inject-bug --require-dod".into(),
            "Query via MCP list_heal_queue and verify component=bootstrap".into(),
        ],
        Some(KNOWN_BUG_FIXTURE_PATH.into()),
        "error",
    );
    let cloned = item.clone();
    if !enqueue_unique(queue, item) {
        // Already present — still return the existing item for DoD checks.
        if let Some(existing) = queue
            .items
            .iter()
            .find(|i| i.fingerprint == cloned.fingerprint)
        {
            return Ok(existing.clone());
        }
    }
    Ok(cloned)
}

/// Aggregate ingest from optional on-disk source artifacts.
#[derive(Debug, Clone, Default)]
pub struct HealIngestPaths {
    pub soak_summary: Option<PathBuf>,
    pub ci_report: Option<PathBuf>,
    pub local_ci_report: Option<PathBuf>,
    pub sast_doc: Option<PathBuf>,
    pub telemetry: Option<PathBuf>,
    pub test_report: Option<PathBuf>,
}

/// Read a JSON or JSONL file into a [`Value`].
fn read_json_or_jsonl(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("reading heal ingest source {}", path.display()))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        bail!("empty heal ingest source {}", path.display());
    }
    // Prefer single JSON document; fall back to JSONL → array.
    match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => Ok(v),
        Err(_) => {
            let mut events = Vec::new();
            for (idx, line) in trimmed.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let v: Value = serde_json::from_str(line).with_context(|| {
                    format!("parsing JSONL line {} of {}", idx + 1, path.display())
                })?;
                events.push(v);
            }
            Ok(Value::Array(events))
        }
    }
}

/// Run a full ingest pass (optionally injecting the known-bug fixture).
pub fn run_heal_queue_ingest(
    root: &Path,
    queue_path: &Path,
    paths: &HealIngestPaths,
    inject_bug: bool,
    options: &HealQueueOptions,
) -> Result<HealQueue> {
    let mut queue = load_heal_queue(queue_path)?;
    let before = queue.len();

    if let Some(path) = &paths.soak_summary {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_soak_summary(&mut queue, &doc);
    }
    if let Some(path) = &paths.ci_report {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_ci_report(&mut queue, &doc);
    }
    if let Some(path) = &paths.local_ci_report {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_local_ci_failure(&mut queue, &doc);
    }
    if let Some(path) = &paths.sast_doc {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_sast_findings(&mut queue, &doc);
    }
    if let Some(path) = &paths.telemetry {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_telemetry_events(&mut queue, &doc);
    }
    if let Some(path) = &paths.test_report {
        let doc = read_json_or_jsonl(path)?;
        let _ = ingest_test_report(&mut queue, &doc);
    }
    if inject_bug {
        let _item = inject_known_bug_fixture(&mut queue, root)?;
    }

    let added = queue.len().saturating_sub(before);
    queue.detail = format!(
        "ingest complete: +{added} item(s), total={}, rejected_noise={}",
        queue.len(),
        queue.rejected_noise
    );
    queue.ok = true;

    if options.persist {
        save_heal_queue(&queue, queue_path)?;
    }

    info!(
        path = %queue_path.display(),
        total = queue.len(),
        added,
        rejected_noise = queue.rejected_noise,
        "heal queue ingest"
    );
    Ok(queue)
}

/// AUTONOMY-1504 DoD assertions.
pub fn assert_heal_queue_dod(queue: &HealQueue) -> Result<()> {
    if queue.schema_version != HEAL_QUEUE_SCHEMA_VERSION {
        bail!(
            "heal queue schema_version={} (expected {HEAL_QUEUE_SCHEMA_VERSION})",
            queue.schema_version
        );
    }
    if queue.ticket != HEAL_QUEUE_TICKET {
        bail!(
            "heal queue ticket={} (expected {HEAL_QUEUE_TICKET})",
            queue.ticket
        );
    }
    let bug = queue.items.iter().find(|i| {
        i.source == HealSource::BugFixture
            && i.classification == HealClass::BugFix
            && i.path.as_deref() == Some(KNOWN_BUG_FIXTURE_PATH)
    });
    let Some(bug) = bug else {
        bail!("DoD: known-bug fixture heal item missing from queue");
    };
    if bug.component.trim().is_empty() {
        bail!("DoD: known-bug heal item missing owning component");
    }
    if bug.reproduction.is_empty() {
        bail!("DoD: known-bug heal item missing reproduction steps");
    }
    if !queue
        .items
        .iter()
        .any(|i| i.classification == HealClass::BugFix)
    {
        bail!("DoD: bugs must be first-class heal candidates");
    }
    // Fingerprints must be unique (no duplicate enqueues).
    let fps = queue.fingerprints();
    if fps.len() != queue.items.len() {
        bail!("DoD: duplicate fingerprints present in heal queue");
    }
    Ok(())
}

/// Convenience: build a DoD-satisfying queue under `root` using sample fixtures.
pub fn build_heal_queue_dod_demo(root: &Path, queue_path: &Path) -> Result<HealQueue> {
    let samples = root.join("samples/heal-queue");
    let paths = HealIngestPaths {
        soak_summary: Some(samples.join("soak_failure_summary.json")),
        ci_report: Some(samples.join("ci_flake_report.json")),
        local_ci_report: None,
        sast_doc: Some(samples.join("sast_findings.json")),
        telemetry: Some(samples.join("telemetry_anomalies.jsonl")),
        test_report: Some(samples.join("failing_tests.json")),
    };
    let options = HealQueueOptions { persist: true };
    let queue = run_heal_queue_ingest(root, queue_path, &paths, true, &options)?;
    // Re-ingest benign noise + same sources → no duplicate growth.
    let benign = samples.join("benign_noise.json");
    if benign.is_file() {
        let mut q = queue.clone();
        let doc = read_json_or_jsonl(&benign)?;
        let _ = ingest_ci_report(&mut q, &doc);
        let _ = ingest_soak_summary(&mut q, &doc);
        let _ = ingest_telemetry_events(&mut q, &doc);
        let again = run_heal_queue_ingest(root, queue_path, &paths, true, &options)?;
        if again.len() != queue.len() {
            bail!(
                "benign/re-ingest must not grow queue (before={}, after={})",
                queue.len(),
                again.len()
            );
        }
        let _ = q;
    }
    assert_heal_queue_dod(&queue)?;
    Ok(queue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fingerprint_dedupes() {
        let mut q = HealQueue::empty("/tmp/q.json");
        let a = make_item(
            HealSource::FailingTest,
            "parser",
            HealClass::BugFix,
            "failing test: t",
            "d",
            vec!["repro".into()],
            None,
            "error",
        );
        let b = a.clone();
        assert!(enqueue_unique(&mut q, a));
        assert!(!enqueue_unique(&mut q, b));
        assert_eq!(q.len(), 1);
        assert_eq!(q.rejected_noise, 1);
    }

    #[test]
    fn benign_soak_does_not_enqueue() {
        let mut q = HealQueue::empty("/tmp/q.json");
        let summary = json!({
            "ok": true,
            "exit_reason": "completed",
            "restart_count": 0,
            "inject_crash": false
        });
        assert_eq!(ingest_soak_summary(&mut q, &summary), 0);
        assert!(q.is_empty());
    }

    #[test]
    fn soak_crash_enqueues_bug_fix() {
        let mut q = HealQueue::empty("/tmp/q.json");
        let summary = json!({
            "ok": false,
            "exit_reason": "crash",
            "restart_count": 2,
            "inject_crash": true,
            "component": "daemon"
        });
        assert_eq!(ingest_soak_summary(&mut q, &summary), 1);
        assert_eq!(q.items[0].classification, HealClass::BugFix);
        assert_eq!(q.items[0].component, "daemon");
        assert!(!q.items[0].reproduction.is_empty());
    }

    #[test]
    fn timestamp_formats() {
        let ts = format_timestamp(0);
        assert_eq!(ts, "1970-01-01T00:00:00Z");
    }

    #[test]
    fn local_ci_failure_enqueues_ci_flake() {
        let mut queue = HealQueue::empty("/tmp/heal-queue-local-ci.json");
        let report = build_local_ci_failure_report(&LocalCiFailureInput {
            run_id: "lci-test",
            repo: "org/repo",
            git_ref: "main",
            workflow: "ci.yml",
            status: "failed",
            conclusion: Some("failure"),
            exit_code: Some(1),
            commit_sha: "abc",
            log_excerpt: "[CI/Rust Format]   ❌  Failure - Rust Format\nother",
        });
        assert_eq!(ingest_local_ci_failure(&mut queue, &report), 1);
        assert!(queue
            .items
            .iter()
            .any(|i| i.source == HealSource::CiFlake && i.title.contains("Rust Format")));
    }

    #[test]
    fn local_ci_success_is_noise() {
        let mut queue = HealQueue::empty("/tmp/heal-queue-local-ci-ok.json");
        let report = json!({
            "run_id": "lci-ok",
            "status": "completed",
            "conclusion": "success",
            "exit_code": 0,
            "flakes": [{
                "job": "ci.yml",
                "test": "lci-ok",
                "passed": false,
                "flaky": false
            }]
        });
        assert_eq!(ingest_local_ci_failure(&mut queue, &report), 0);
        assert_eq!(queue.len(), 0);
        assert!(queue.rejected_noise >= 1);
    }
}
