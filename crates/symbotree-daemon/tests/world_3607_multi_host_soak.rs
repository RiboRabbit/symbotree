//! WORLD-3607 integration: unlock gate + peer-absent / cross-tenant / bit-identity.
//!
//! Under fail-closed CI defaults (LOAD=0, no plasticity/sync/RPC pins): unlock
//! absent honesty must green. Unlock-present paths use env pin scoped to this
//! process (Mutex) — never enable as CI defaults.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Mutex;
use symbotree_daemon::multi_host_soak::{
    ci_gate_report, resolve_unlock, run_two_host_soak, unlock_absent_honesty, HostPeerSnapshot,
    E4_FS_STITCH_ABSENT, E4_FS_STITCH_TWO_HOST_PROVEN, MULTI_HOST_SOAK_TICKET, UNLOCK_ENV,
};
use symbotree_daemon::world_commit::MATURITY_SHA256_PIN;
use tempfile::tempdir;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn world_3607_unlock_absent_ci_defaults_green() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    let _load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(_load, "0", "integration under LOAD=0");

    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(
            maturity_before, MATURITY_SHA256_PIN,
            "maturity pin must match {MATURITY_SHA256_PIN}"
        );
    }

    let root = workspace_root();
    // Live workspace has no unlock artifact → absent honesty.
    let unlock = resolve_unlock(&root);
    assert!(
        !unlock.is_present(),
        "workspace must not ship granted unlock by default"
    );

    let absent = unlock_absent_honesty(&root);
    assert!(absent.ok);
    assert!(!absent.multi_host_claimed);
    assert_eq!(absent.status, "unlock_absent");
    assert_eq!(absent.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    assert_eq!(absent.honesty["ticket"], MULTI_HOST_SOAK_TICKET);
    assert_eq!(
        absent.honesty["w6_non_regress"]["orchestrator_status"],
        "implemented"
    );
    assert_eq!(absent.honesty["w4_non_regress"]["false_promote_to_main"], 0);
    assert_eq!(absent.honesty["w5_non_regress"]["cross_tenant_leakage"], 0);
    assert_eq!(absent.mcp_tools_new, 0);

    let gate = ci_gate_report(&root);
    assert_eq!(gate["ok"], true);
    assert_eq!(gate["unlock_present"], false);

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_after.is_empty() {
        assert_eq!(maturity_after, MATURITY_SHA256_PIN);
    }
}

#[test]
fn world_3607_unlock_present_matrix_bit_identical_peer_absent_cross_tenant_lww() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var(UNLOCK_ENV);
    std::env::set_var(UNLOCK_ENV, "granted");

    let dir = tempdir().unwrap();
    let root = dir.path();

    // Bit-identical same-tenant.
    {
        let local = HostPeerSnapshot::fixture_same_tenant("host-a", "it", "abcdef");
        let peer = HostPeerSnapshot::fixture_same_tenant("host-b", "it", "abcdef");
        let r = run_two_host_soak(root, &local, Some(&peer), "session_fs_rpc");
        assert!(r.ok);
        assert!(r.multi_host_claimed);
        assert!(r.sync_bit_identical);
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_TWO_HOST_PROVEN);
        assert_eq!(r.cross_tenant_leakage, 0);
        assert!(!r.maturity_fs_mutated);
    }

    // Peer absent.
    {
        let local = HostPeerSnapshot::fixture_same_tenant("host-a", "it", "abcdef");
        let r = run_two_host_soak(root, &local, None, "shared_fs");
        assert!(!r.ok);
        assert!(!r.multi_host_claimed);
        assert_eq!(r.status, "peer_absent_refused");
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    }

    // Cross-tenant.
    {
        let local = HostPeerSnapshot::fixture_same_tenant("host-a", "it", "abcdef");
        let mut peer = HostPeerSnapshot::fixture_same_tenant("host-b", "it", "abcdef");
        peer.world_id = "tenant:other:it".into();
        let r = run_two_host_soak(root, &local, Some(&peer), "plane_split_rpc");
        assert!(!r.ok);
        assert_eq!(r.status, "cross_tenant_refused");
        assert_eq!(r.cross_tenant_leakage, 0);
        assert!(!r.multi_host_claimed);
    }

    // LWW diverge.
    {
        let mut local = HostPeerSnapshot::fixture_same_tenant("host-a", "it", "aaa");
        local.plastic_updates_applied = Some(5);
        let mut peer = HostPeerSnapshot::fixture_same_tenant("host-b", "it", "bbb");
        peer.plastic_updates_applied = Some(1);
        let r = run_two_host_soak(root, &local, Some(&peer), "shared_fs");
        assert!(r.ok);
        assert!(r.multi_host_claimed);
        assert!(!r.sync_bit_identical);
        assert_eq!(r.status, "lww_documented");
        assert_eq!(r.honesty["lww_winner"], "local");
    }

    std::env::remove_var(UNLOCK_ENV);
}
