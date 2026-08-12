//! `symbotree-fluency-multi-host-soak` — AGENT-3712 thin helper.
//!
//! Library + CI/agent entrypoint. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-fluency-multi-host-soak -- unlock-status
//! cargo run -p symbotree-daemon --bin symbotree-fluency-multi-host-soak -- absent
//! cargo run -p symbotree-daemon --bin symbotree-fluency-multi-host-soak -- \
//!   soak --transport shared_fs --fixture-bit-identical
//! cargo run -p symbotree-daemon --bin symbotree-fluency-multi-host-soak -- \
//!   prove-process-fs --transport shared_fs
//! cargo run -p symbotree-daemon --bin symbotree-fluency-multi-host-soak -- ci-gate
//! ```

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use symbotree_daemon::fluency_multi_host_soak::{
    ci_gate_report, fluency_unlock_absent_honesty, prove_two_host_process_fs,
    run_fluency_two_host_soak, FluencyPeerSnapshot, MeasurementKind, FLUENCY_TICKET,
};
use symbotree_daemon::multi_host_soak::{resolve_unlock, UNLOCK_ID};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-fluency-multi-host-soak",
    about = "AGENT-3712 multi-host fluency soak (mission + WorldCommit; no new MCP tool)",
    long_about = "Unlock-gated mission+WorldCommit bit-identity across same-tenant hosts. \
Fixture unlock ≠ live_multi_host_claimed. Peer-absent / cross-tenant refuse."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    UnlockStatus {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    Absent {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    Soak {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "shared_fs")]
        transport: String,
        #[arg(long, default_value = "fixture_only")]
        measurement: String,
        #[arg(long)]
        local_json: Option<String>,
        #[arg(long)]
        peer_json: Option<String>,
        #[arg(long, default_value_t = false)]
        fixture_bit_identical: bool,
        #[arg(long, default_value_t = false)]
        fixture_peer_absent: bool,
        #[arg(long, default_value_t = false)]
        fixture_cross_tenant: bool,
        #[arg(long, default_value_t = false)]
        fixture_mission_lww: bool,
        #[arg(long, default_value_t = false)]
        fixture_world_lww: bool,
    },
    /// Two process-FS host snapshots (documented_non_fixture); requires unlock.
    ProveProcessFs {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "shared_fs")]
        transport: String,
    },
    CiGate {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn parse_measurement(s: &str) -> MeasurementKind {
    match s {
        "live" => MeasurementKind::Live,
        "documented_non_fixture" => MeasurementKind::DocumentedNonFixture,
        _ => MeasurementKind::FixtureOnly,
    }
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::UnlockStatus { root } => {
            let u = resolve_unlock(&root);
            serde_json::json!({
                "ticket": FLUENCY_TICKET,
                "unlock_id": UNLOCK_ID,
                "unlock_status": u.as_str(),
                "unlock_present": u.is_present(),
                "detail": match &u {
                    symbotree_daemon::multi_host_soak::UnlockStatus::Absent { reason } => {
                        serde_json::json!({ "reason": reason })
                    }
                    symbotree_daemon::multi_host_soak::UnlockStatus::Present { source } => {
                        serde_json::json!({ "source": source })
                    }
                }
            })
        }
        Cmd::Absent { root } => fluency_unlock_absent_honesty(&root).honesty,
        Cmd::Soak {
            root,
            transport,
            measurement,
            local_json,
            peer_json,
            fixture_bit_identical,
            fixture_peer_absent,
            fixture_cross_tenant,
            fixture_mission_lww,
            fixture_world_lww,
        } => {
            let kind = parse_measurement(&measurement);
            let (local, peer) = if fixture_bit_identical {
                (
                    FluencyPeerSnapshot::fixture_same_tenant_mission(
                        "host-a",
                        "ci",
                        "deadbeef",
                        "locate_edit_known_symbol",
                        220.0,
                    ),
                    Some(FluencyPeerSnapshot::fixture_same_tenant_mission(
                        "host-b",
                        "ci",
                        "deadbeef",
                        "locate_edit_known_symbol",
                        220.0,
                    )),
                )
            } else if fixture_peer_absent {
                (
                    FluencyPeerSnapshot::fixture_same_tenant_mission(
                        "host-a",
                        "ci",
                        "deadbeef",
                        "locate_edit_known_symbol",
                        220.0,
                    ),
                    None,
                )
            } else if fixture_cross_tenant {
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
                peer.world.world_id = "tenant:beta:ci".into();
                (local, Some(peer))
            } else if fixture_mission_lww {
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
                (local, Some(peer))
            } else if fixture_world_lww {
                let mut local = FluencyPeerSnapshot::fixture_same_tenant_mission(
                    "host-a",
                    "ci",
                    "aaa",
                    "locate_edit_known_symbol",
                    220.0,
                );
                local.world.plastic_updates_applied = Some(1);
                let mut peer = FluencyPeerSnapshot::fixture_same_tenant_mission(
                    "host-b",
                    "ci",
                    "bbb",
                    "locate_edit_known_symbol",
                    220.0,
                );
                peer.world.plastic_updates_applied = Some(2);
                (local, Some(peer))
            } else {
                let local: FluencyPeerSnapshot = serde_json::from_str(
                    local_json
                        .as_deref()
                        .expect("--local-json or a --fixture-* flag required"),
                )
                .expect("local_json parse");
                let peer = peer_json.as_ref().map(|raw| {
                    serde_json::from_str::<FluencyPeerSnapshot>(raw).expect("peer_json parse")
                });
                (local, peer)
            };
            run_fluency_two_host_soak(&root, &local, peer.as_ref(), &transport, kind).honesty
        }
        Cmd::ProveProcessFs { root, transport } => {
            prove_two_host_process_fs(&root, &transport).honesty
        }
        Cmd::CiGate { root } => ci_gate_report(&root),
    };

    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
