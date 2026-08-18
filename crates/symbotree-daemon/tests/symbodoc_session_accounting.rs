//! SYMBODOC-3809 end-to-end checks for the docs session accounting harness.
//!
//! Runs `symbotree-symbodoc-session-accounting` offline (no live daemon, no
//! GPU, no Cloud Run) and asserts Dual-Baseline honesty plus 3808/3806
//! contract stamps. Does not cook \(\hat p\) to fake \(\rho\ge 0.40\).

use assert_cmd::Command;
use serde_json::Value;
use std::path::PathBuf;
use symbotree_daemon::allowlist::{ToolAllowlist, AUTONOMY_EDGE_TOOLS};
use symbotree_daemon::symbodoc_session::SESSION_REDUCTION_TARGET;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn run_harness(report_path: &std::path::Path) -> Value {
    let root = repo_root();
    let assert = Command::cargo_bin("symbotree-symbodoc-session-accounting")
        .expect("harness binary")
        .args([
            "--root",
            root.to_str().expect("utf-8 root"),
            "--report",
            report_path.to_str().expect("utf-8 report"),
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("utf-8 report");
    serde_json::from_str(&stdout).expect("report json")
}

#[test]
fn symbodoc_3809_harness_is_honest_offline() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = run_harness(&dir.path().join("session.json"));

    assert_eq!(report["ticket"], "SYMBODOC-3809");
    assert_eq!(report["tokenizer"], "approx_cl100k_offline");
    assert_eq!(report["codec_version"], "v1");
    assert_eq!(report["mcp_tools_new"], 0);
    assert_eq!(report["ppr_wired"], false);
    assert_eq!(report["joules_reported"], false);
    assert_eq!(report["requires_live_daemon"], false);
    assert_eq!(report["clamped_replies"], 0);
    assert_eq!(report["context_loss_silent_must"], 0);
    assert_eq!(report["ok"], true);

    let s = report["schema_prefix_docs_tokens"].as_u64().expect("S");
    assert!(s <= 400, "docs schema prefix {s} > 400");
    let card = report["card_p95"].as_u64().expect("card");
    assert!(card <= 16, "card_p95 {card} > 16");
    let delta = report["tool_schema_delta"].as_u64().expect("delta");
    assert!(delta <= 80, "tool_schema_delta {delta} > 80");

    let hat = report["baseline_pages_per_turn"].as_u64().expect("hat_p");
    let rho = report["session_reduction_ratio"].as_f64().expect("rho");
    let dual = report["dual_baseline_ok"].as_bool().expect("dual");
    let meets = report["meets_session_target"].as_bool().expect("meets");
    assert_eq!(dual, hat >= 2);
    if dual && rho < SESSION_REDUCTION_TARGET {
        assert!(
            !meets,
            "must not claim floor when rho={rho:.4} < {SESSION_REDUCTION_TARGET}"
        );
    }
    if dual && rho + f64::EPSILON >= SESSION_REDUCTION_TARGET {
        assert!(meets);
    }
    let stretch = report["stretch_target_met"].as_bool().expect("stretch");
    if rho + f64::EPSILON < 0.70 {
        assert!(!stretch, "must not claim stretch when rho={rho:.4}");
    }

    let text = serde_json::to_string(&report).expect("json");
    assert!(!text.to_ascii_lowercase().contains("landauer"));
    assert!(!text.contains("k_B"));
    assert_eq!(
        report["freshness_soak_stale_must"]["source"],
        "SYMBODOC-3806"
    );

    let written = std::fs::read_to_string(dir.path().join("session.json")).expect("file");
    let parsed: Value = serde_json::from_str(&written).expect("file json");
    assert_eq!(parsed["ticket"], "SYMBODOC-3809");
}

#[test]
fn symbodoc_3809_leaves_the_public_edge_unchanged() {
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
    assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
}

#[test]
fn allowlist_rs_byte_stable_vs_origin_main() {
    let root = repo_root();
    let out = std::process::Command::new("git")
        .args([
            "diff",
            "origin/main",
            "--",
            "crates/symbotree-daemon/src/allowlist.rs",
        ])
        .current_dir(&root)
        .output()
        .expect("git diff");
    assert!(out.status.success());
    assert!(
        out.stdout.is_empty(),
        "allowlist.rs must stay byte-stable vs origin/main: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}
