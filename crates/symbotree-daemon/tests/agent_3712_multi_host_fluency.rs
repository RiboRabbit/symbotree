//! AGENT-3712 integration: unlock-absent green + unlock-present mission/WorldCommit matrix.

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::fluency_multi_host_soak::{
    ci_gate_report, fluency_unlock_absent_honesty, prove_two_host_process_fs,
    run_fluency_two_host_soak, FluencyPeerSnapshot, MeasurementKind,
};
use symbotree_daemon::multi_host_soak::{
    E4_FS_STITCH_ABSENT, E4_FS_STITCH_TWO_HOST_PROVEN, UNLOCK_ENV,
};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn agent_3712_unlock_absent_ci_defaults_green() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let _load = std::env::var("SYMBOTREE_SIGMA_WEIGHTS_LOAD").unwrap_or_default();
    std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
    std::env::remove_var("SYMBOTREE_PLASTICITY");

    let root = tempfile::tempdir().unwrap();
    let absent = fluency_unlock_absent_honesty(root.path());
    assert!(absent.ok);
    assert!(!absent.multi_host_claimed);
    assert!(!absent.live_multi_host_claimed);
    assert_eq!(absent.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    assert_eq!(absent.mcp_tools_new, 0);

    let gate = ci_gate_report(root.path());
    assert_eq!(gate["ok"], true);
    assert_eq!(gate["unlock_present"], false);
    assert_eq!(gate["maturity_sha256_pin"], MATURITY_SHA256_PIN);
}

#[test]
fn agent_3712_unlock_present_matrix_mission_world_bit_id_refuse_lww() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    std::env::set_var(UNLOCK_ENV, "granted");
    let root = tempfile::tempdir().unwrap();

    // Bit-identical mission + WorldCommit
    {
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        let peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        let r = run_fluency_two_host_soak(
            root.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        assert!(r.ok);
        assert!(r.sync_bit_identical);
        assert!(r.mission_select_bit_identical);
        assert!(r.world_commit_bit_identical);
        assert!(r.multi_host_claimed);
        assert!(!r.live_multi_host_claimed);
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_TWO_HOST_PROVEN);
        assert_eq!(r.cross_tenant_leakage, 0);
        assert!(r.job_a_non_steal);
    }

    // Peer absent
    {
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        let r = run_fluency_two_host_soak(
            root.path(),
            &local,
            None,
            "session_fs_rpc",
            MeasurementKind::FixtureOnly,
        );
        assert!(!r.ok);
        assert!(!r.multi_host_claimed);
        assert_eq!(r.status, "peer_absent_refused");
    }

    // Cross-tenant
    {
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        peer.world.world_id = "tenant:other:ci".into();
        let r = run_fluency_two_host_soak(
            root.path(),
            &local,
            Some(&peer),
            "plane_split_rpc",
            MeasurementKind::FixtureOnly,
        );
        assert!(!r.ok);
        assert_eq!(r.status, "cross_tenant_refused");
        assert_eq!(r.cross_tenant_leakage, 0);
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    }

    // Mission LWW
    {
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "ci",
            "deadbeef",
            "locate_edit_known_symbol",
            220.0,
        );
        let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "ci",
            "deadbeef",
            "closed_loop_status",
            180.0,
        );
        peer.mission_goal = local.mission_goal.clone();
        let r = run_fluency_two_host_soak(
            root.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        assert!(r.ok);
        assert_eq!(r.status, "mission_lww_documented");
        assert!(!r.sync_bit_identical);
        assert!(r.world_commit_bit_identical);
    }

    std::env::remove_var(UNLOCK_ENV);
}

#[test]
fn agent_3712_process_fs_two_host_under_unlock() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    std::env::set_var(UNLOCK_ENV, "granted");
    let ws = workspace_root();
    let r = prove_two_host_process_fs(&ws, "shared_fs");
    std::env::remove_var(UNLOCK_ENV);
    assert!(r.ok, "honesty={}", r.honesty);
    assert!(r.unlock_present);
    assert!(r.multi_host_claimed);
    assert!(!r.live_multi_host_claimed);
    assert_eq!(r.measurement_kind, "documented_non_fixture");
    assert!(r.sync_bit_identical);
    assert!(r.mission_select_bit_identical);
    assert!(r.job_a_non_steal);
    assert_eq!(r.cross_tenant_leakage, 0);
    assert!(!r.maturity_fs_mutated);
    assert_eq!(r.mcp_tools_new, 0);
    assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_TWO_HOST_PROVEN);
}
