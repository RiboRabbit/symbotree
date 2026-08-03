//! CTXPACK-1802 end-to-end checks for the session accounting harness.
//!
//! Runs the shipped `symbotree-session-accounting` binary exactly as the
//! validate script does — offline, without a live daemon, a private host, a
//! Cloud Run call, or a GPU — and asserts the CTXPACK-1800 DoD alongside the
//! CTXPACK-1801 tool contract that the packed arm depends on.

use assert_cmd::Command;
use serde_json::Value;
use std::path::PathBuf;
use symbotree_daemon::allowlist::{ToolAllowlist, AUTONOMY_EDGE_TOOLS};
use symbotree_daemon::session_accounting::SESSION_REDUCTION_TARGET;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn run_harness(report_path: &std::path::Path) -> Value {
    let root = repo_root();
    let cache = report_path.with_extension("cache.db");
    let assert = Command::cargo_bin("symbotree-session-accounting")
        .expect("harness binary")
        .args([
            "--root",
            root.to_str().expect("utf-8 root"),
            "--cache",
            cache.to_str().expect("utf-8 cache"),
            "--report",
            report_path.to_str().expect("utf-8 report"),
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf-8 report");
    serde_json::from_str(&stdout).expect("report json")
}

#[test]
fn session_accounting_meets_the_dod_offline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = run_harness(&dir.path().join("session.json"));

    let ratio = report["session_reduction_ratio"].as_f64().expect("ratio");
    assert!(
        ratio >= SESSION_REDUCTION_TARGET,
        "session_reduction_ratio {ratio:.4} < {SESSION_REDUCTION_TARGET:.2}"
    );
    assert_eq!(report["context_loss"], Value::Bool(false));
    assert_eq!(report["meets_session_target"], Value::Bool(true));
    assert_eq!(report["ok"], Value::Bool(true));
    assert_eq!(report["tokenizer"], "approx_cl100k_offline");
    assert_eq!(report["requires_live_daemon"], Value::Bool(false));
    assert_eq!(report["requires_gpu"], Value::Bool(false));
    assert_eq!(report["requires_network"], Value::Bool(false));
    assert_eq!(report["widens_public_cloud_run"], Value::Bool(false));

    // The report file is the reproducible artifact the docs quote.
    let written = std::fs::read_to_string(dir.path().join("session.json")).expect("report file");
    let parsed: Value = serde_json::from_str(&written).expect("report file json");
    assert_eq!(parsed["ticket"], "CTXPACK-1802");
}

#[test]
fn stream_304_per_file_reduction_survives_session_packing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = run_harness(&dir.path().join("session.json"));
    let stream = &report["stream_304"];
    assert_eq!(stream["file_count"], 10);
    assert_eq!(stream["context_loss_errors"], 0);
    assert_eq!(stream["meets_file_target"], Value::Bool(true));
    let min_ratio = stream["min_file_reduction_ratio"].as_f64().expect("min");
    assert!(
        min_ratio >= 0.75,
        "per-file reduction {min_ratio:.4} fell below the STREAM-304 0.75 target"
    );
}

#[test]
fn packed_replies_keep_the_ctxpack_1801_contract() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = run_harness(&dir.path().join("session.json"));

    // Static schema prefix: emitted on the first reply, referenced afterwards.
    assert_eq!(report["schema_prefix_emissions"], 1);
    let tasks = report["tasks"].as_array().expect("tasks");
    assert!(tasks.len() >= 10);
    assert_eq!(tasks[0]["schema_prefix_emitted"], Value::Bool(true));
    assert!(tasks[1..]
        .iter()
        .all(|t| t["schema_prefix_emitted"] == Value::Bool(false)));

    // The budget clamp is in the loop (replies come from the dispatch point)
    // but must not engage for benchmark-sized packed replies.
    assert_eq!(report["clamped_replies"], 0);
    assert_eq!(report["response_budget_tokens"], 8000);
}

/// The default-on integration ships no edge change: `pack_context` stays on
/// the local default / `autonomy` preset, and the public Cloud Run
/// `autonomy-edge` tool list is identical to the CTXPACK-1801 assertion.
#[test]
fn ctxpack_1802_leaves_the_public_edge_unchanged() {
    const PRE_CTXPACK_EDGE_TOOLS: &[&str] = &[
        "query_ast_node",
        "run_sast_scan",
        "list_probe_targets",
        "list_stale_objects",
        "list_telemetry_events",
        "drain_probe_telemetry",
        "list_heal_queue",
        "list_promote_status",
    ];
    let mut expected: Vec<&str> = PRE_CTXPACK_EDGE_TOOLS.to_vec();
    expected.sort_unstable();
    let mut shipped: Vec<&str> = AUTONOMY_EDGE_TOOLS.to_vec();
    shipped.sort_unstable();
    assert_eq!(shipped, expected);

    let edge = ToolAllowlist::autonomy_edge();
    assert!(!edge.allows("pack_context"));
    assert!(ToolAllowlist::autonomy().allows("pack_context"));
    assert!(ToolAllowlist::all().allows("pack_context"));
}
