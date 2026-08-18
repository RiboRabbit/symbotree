//! `symbotree-symbodoc-session-accounting` — SYMBODOC-3809/3810 offline docs ρ.
//!
//! Replays `samples/symbodoc/session/session-tasks.json` as a naive multi-page
//! baseline versus `pack_context` `focus=docs:` (3808 wire). Writes the
//! committed report JSON. Not an MCP tool (`mcp_tools_new=0`).
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-symbodoc-session-accounting -- \
//!     --root . --report docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json
//! cargo run -p symbotree-daemon --bin symbotree-symbodoc-session-accounting -- \
//!     --root . --since-h-s --ticket SYMBODOC-3810 \
//!     --report docs/project-files/17-symbodoc/SYMBODOC-3810-session-report.json
//! ```

use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::symbodoc_session::{
    run_docs_session_accounting, DocsSessionAccountingOptions, SESSION_REDUCTION_TARGET,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-symbodoc-session-accounting",
    about = "SYMBODOC-3809/3810 docs session token accounting (packed vs multi-page baseline)",
    long_about = "Offline session-level token accounting for SymboDoc. Reuses \
approx_cl100k, docs_pack / dispatch_docs (focus=docs:), and Dual-Baseline \
honesty. --since-h-s is the 3810 MUST-safe evolve lever (new JSON only; never \
rewrites SYMBODOC-3809-session-report.json). No GPU, no network, no live \
daemon, no new MCP tool."
)]
struct Cli {
    /// Repository root used to resolve samples/symbodoc paths
    #[arg(long, default_value = ".")]
    root: PathBuf,

    /// Dual-Baseline pages/turn (default 4)
    #[arg(long)]
    pages_per_turn: Option<usize>,

    /// Per-call response budget (default: daemon-wide clamp)
    #[arg(long)]
    budget_tokens: Option<usize>,

    /// Also write the JSON report to this path
    #[arg(long)]
    report: Option<PathBuf>,

    /// Print a one-line summary instead of the full JSON report
    #[arg(long)]
    summary: bool,

    /// SYMBODOC-3810: pass since=H(S) / mode=evolve on later gold-covered turns
    #[arg(long, default_value_t = false)]
    since_h_s: bool,

    /// Report ticket stamp (default SYMBODOC-3809)
    #[arg(long, default_value = "SYMBODOC-3809")]
    ticket: String,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let defaults = DocsSessionAccountingOptions::default();
    let options = DocsSessionAccountingOptions {
        root: cli.root,
        budget_tokens: cli.budget_tokens,
        baseline_pages_per_turn: cli
            .pages_per_turn
            .unwrap_or(defaults.baseline_pages_per_turn),
        pass_since_h_s: cli.since_h_s,
        ticket: cli.ticket,
    };

    let report = run_docs_session_accounting(&options)?;
    if cli.summary {
        println!(
            "rho={:.4} hat_p={} S={} card_p95={} dual_baseline_ok={} \
meets_floor={} stretch={} short_rho={:.4} empty_delta={} evolve={} ok={}",
            report.session_reduction_ratio,
            report.baseline_pages_per_turn,
            report.schema_prefix_docs_tokens,
            report.card_p95,
            report.dual_baseline_ok,
            report.meets_session_target,
            report.stretch_target_met,
            report.short_session.session_reduction_ratio,
            report.empty_delta_turns,
            report.evolve_turns,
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

    if !report.ok {
        anyhow::bail!(
            "{} harness contracts missed: rho={:.4} (floor {:.2} when hat_p>=2), \
ok=false honesty={}",
            report.ticket,
            report.session_reduction_ratio,
            SESSION_REDUCTION_TARGET,
            report.honesty
        );
    }
    Ok(())
}
