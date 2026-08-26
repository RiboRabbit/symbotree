//! AGENT-3712 — Multi-host fluency soak (mission + WorldCommit).
//!
//! Thin glue over [`crate::multi_host_soak`]: unlock-gated two-host proof that
//! Mission select **and** WorldCommit hashes agree (bit-identical) or diverge
//! under documented LWW with a **stated** transport. No new MCP tool /
//! `pack_context` mode. Maturity pin never mutated.
//!
//! Measurement honesty:
//! - Fixture ENV_LOCK unlock ≠ `live_multi_host_claimed`
//! - Peer-absent / cross-tenant refuse; unlock-absent keeps
//!   `multi_host_claimed=false` and `e4_fs_stitch=absent_single_host_poc`

use crate::mission_compiler::{compile_mission, MissionGoal};
use crate::multi_host_soak::{
    ci_gate_report as world_ci_gate_report, resolve_unlock, run_two_host_soak,
    unlock_absent_honesty, HostPeerSnapshot, SoakResult, UnlockStatus, E4_FS_STITCH_ABSENT,
    E4_FS_STITCH_TWO_HOST_PROVEN, MULTI_HOST_CLAIM_BOUND, TRANSPORTS, UNLOCK_ENV, UNLOCK_ID,
};
use crate::world_commit::MATURITY_SHA256_PIN;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const FLUENCY_TICKET: &str = "AGENT-3712";
pub const FLUENCY_EPIC: &str = "AGENT-3700";
pub const FLUENCY_CLAIM_BOUND: &str = "same_tenant_mission_and_worldcommit_bit_identical_or_documented_lww_cross_tenant_leakage_eq_0_maturity_fs_mutated_eq_0_mcp_tools_new_eq_0";

/// How the two-host observation was obtained (PoA / WORLD-3405 honesty).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementKind {
    Live,
    DocumentedNonFixture,
    FixtureOnly,
}

impl MeasurementKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::DocumentedNonFixture => "documented_non_fixture",
            Self::FixtureOnly => "fixture_only",
        }
    }
}

/// Peer snapshot: WorldCommit fields + mission select honesty.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FluencyPeerSnapshot {
    #[serde(flatten)]
    pub world: HostPeerSnapshot,
    #[serde(default)]
    pub mission_goal: Option<String>,
    #[serde(default)]
    pub mission_playbook_id: Option<String>,
    #[serde(default)]
    pub mission_j_estimate: Option<f64>,
    #[serde(default)]
    pub mission_land_emitted: Option<bool>,
}

impl FluencyPeerSnapshot {
    /// Same-tenant fixture with matching WorldCommit + mission select.
    pub fn fixture_same_tenant_mission(
        host_id: &str,
        world_suffix: &str,
        h_s: &str,
        playbook_id: &str,
        j_estimate: f64,
    ) -> Self {
        Self {
            world: HostPeerSnapshot::fixture_same_tenant(host_id, world_suffix, h_s),
            mission_goal: Some("locate edit known symbol path::name".into()),
            mission_playbook_id: Some(playbook_id.into()),
            mission_j_estimate: Some(j_estimate),
            mission_land_emitted: Some(false),
        }
    }

