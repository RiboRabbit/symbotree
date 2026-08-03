//! `symbotree-session-accounting` — CTXPACK-1802 offline session token report.
//!
//! Replays the documented benchmark task list
//! (`samples/benchmark/session/session-tasks.json`) as a raw-read baseline
//! session and a `pack_context` packed session, then prints the JSON report
//! (`session_reduction_ratio`, the turn-billed ratio, and the per-file
//! STREAM-304 numbers). Exits non-zero when the CTXPACK-1800 DoD is missed.
//!
//! This is a measurement harness, not a service: it never opens a socket,
//! never contacts the public Cloud Run edge, and needs no GPU.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-session-accounting -- \
//!     --root . --report /tmp/ctxpack-1802-session.json
//! ```

use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::session_accounting::{
    run_session_accounting, SessionAccountingOptions, SESSION_REDUCTION_TARGET,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-session-accounting",
    about = "CTXPACK-1802 session token accounting (packed vs raw-read baseline)",
    long_about = "Offline session-level token accounting for the CTXPACK-1800 \
epic. Reuses the STREAM-304 approx_cl100k tokenizer and benchmark fixtures, \
drives pack_context through the real MCP dispatch point (response budget \
clamp included), and reports session_reduction_ratio against the >=40% DoD \
alongside the per-file STREAM-304 >=75% numbers. No GPU, no network, no live \
daemon."
)]
struct Cli {
    /// Repository root used to resolve benchmark fixture paths
    #[arg(long, default_value = ".")]
    root: PathBuf,

    /// SQLite AST cache path (default: a scratch cache under the temp dir)
    #[arg(long)]
    cache: Option<String>,

    /// STREAM-302 percentile cutoff handed to pack_context
    #[arg(long)]
    threshold: Option<f64>,

    /// Per-call response budget (default: the daemon-wide budget)
    #[arg(long)]
    budget_tokens: Option<usize>,

    /// Also write the JSON report to this path
    #[arg(long)]
    report: Option<PathBuf>,

    /// Print a one-line summary instead of the full JSON report
    #[arg(long)]
    summary: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let defaults = SessionAccountingOptions::default();
    let scratch =
        std::env::temp_dir().join(format!("symbotree-ctxpack-1802-{}.db", std::process::id()));
    let options = SessionAccountingOptions {
        root: cli.root,
        cache: Some(
            cli.cache
                .unwrap_or_else(|| scratch.to_string_lossy().into_owned()),
        ),
        threshold: cli.threshold.unwrap_or(defaults.threshold),
        budget_tokens: cli.budget_tokens,
    };

    let report = run_session_accounting(&options)?;
    if cli.summary {
        println!(
            "session_reduction_ratio={:.4} billed={:.4} file_min={:.4} \
context_loss={} ok={}",
            report.session_reduction_ratio,
            report.billed_prompt_reduction_ratio,
            report.stream_304.min_file_reduction_ratio,
            report.context_loss,
            report.ok
        );
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    if let Some(path) = cli.report.as_ref() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(path, serde_json::to_string_pretty(&report)? + "\n")?;
    }
    let _ = std::fs::remove_file(&scratch);

    if !report.ok {
        anyhow::bail!(
            "CTXPACK-1802 DoD missed: session_reduction_ratio={:.4} (target {:.2}), \
context_loss={}, file_target_met={}",
            report.session_reduction_ratio,
            SESSION_REDUCTION_TARGET,
            report.context_loss,
            report.stream_304.meets_file_target
        );
    }
    Ok(())
}
