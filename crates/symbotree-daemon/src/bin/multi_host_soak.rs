//! `symbotree-multi-host-soak` — WORLD-3607 unlock-gated two-host soak helper.
//!
//! Library + thin CI/agent helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-multi-host-soak -- unlock-status
//!
//! cargo run -p symbotree-daemon --bin symbotree-multi-host-soak -- absent
//!
//! cargo run -p symbotree-daemon --bin symbotree-multi-host-soak -- \
//!   soak --transport shared_fs --local-json '...' --peer-json '...'
//!
//! cargo run -p symbotree-daemon --bin symbotree-multi-host-soak -- ci-gate
//! ```

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use symbotree_daemon::multi_host_soak::{
    ci_gate_report, resolve_unlock, run_two_host_soak, unlock_absent_honesty, HostPeerSnapshot,
    MULTI_HOST_SOAK_TICKET, UNLOCK_ID,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-multi-host-soak",
    about = "WORLD-3607 unlock-gated multi-host WorldCommit soak (no new MCP tool)",
    long_about = "Fail-closed unlock gate for human_unlock_3523_multi_host_soak. \
Unlock absent ⇒ refuse multi-host claim with honesty. Unlock present ⇒ same-tenant \
two-host bit-identity or documented LWW; peer-absent / cross-tenant refuse."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Resolve unlock artifact / env (O(1)).
    UnlockStatus {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Emit unlock-absent honesty (default CI / live without grant).
    Absent {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Run two-host soak (requires unlock; else returns unlock_absent honesty).
    Soak {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "shared_fs")]
        transport: String,
        /// JSON HostPeerSnapshot for local host.
        #[arg(long)]
        local_json: Option<String>,
        /// JSON HostPeerSnapshot for peer (omit / null ⇒ peer-absent refuse).
        #[arg(long)]
        peer_json: Option<String>,
        /// Built-in same-tenant bit-identical fixture (requires unlock).
        #[arg(long, default_value_t = false)]
        fixture_bit_identical: bool,
        /// Built-in peer-absent refuse fixture (requires unlock).
        #[arg(long, default_value_t = false)]
        fixture_peer_absent: bool,
        /// Built-in cross-tenant refuse fixture (requires unlock).
        #[arg(long, default_value_t = false)]
        fixture_cross_tenant: bool,
        /// Built-in LWW diverge fixture (requires unlock).
        #[arg(long, default_value_t = false)]
        fixture_lww: bool,
    },
    /// CI default gate report (unlock-absent green under fail-closed pins).
    CiGate {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::UnlockStatus { root } => {
            let u = resolve_unlock(&root);
            serde_json::json!({
                "ticket": MULTI_HOST_SOAK_TICKET,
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
        Cmd::Absent { root } => unlock_absent_honesty(&root).honesty,
        Cmd::Soak {
            root,
            transport,
            local_json,
            peer_json,
            fixture_bit_identical,
            fixture_peer_absent,
            fixture_cross_tenant,
            fixture_lww,
        } => {
            let (local, peer) = if fixture_bit_identical {
                (
                    HostPeerSnapshot::fixture_same_tenant("host-a", "ci", "deadbeef"),
                    Some(HostPeerSnapshot::fixture_same_tenant(
                        "host-b", "ci", "deadbeef",
                    )),
                )
            } else if fixture_peer_absent {
                (
                    HostPeerSnapshot::fixture_same_tenant("host-a", "ci", "deadbeef"),
                    None,
                )
            } else if fixture_cross_tenant {
                let local = HostPeerSnapshot::fixture_same_tenant("host-a", "ci", "deadbeef");
                let mut peer = HostPeerSnapshot::fixture_same_tenant("host-b", "ci", "deadbeef");
                peer.world_id = "tenant:beta:ci".into();
                (local, Some(peer))
            } else if fixture_lww {
                let mut local = HostPeerSnapshot::fixture_same_tenant("host-a", "ci", "aaa");
                local.plastic_updates_applied = Some(1);
                let mut peer = HostPeerSnapshot::fixture_same_tenant("host-b", "ci", "bbb");
                peer.plastic_updates_applied = Some(2);
                (local, Some(peer))
            } else {
                let local: HostPeerSnapshot = serde_json::from_str(
                    local_json
                        .as_deref()
                        .expect("--local-json or a --fixture-* flag required"),
                )
                .expect("local_json parse");
                let peer = peer_json.as_ref().map(|raw| {
                    serde_json::from_str::<HostPeerSnapshot>(raw).expect("peer_json parse")
                });
                (local, peer)
            };
            run_two_host_soak(&root, &local, peer.as_ref(), &transport).honesty
        }
        Cmd::CiGate { root } => ci_gate_report(&root),
    };

    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