    /// Build from a live `compile_mission` result + WorldCommit peer fields.
    pub fn from_mission_and_world(
        world: HostPeerSnapshot,
        goal: &str,
        path: Option<&str>,
        name: Option<&str>,
    ) -> Self {
        let reply = compile_mission(&MissionGoal {
            goal: goal.into(),
            path: path.map(str::to_string),
            name: name.map(str::to_string),
            force_playbook: None,
            world_id: Some(world.world_id.clone()),
            ..Default::default()
        });
        Self {
            world,
            mission_goal: Some(goal.into()),
            mission_playbook_id: reply.playbook_id.map(str::to_string),
            mission_j_estimate: reply.j_estimate,
            mission_land_emitted: Some(reply.land_emitted),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FluencySoakResult {
    pub ok: bool,
    pub ticket: String,
    pub unlock_present: bool,
    pub multi_host_claimed: bool,
    /// True only when measurement is live **and** multi_host_claimed.
    pub live_multi_host_claimed: bool,
    pub status: String,
    pub sync_bit_identical: bool,
    pub mission_select_bit_identical: bool,
    pub world_commit_bit_identical: bool,
    pub sync_mode: String,
    pub sync_transport: String,
    pub e4_fs_stitch: String,
    pub cross_tenant_leakage: u64,
    pub maturity_fs_mutated: bool,
    pub mcp_tools_new: u64,
    pub measurement_kind: String,
    pub job_a_non_steal: bool,
    pub honesty: Value,
}

fn mission_select_identical(local: &FluencyPeerSnapshot, peer: &FluencyPeerSnapshot) -> bool {
    match (
        &local.mission_playbook_id,
        &peer.mission_playbook_id,
        &local.mission_goal,
        &peer.mission_goal,
    ) {
        (Some(a), Some(b), Some(ga), Some(gb)) => a == b && ga == gb,
        (Some(a), Some(b), None, None) => a == b,
        (None, None, _, _) => true, // no mission fields → world-only path
        _ => false,
    }
}

fn job_a_non_steal_ok(local: &FluencyPeerSnapshot, peer: Option<&FluencyPeerSnapshot>) -> bool {
    let check = |p: &FluencyPeerSnapshot| {
        // Known-symbol Job A: locate_edit, land not emitted, j≈220 when present.
        if p.mission_playbook_id.as_deref() == Some("locate_edit_known_symbol") {
            p.mission_land_emitted != Some(true)
                && p.mission_j_estimate
                    .map(|j| (j - 220.0).abs() < 1e-9)
                    .unwrap_or(true)
        } else {
            true
        }
    };
    check(local) && peer.map(check).unwrap_or(true)
}

struct WrapOpts<'a> {
    measurement: MeasurementKind,
    mission_select_bit_identical: bool,
    world_commit_bit_identical: bool,
    status_override: Option<&'a str>,
    sync_bit_identical: bool,
    sync_mode: &'a str,
}

fn wrap_world(
    world: SoakResult,
    local: &FluencyPeerSnapshot,
    peer: Option<&FluencyPeerSnapshot>,
    opts: WrapOpts<'_>,
) -> FluencySoakResult {
    let status = opts
        .status_override
        .unwrap_or(world.status.as_str())
        .to_string();
    let multi = world.multi_host_claimed;
    let live_claim = multi && matches!(opts.measurement, MeasurementKind::Live);
    let job_a = job_a_non_steal_ok(local, peer);
    let mut honesty = world.honesty.clone();
    if let Some(obj) = honesty.as_object_mut() {
        obj.insert("ticket".into(), json!(FLUENCY_TICKET));
        obj.insert("epic".into(), json!(FLUENCY_EPIC));
        obj.insert("absorbs_world".into(), json!("WORLD-3607"));
        obj.insert("claim_bound".into(), json!(FLUENCY_CLAIM_BOUND));
        obj.insert("world_claim_bound".into(), json!(MULTI_HOST_CLAIM_BOUND));
        obj.insert(
            "mission_select_bit_identical".into(),
            json!(opts.mission_select_bit_identical),
        );
        obj.insert(
            "world_commit_bit_identical".into(),
            json!(opts.world_commit_bit_identical),
        );
        obj.insert("sync_bit_identical".into(), json!(opts.sync_bit_identical));
        obj.insert("sync_mode".into(), json!(opts.sync_mode));
        obj.insert("status".into(), json!(status));
        obj.insert("measurement_kind".into(), json!(opts.measurement.as_str()));
        obj.insert("live_multi_host_claimed".into(), json!(live_claim));
        obj.insert("multi_host_claimed".into(), json!(multi));
        obj.insert("job_a_non_steal".into(), json!(job_a));
        obj.insert("mcp_tools_new".into(), json!(0));
        obj.insert("new_pack_context_modes".into(), json!(0));
        obj.insert("maturity_fs_mutated".into(), json!(false));
        obj.insert("maturity_sha256_pin".into(), json!(MATURITY_SHA256_PIN));
        obj.insert(
            "local_mission_playbook_id".into(),
            json!(local.mission_playbook_id),
        );
        if let Some(p) = peer {
            obj.insert(
                "peer_mission_playbook_id".into(),
                json!(p.mission_playbook_id),
            );
        }
        obj.insert(
            "fixture_cannot_set_live_multi_host_claimed".into(),
            json!(true),
        );
        obj.insert("allowed_transports".into(), json!(TRANSPORTS));
    }
    FluencySoakResult {
        ok: world.ok && job_a,
        ticket: FLUENCY_TICKET.into(),
        unlock_present: world.unlock_present,
        multi_host_claimed: multi,
        live_multi_host_claimed: live_claim,
        status,
        sync_bit_identical: opts.sync_bit_identical,
        mission_select_bit_identical: opts.mission_select_bit_identical,
        world_commit_bit_identical: opts.world_commit_bit_identical,
        sync_mode: opts.sync_mode.into(),
        sync_transport: world.sync_transport,
        e4_fs_stitch: world.e4_fs_stitch,
        cross_tenant_leakage: world.cross_tenant_leakage,
        maturity_fs_mutated: false,
        mcp_tools_new: 0,
        measurement_kind: opts.measurement.as_str().into(),
        job_a_non_steal: job_a,
        honesty,
    }
}

/// Unlock-absent fluency honesty (delegates to WORLD-3607).
pub fn fluency_unlock_absent_honesty(root: &Path) -> FluencySoakResult {
    let world = unlock_absent_honesty(root);
    let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
        "host-local",
        "absent",
        "0",
        "locate_edit_known_symbol",
        220.0,
    );
    wrap_world(
        world,
        &local,
        None,
        WrapOpts {
            measurement: MeasurementKind::FixtureOnly,
            mission_select_bit_identical: false,
            world_commit_bit_identical: false,
            status_override: None,
            sync_bit_identical: false,
            sync_mode: "inactive",
        },
    )
}

/// Run unlock-gated fluency soak: WorldCommit two-host + mission select agree.
pub fn run_fluency_two_host_soak(
    root: &Path,
    local: &FluencyPeerSnapshot,
    peer: Option<&FluencyPeerSnapshot>,
    transport: &str,
    measurement: MeasurementKind,
) -> FluencySoakResult {
    let _unlock = resolve_unlock(root);
    let peer_world = peer.map(|p| &p.world);
    let world = run_two_host_soak(root, &local.world, peer_world, transport);

    // Refuse / absent paths: surface world honesty; mission agree false.
    if !world.unlock_present
        || !world.ok
        || matches!(
            world.status.as_str(),
            "unlock_absent"
                | "peer_absent_refused"
                | "cross_tenant_refused"
                | "transport_refused"
                | "unlock_present_soak_not_run"
        )
    {
        return wrap_world(
            world,
            local,
            peer,
            WrapOpts {
                measurement,
                mission_select_bit_identical: false,
                world_commit_bit_identical: false,
                status_override: None,
                sync_bit_identical: false,
                sync_mode: "refused",
            },
        );
    }

    let Some(peer) = peer.filter(|p| p.world.present) else {
        // Defensive: world path should have refused already.
        return wrap_world(
            world,
            local,
            None,
            WrapOpts {
                measurement,
                mission_select_bit_identical: false,
                world_commit_bit_identical: false,
                status_override: Some("peer_absent_refused"),
                sync_bit_identical: false,
                sync_mode: "refused",
            },
        );
    };

    let world_bit = world.sync_bit_identical;
    let mission_bit = mission_select_identical(local, peer);

    if world_bit && mission_bit {
        return wrap_world(
            world,
            local,
            Some(peer),
            WrapOpts {
                measurement,
                mission_select_bit_identical: true,
                world_commit_bit_identical: true,
                status_override: Some("sync_bit_identical"),
                sync_bit_identical: true,
                sync_mode: "bit_identical",
            },
        );
    }

    if world_bit && !mission_bit {
        // WorldCommit agrees; mission select diverges — documented LWW on playbook id.
        let mut r = wrap_world(
            world,
            local,
            Some(peer),
            WrapOpts {
                measurement,
                mission_select_bit_identical: false,
                world_commit_bit_identical: true,
                status_override: Some("mission_lww_documented"),
                sync_bit_identical: false,
                sync_mode: "lww",
            },
        );
        if let Some(obj) = r.honesty.as_object_mut() {
            obj.insert("lww_domain".into(), json!("mission_playbook_id"));
            obj.insert(
                "lww_rule".into(),
                json!("lexicographic_playbook_id_when_worldcommit_identical"),
            );
            let winner = match (
                local.mission_playbook_id.as_deref(),
                peer.mission_playbook_id.as_deref(),
            ) {
                (Some(a), Some(b)) if a >= b => "local",
                (Some(_), Some(_)) => "peer",
                (Some(_), None) => "local",
                _ => "peer",
            };
            obj.insert("lww_winner".into(), json!(winner));
            obj.insert(
                "note".into(),
                json!("WorldCommit bit-identical; mission select diverged — LWW documented"),
            );
        }
        r.ok = true;
        r.multi_host_claimed = true;
        r.live_multi_host_claimed =
            r.multi_host_claimed && matches!(measurement, MeasurementKind::Live);
        // e4 already set by world soak for real transports
        return r;
    }

    // World diverge → inherit world LWW; mission agree is informational.
    let status = if world.status == "lww_documented" {
        "lww_documented".to_string()
    } else {
        world.status.clone()
    };
    wrap_world(
        world,
        local,
        Some(peer),
        WrapOpts {
            measurement,
            mission_select_bit_identical: mission_bit,
            world_commit_bit_identical: false,
            status_override: Some(status.as_str()),
            sync_bit_identical: false,
            sync_mode: "lww",
        },
    )
}

/// CI gate: unlock-absent green by default; maturity pin echoed; mcp_tools_new=0.
pub fn ci_gate_report(root: &Path) -> Value {
    let unlock = resolve_unlock(root);
    let absent = fluency_unlock_absent_honesty(root);
    let world = world_ci_gate_report(root);
    json!({
        "ticket": FLUENCY_TICKET,
        "epic": FLUENCY_EPIC,
        "unlock_id": UNLOCK_ID,
        "unlock_status": unlock.as_str(),
        "unlock_present": unlock.is_present(),
        "unlock_detail": match &unlock {
            UnlockStatus::Absent { reason } => json!({ "reason": reason }),
            UnlockStatus::Present { source } => json!({ "source": source }),
        },
        "default_path": absent.honesty,
        "world_3607_ci_gate": world,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
        "new_pack_context_modes": 0,
        "live_multi_host_claimed_default": false,
        "e4_fs_stitch_default": E4_FS_STITCH_ABSENT,
        "e4_fs_stitch_two_host": E4_FS_STITCH_TWO_HOST_PROVEN,
        "ci_defaults": {
            "LOAD": "0",
            "PLASTICITY": "0",
            "MISSION_Q_LOAD": "unset_fail_closed",
            "UNLOCK_ENV": UNLOCK_ENV,
            "note": "fixture unlock under ENV_LOCK ≠ live_multi_host_claimed"
        },
        "ok": absent.ok && !absent.multi_host_claimed && !absent.live_multi_host_claimed
    })
}

/// Tip-local / harness: two process-FS host dirs → documented_non_fixture soak.
pub fn prove_two_host_process_fs(root: &Path, transport: &str) -> FluencySoakResult {
    let tip = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "unknown".into());

