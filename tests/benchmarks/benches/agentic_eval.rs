//! QA-1202 evaluation suite entrypoint.
//!
//! Run with:
//! ```text
//! cargo test --bench agentic_eval
//! ```
//! (also works via `cargo test --bench` and `cargo bench -p symbotree-benchmarks`).
//!
//! Prints a Markdown benchmark report to stdout and writes
//! `target/qa-1202-agentic-eval-report.md`. Asserts 0% Syntax Error Rate.

use std::process::ExitCode;
use symbotree_benchmarks::{
    default_report_path, load_manifest, render_markdown, run_evaluation, write_report,
    SCENARIO_COUNT,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("QA-1202 agentic evaluation failed: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    let manifest = load_manifest()?;
    assert_eq!(
        manifest.scenarios.len(),
        SCENARIO_COUNT,
        "expected {SCENARIO_COUNT} scenarios"
    );

    let outcome = run_evaluation(&manifest)?;
    let markdown = render_markdown(&outcome.metrics, &outcome.results);
    print!("{markdown}");

    let report_path = default_report_path();
    write_report(&report_path, &markdown)?;
    eprintln!("Wrote Markdown report to {}", report_path.display());

    if !outcome.metrics.syntax_error_rate_is_zero() {
        anyhow::bail!(
            "Syntax Error Rate must be 0%, got {:.2}% ({} errors)",
            outcome.metrics.syntax_error_rate_pct,
            outcome.metrics.syntax_errors
        );
    }

    let failed: Vec<&str> = outcome
        .results
        .iter()
        .filter(|r| !r.pass_at_1)
        .map(|r| r.id.as_str())
        .collect();
    if !failed.is_empty() {
        anyhow::bail!(
            "Pass@1 failures ({}/{}): {}",
            failed.len(),
            outcome.metrics.scenario_count,
            failed.join(", ")
        );
    }

    Ok(())
}
