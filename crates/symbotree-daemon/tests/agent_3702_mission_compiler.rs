//! AGENT-3702 integration: mission compiler under LOAD=0 CI defaults.
//!
//! Asserts known-symbol land-skip, scripted eval gates, MCP refuse path,
//! maturity pin byte-identity, and mcp_tools_new=0.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{
    ci_gate_report, compile_mission, mcp_mission_refuse, run_scripted_eval, MissionGoal,
    MATURITY_SHA256_PIN, UNLOCK_ENV,
};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN as WORLD_MATURITY_PIN;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn agent_3702_mission_compiler_integration_gates() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(load, "0", "integration under LOAD=0");

    assert_eq!(MATURITY_SHA256_PIN, WORLD_MATURITY_PIN);
    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_before, MATURITY_SHA256_PIN);
    }

    let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
    assert!(!names.iter().any(|n| n == "mission"));
    assert_eq!(names.len(), 17);

    let golden = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert!(golden.ok);
    assert!(!golden.land_emitted);
    assert_eq!(golden.next_calls[0].tool, "query_ast_node");
    assert_eq!(
        golden.next_calls[1]
            .arguments
            .get("mode")
            .and_then(|m| m.as_str()),
        Some("edit")
    );
    assert_eq!(golden.j_estimate, Some(220.0));
    assert_eq!(golden.mcp_tools_new, 0);

    let eval = run_scripted_eval();
    assert!(eval.gate_pass, "{eval:?}");
    assert_eq!(eval.land_skip_rate, 1.0);
    assert!(eval.first_call_optimal_rate >= 0.95);
    assert!(eval.follow_rate >= 0.90);

    let root = workspace_root();
    let refuse = mcp_mission_refuse(&root);
    assert_eq!(refuse["ok"], false);
    assert_eq!(refuse["refuse_code"], "mission_mcp_locked");

    let report = ci_gate_report(&root);
    assert_eq!(report["ok"], true);
    assert_eq!(report["mcp_tools_new"], 0);
    assert_eq!(report["maturity_sha256_pin"], MATURITY_SHA256_PIN);

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_after, maturity_before);
    }
}
