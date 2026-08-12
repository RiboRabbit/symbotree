//! AGENT-3714 integration: F1–F14 fluency PoA under CI defaults.
//!
//! Fixture-only cannot set gate_pass. F10 unlock-absent quarantines without
//! failing Phase-47 close. mcp_tools_new=0; maturity pin untouched.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::ultimate_fluency_poa::{
    ci_gate_report, evaluate_from_rows, evaluate_workspace, fixture_only_rows,
    unlock_absent_happy_rows, FiStatus, FLUENCY_POA_TICKET, MATURITY_SHA256_PIN,
};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN as WC_PIN;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn agent_3714_fixture_only_refuse_and_unlock_absent_quarantine() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3710_L5");
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK");
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION");

    assert_eq!(MATURITY_SHA256_PIN, WC_PIN);

    let refuse = evaluate_from_rows(&fixture_only_rows(), 0, true, true);
    assert!(!refuse.gate_pass);
    assert!(refuse.fixture_only_lift);

    let happy = evaluate_from_rows(&unlock_absent_happy_rows(), 0, true, true);
    assert!(happy.gate_pass);
    assert!(happy
        .quarantine_notes
        .iter()
        .any(|n| n.starts_with("F10:")));
}

#[test]
fn agent_3714_workspace_evidence_gate_pass_under_unlock_absent() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3710_L5");
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK");
    std::env::remove_var("SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION");

    let root = workspace_root();
    let live = evaluate_workspace(&root);
    assert_eq!(live.ticket, FLUENCY_POA_TICKET);
    assert_eq!(live.mcp_tools_new, 0);
    assert!(
        live.gate_pass,
        "residuals={:?} quarantine={:?}",
        live.residuals, live.quarantine_notes
    );
    let f10 = live.rows.iter().find(|r| r.id == "F10").expect("F10");
    assert_eq!(f10.status, FiStatus::QuarantineUnlockAbsent);

    let report = ci_gate_report(&root);
    assert_eq!(report["ok"], true);
    assert_eq!(report["fixture_only_refuse"]["gate_pass"], false);
    assert_eq!(report["live_tree"]["gate_pass"], true);
}