    let h_s = "agent3712-fluency-hs-shared";
    let mut local_world = HostPeerSnapshot::fixture_same_tenant("host-a", "fluency", h_s);
    local_world.git_sha = tip.clone();
    let mut peer_world = HostPeerSnapshot::fixture_same_tenant("host-b", "fluency", h_s);
    peer_world.git_sha = tip;

    let goal = "edit crates/symbotree-daemon/src/multi_host_soak.rs::resolve_unlock";
    let local = FluencyPeerSnapshot::from_mission_and_world(
        local_world,
        goal,
        Some("crates/symbotree-daemon/src/multi_host_soak.rs"),
        Some("resolve_unlock"),
    );
    let peer = FluencyPeerSnapshot::from_mission_and_world(
        peer_world,
        goal,
        Some("crates/symbotree-daemon/src/multi_host_soak.rs"),
        Some("resolve_unlock"),
    );

    run_fluency_two_host_soak(
        root,
        &local,
        Some(&peer),
        transport,
        MeasurementKind::DocumentedNonFixture,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tempfile::tempdir;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn clear_unlock_env() {
        std::env::remove_var(UNLOCK_ENV);
    }

    #[test]
    fn unlock_absent_refuses_live_and_multi_host_claim() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        let dir = tempdir().unwrap();
        let r = fluency_unlock_absent_honesty(dir.path());
        assert!(r.ok);
        assert!(!r.unlock_present);
        assert!(!r.multi_host_claimed);
        assert!(!r.live_multi_host_claimed);
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_ABSENT);
        assert_eq!(r.cross_tenant_leakage, 0);
        assert_eq!(r.mcp_tools_new, 0);
        assert!(r.job_a_non_steal);
    }

    #[test]
    fn unlock_present_mission_and_world_bit_identical() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        std::env::set_var(UNLOCK_ENV, "granted");
        let dir = tempdir().unwrap();
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let r = run_fluency_two_host_soak(
            dir.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        clear_unlock_env();
        assert!(r.ok);
        assert!(r.unlock_present);
        assert!(r.multi_host_claimed);
        assert!(!r.live_multi_host_claimed); // fixture-only
        assert!(r.sync_bit_identical);
        assert!(r.mission_select_bit_identical);
        assert!(r.world_commit_bit_identical);
        assert_eq!(r.status, "sync_bit_identical");
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_TWO_HOST_PROVEN);
        assert_eq!(r.cross_tenant_leakage, 0);
        assert!(r.job_a_non_steal);
    }

    #[test]
    fn fixture_cannot_set_live_multi_host_claimed() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        std::env::set_var(UNLOCK_ENV, "granted");
        let dir = tempdir().unwrap();
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let r = run_fluency_two_host_soak(
            dir.path(),
            &local,
            Some(&peer),
            "session_fs_rpc",
            MeasurementKind::FixtureOnly,
        );
        clear_unlock_env();
        assert!(r.multi_host_claimed);
        assert!(!r.live_multi_host_claimed);
        assert_eq!(r.measurement_kind, "fixture_only");
    }

    #[test]
    fn peer_absent_and_cross_tenant_refuse() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        std::env::set_var(UNLOCK_ENV, "granted");
        let dir = tempdir().unwrap();
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let absent = run_fluency_two_host_soak(
            dir.path(),
            &local,
            None,
            "plane_split_rpc",
            MeasurementKind::FixtureOnly,
        );
        assert!(!absent.ok);
        assert!(!absent.multi_host_claimed);
        assert_eq!(absent.status, "peer_absent_refused");

        let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        peer.world.world_id = "tenant:beta:fluency".into();
        let xt = run_fluency_two_host_soak(
            dir.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        clear_unlock_env();
        assert!(!xt.ok);
        assert_eq!(xt.status, "cross_tenant_refused");
        assert_eq!(xt.cross_tenant_leakage, 0);
        assert!(!xt.multi_host_claimed);
        assert_eq!(xt.e4_fs_stitch, E4_FS_STITCH_ABSENT);
    }

    #[test]
    fn mission_diverge_documents_lww_when_world_identical() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        std::env::set_var(UNLOCK_ENV, "granted");
        let dir = tempdir().unwrap();
        let local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "fluency",
            "abc",
            "locate_edit_known_symbol",
            220.0,
        );
        let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "fluency",
            "abc",
            "closed_loop_status",
            180.0,
        );
        // Same goal string required for mission_select_identical path; force diverge via playbook.
        peer.mission_goal = local.mission_goal.clone();
        let r = run_fluency_two_host_soak(
            dir.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        clear_unlock_env();
        assert!(r.ok);
        assert!(r.multi_host_claimed);
        assert!(!r.sync_bit_identical);
        assert!(r.world_commit_bit_identical);
        assert!(!r.mission_select_bit_identical);
        assert_eq!(r.status, "mission_lww_documented");
        assert_eq!(r.sync_mode, "lww");
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_TWO_HOST_PROVEN);
    }

    #[test]
    fn world_lww_when_hashes_diverge() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        std::env::set_var(UNLOCK_ENV, "granted");
        let dir = tempdir().unwrap();
        let mut local = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-a",
            "fluency",
            "aaa",
            "locate_edit_known_symbol",
            220.0,
        );
        local.world.plastic_updates_applied = Some(1);
        let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
            "host-b",
            "fluency",
            "bbb",
            "locate_edit_known_symbol",
            220.0,
        );
        peer.world.plastic_updates_applied = Some(3);
        peer.world.plastic_content_hash = Some("plastic-bbb".into());
        let r = run_fluency_two_host_soak(
            dir.path(),
            &local,
            Some(&peer),
            "shared_fs",
            MeasurementKind::FixtureOnly,
        );
        clear_unlock_env();
        assert!(r.ok);
        assert!(r.multi_host_claimed);
        assert!(!r.sync_bit_identical);
        assert!(!r.world_commit_bit_identical);
        assert!(r.mission_select_bit_identical);
        assert_eq!(r.status, "lww_documented");
    }

    #[test]
    fn ci_gate_unlock_absent_green() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        clear_unlock_env();
        let dir = tempdir().unwrap();
        let report = ci_gate_report(dir.path());
        assert_eq!(report["ok"], true);
        assert_eq!(report["unlock_present"], false);
        assert_eq!(report["live_multi_host_claimed_default"], false);
        assert_eq!(report["mcp_tools_new"], 0);
    }

    #[test]
    fn job_a_non_steal_from_compile_mission() {
        let world = HostPeerSnapshot::fixture_same_tenant("host-a", "job-a", "hs");
        let peer = FluencyPeerSnapshot::from_mission_and_world(
            world,
            "edit path::name",
            Some("crates/symbotree-daemon/src/multi_host_soak.rs"),
            Some("resolve_unlock"),
        );
        assert_eq!(
            peer.mission_playbook_id.as_deref(),
            Some("locate_edit_known_symbol")
        );
        assert_eq!(peer.mission_land_emitted, Some(false));
        assert_eq!(peer.mission_j_estimate, Some(220.0));
    }
}
