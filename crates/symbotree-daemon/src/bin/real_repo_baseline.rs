//! `symbotree-real-repo-baseline` — CTXPACK-2002 real-code measurement baseline.
//!
//! Measures `pack_context` over the repository's **own** git-tracked sources and
//! emits the distribution, *beside* (never replacing) the frozen STREAM-304
//! artifact `CTXPACK-1802-session-report.json`.
//!
//! ```text
//! # Full corpus (the committed baseline); ~1 minute, offline
//! cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --write
//!
//! # Fast developer loop: 12 files per language
//! cargo run -p symbotree-daemon --bin symbotree-real-repo-baseline -- \
//!     --max-files-per-language 12 --summary
//!
//! # Ratchet only: compare a fresh run to the committed baseline
//! cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --check
//! ```
//!
//! Offline and read-only against source: no socket, no network, no GPU.

use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::real_repo_baseline::{
    compare_to_baseline, load_baseline, run_real_repo_baseline, RealRepoBaselineOptions,
    REPORT_REL_PATH,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-real-repo-baseline",
    about = "CTXPACK-2002 real-repository pack_context baseline + ratchet",
    long_about = "Measures pack_context comprehend over every git-tracked \
first-party source file under crates/ and python/symbotree_orchestrator/ above a \
documented minimum size, through the real MCP dispatch point and the STREAM-304 \
approx_cl100k tokenizer, and reports the distribution per language and overall \
(quantiles, named worst files, context_loss, CTXPACK-1904 escalations, clamped \
replies). This is a RATCHET, not a target: it never introduces a threshold for \
real code, and never replaces the frozen synthetic STREAM-304 artifact. No GPU, \
no network, no live daemon."
)]
struct Cli {
    /// Repository root (must be a git checkout: the corpus is git-tracked files)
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

    /// Fast path: measure at most this many files per language
    #[arg(long)]
    max_files_per_language: Option<usize>,

    /// Rewrite the committed baseline artifact under --root
    #[arg(long)]
    write: bool,

    /// Also write the JSON report to this path
    #[arg(long)]
    report: Option<PathBuf>,

    /// Compare a fresh run against the committed baseline and exit non-zero on
    /// a regression beyond the documented tolerance
    #[arg(long)]
    check: bool,

    /// Print a one-line summary instead of the full JSON report
    #[arg(long)]
    summary: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let defaults = RealRepoBaselineOptions::default();
    let scratch =
        std::env::temp_dir().join(format!("symbotree-ctxpack-2002-{}.db", std::process::id()));
    let options = RealRepoBaselineOptions {
        root: cli.root.clone(),
        cache: Some(
            cli.cache
                .unwrap_or_else(|| scratch.to_string_lossy().into_owned()),
        ),
        threshold: cli.threshold.unwrap_or(defaults.threshold),
        budget_tokens: cli.budget_tokens,
        max_files_per_language: cli.max_files_per_language,
    };

    let report = run_real_repo_baseline(&options)?;
    let _ = std::fs::remove_file(&scratch);

    if cli.summary {
        let d = &report.overall;
        println!(
            "files={} languages={} aggregate={:.4} min={:.4} median={:.4} \
below_target={} context_loss={} escalated={} clamped={} ok={}",
            d.file_count,
            report.by_language.len(),
            d.aggregate_reduction_ratio,
            d.min_reduction_ratio,
            d.median_reduction_ratio,
            d.below_target_count,
            d.context_loss_count,
            d.escalated_count,
            d.clamped_count,
            report.ok
        );
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }

    let serialized = serde_json::to_string_pretty(&report)? + "\n";
    if cli.write {
        let path = cli.root.join(REPORT_REL_PATH);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &serialized)?;
        eprintln!("wrote {}", path.display());
    }
    if let Some(path) = cli.report.as_ref() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(path, &serialized)?;
    }

    if cli.check {
        let baseline = load_baseline(&cli.root)?;
        let regressions = compare_to_baseline(&baseline, &report);
        if !regressions.is_empty() {
            anyhow::bail!(
                "real-repository compression regressed against {REPORT_REL_PATH}: {}",
                serde_json::to_string_pretty(&regressions)?
            );
        }
        eprintln!("ratchet holds against {REPORT_REL_PATH}");
    }

    if !report.ok {
        anyhow::bail!(
            "CTXPACK-2002 baseline verdict not ok: files={} languages={} clamped={}",
            report.overall.file_count,
            report.by_language.len(),
            report.overall.clamped_count
        );
    }
    Ok(())
}
