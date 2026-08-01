//! QA-1202 Agentic Evaluation Benchmark & Regression Testbed.
//!
//! Drives 50 multi-language (Python / C++ / Go) synthetic surgery scenarios
//! through the Local AST Surgery Decoder (`decode_locally` / CLI-1101
//! `symbotree decode|patch` surfaces). Metrics:
//! - Pass@1 Success Rate
//! - Syntax Error Rate (must be 0%)
//! - Time-to-Patch Latency

pub mod catalog;
pub mod report;
pub mod runner;

pub use catalog::{load_manifest, Scenario, ScenarioManifest, SCENARIO_COUNT};
pub use report::{
    default_report_path, render_markdown, write_report, BenchMetrics, ScenarioResult,
};
pub use runner::{run_evaluation, run_scenario, EvaluationOutcome};
