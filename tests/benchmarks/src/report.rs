//! Markdown report + aggregate metrics for QA-1202.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ScenarioResult {
    pub id: String,
    pub category: String,
    pub language: String,
    pub path: String,
    pub pass_at_1: bool,
    pub syntax_error: bool,
    pub latency_ms: f64,
    pub replaced: u64,
    pub reparsed_ok: bool,
    pub compile_ok: Option<bool>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchMetrics {
    pub scenario_count: usize,
    pub pass_at_1_successes: usize,
    pub pass_at_1_rate_pct: f64,
    pub syntax_errors: usize,
    pub syntax_error_rate_pct: f64,
    pub mean_time_to_patch_ms: f64,
    pub p50_time_to_patch_ms: f64,
    pub p95_time_to_patch_ms: f64,
    pub max_time_to_patch_ms: f64,
}

impl BenchMetrics {
    pub fn from_results(results: &[ScenarioResult]) -> Self {
        let n = results.len();
        let pass_at_1_successes = results.iter().filter(|r| r.pass_at_1).count();
        let syntax_errors = results.iter().filter(|r| r.syntax_error).count();
        let mut latencies: Vec<f64> = results.iter().map(|r| r.latency_ms).collect();
        latencies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mean = if n == 0 {
            0.0
        } else {
            latencies.iter().sum::<f64>() / n as f64
        };
        Self {
            scenario_count: n,
            pass_at_1_successes,
            pass_at_1_rate_pct: pct(pass_at_1_successes, n),
            syntax_errors,
            syntax_error_rate_pct: pct(syntax_errors, n),
            mean_time_to_patch_ms: mean,
            p50_time_to_patch_ms: percentile(&latencies, 0.50),
            p95_time_to_patch_ms: percentile(&latencies, 0.95),
            max_time_to_patch_ms: latencies.last().copied().unwrap_or(0.0),
        }
    }

    /// DoD gate: Syntax Error Rate must be 0%.
    pub fn syntax_error_rate_is_zero(&self) -> bool {
        self.syntax_errors == 0 && self.syntax_error_rate_pct == 0.0
    }
}

fn pct(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        (num as f64) * 100.0 / (den as f64)
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Render the evaluation suite as a Markdown benchmark report.
pub fn render_markdown(metrics: &BenchMetrics, results: &[ScenarioResult]) -> String {
    let mut out = String::new();
    out.push_str("# QA-1202 Agentic Evaluation Benchmark Report\n\n");
    out.push_str(
        "Synthetic multi-language (Python / C++ / Go) regression testbed measuring \
         agentic AST surgery through Symbotree decoder / CLI-1101 patch surfaces.\n\n",
    );
    out.push_str("## Aggregate Metrics\n\n");
    out.push_str("| Metric | Value |\n");
    out.push_str("| --- | ---: |\n");
    out.push_str(&format!("| Scenarios | {} |\n", metrics.scenario_count));
    out.push_str(&format!(
        "| Pass@1 Success Rate | {:.2}% ({}/{}) |\n",
        metrics.pass_at_1_rate_pct, metrics.pass_at_1_successes, metrics.scenario_count
    ));
    out.push_str(&format!(
        "| Syntax Error Rate | {:.2}% ({}/{}) |\n",
        metrics.syntax_error_rate_pct, metrics.syntax_errors, metrics.scenario_count
    ));
    out.push_str(&format!(
        "| Time-to-Patch Latency (mean) | {:.3} ms |\n",
        metrics.mean_time_to_patch_ms
    ));
    out.push_str(&format!(
        "| Time-to-Patch Latency (p50) | {:.3} ms |\n",
        metrics.p50_time_to_patch_ms
    ));
    out.push_str(&format!(
        "| Time-to-Patch Latency (p95) | {:.3} ms |\n",
        metrics.p95_time_to_patch_ms
    ));
    out.push_str(&format!(
        "| Time-to-Patch Latency (max) | {:.3} ms |\n\n",
        metrics.max_time_to_patch_ms
    ));

    let syntax_gate = if metrics.syntax_error_rate_is_zero() {
        "PASS — 0% Syntax Error Rate"
    } else {
        "FAIL — non-zero Syntax Error Rate"
    };
    out.push_str(&format!("**DoD gate:** {syntax_gate}\n\n"));

    out.push_str("## Per-Scenario Results\n\n");
    out.push_str("| ID | Category | Lang | Pass@1 | Syntax Err | Latency (ms) | Detail |\n");
    out.push_str("| --- | --- | --- | ---: | ---: | ---: | --- |\n");
    for r in results {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {:.3} | {} |\n",
            r.id,
            r.category,
            r.language,
            if r.pass_at_1 { "✓" } else { "✗" },
            if r.syntax_error { "yes" } else { "no" },
            r.latency_ms,
            r.detail.replace('|', "\\|"),
        ));
    }
    out.push('\n');
    out
}

/// Default report path under the workspace `target/` directory.
pub fn default_report_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/qa-1202-agentic-eval-report.md")
}

pub fn write_report(path: &Path, markdown: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, markdown)
}
