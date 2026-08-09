//! WORLD-3608 integration: fleet KPI gate under fail-closed CI defaults.
//!
//! Unlock absent ⇒ single_host_proven when live envelope present and Wi met.
//! Fixture-only cannot set gate_pass. Multi-host never claimed without unlock.
//! Do not enable plasticity/sync/RPC/session/CRDT/retrain/unlock as CI defaults.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::fleet_kpi_gate::{
    build_input_from_workspace, ci_gate_report, evaluate_fleet_gate,
    pack_context_off_autonomy_edge, FleetGateInput, FLEET_KPI_TICKET, FLEET_POSTURE_NOT_ARRIVED,
    FLEET_POSTURE_SINGLE_HOST, WI_COUNT,
};
use symbotree_daemon::multi_host_soak::{resolve_unlock, E4_FS_STITCH_ABSENT, UNLOCK_ENV};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn world_3608_fixture_only_refuse_and_unlock_absent_single_host() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let _load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(_load, "0", "integration under LOAD=0");

    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(maturity_before, MATURITY_SHA256_PIN);
    }

    let root = workspace_root();
    assert!(
        !resolve_unlock(&root).is_present(),
        "workspace must not ship granted unlock by default"
    );
    assert!(pack_context_off_autonomy_edge());

    // A5: fixture-only refuse
    let refuse = evaluate_fleet_gate(&FleetGateInput::empty_fixture_only());
    assert!(!refuse.gate_pass);
    assert!(refuse.fixture_only_refuse);
    assert_eq!(refuse.fleet_posture, FLEET_POSTURE_NOT_ARRIVED);

    // A1: unlock absent ⇒ single_host_proven when Wi met + live present
    let live = serde_json::json!({
        "fixture_only": false,
        "never_reland": true,
        "working_set_bounded": true,
        "clamped": false,
        "context_loss": false,
        "world_commit_written": true,
        "world_commit_git_sha": "b23fa35ecc26998848fa6b4c7ec178777b583ed0",
        "w3_sync_lag_ok": true,
        "main_untouched": true,
        "false_promote_to_main": 0,
        "promote_ready_l5": false,
        "lease_refuse": true,
        "refuse_reason": "empty_lease_set",
        "lease_violation_refuse_rate": 1.0,
        "cross_tenant_leakage": 0,
        "w6_coordination_met": true,
        "cal_gate_passed": true,
        "e4_fs_stitch": E4_FS_STITCH_ABSENT,
        "maturity_sha256": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
        "multi_host_claimed": false,
        "plasticity": {
            "plasticity_enabled": false,
            "cal_gate": { "passed": true },
            "maturity_fs_mutated": false,
            "mcp_tools_new": 0,
            "promote_ready": false
        },
        "sticky": { "e4_fs_stitch": E4_FS_STITCH_ABSENT },
        "e_infinity": {
            "claim_bound": "working_set_coverage_under_B_not_omniscience",
            "complexity": { "full_corpus_rescan": "refused" }
        }
    });

    let input = build_input_from_workspace(&root, Some(&live), None);
    assert!(!input.unlock_present);
    assert!(input.live_envelope_present);
    assert!(!input.fixture_only);
    let gate = evaluate_fleet_gate(&input);
    assert!(
        gate.gate_pass,
        "reasons={:?} wi={:?}",
        gate.reasons, gate.wi
    );
    assert_eq!(gate.fleet_posture, FLEET_POSTURE_SINGLE_HOST);
    assert!(!gate.multi_host_claimed);
    assert_eq!(gate.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    assert_eq!(gate.ticket, FLEET_KPI_TICKET);
    assert_eq!(gate.wi.len(), WI_COUNT);
    assert_eq!(gate.mcp_tools_new, 0);
    assert_eq!(gate.false_promote_to_main, 0);
    assert!(!gate.maturity_fs_mutated);

    let report = ci_gate_report(&root);
    assert_eq!(report["ok"], true);
    assert_eq!(report["unlock_present"], false);
    assert_eq!(report["fixture_only_refuse"]["gate_pass"], false);

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_after.is_empty() {
        assert_eq!(maturity_after, MATURITY_SHA256_PIN);
    }
}

#[test]
fn world_3608_stale_evidence_without_live_cannot_pass() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let root = workspace_root();
    // Evidence JSON alone (no live envelope) ⇒ refuse gate_pass.
    let input = build_input_from_workspace(&root, None, None);
    assert!(!input.live_envelope_present);
    let gate = evaluate_fleet_gate(&input);
    assert!(!gate.gate_pass);
    assert!(gate.fixture_only_refuse);
}
