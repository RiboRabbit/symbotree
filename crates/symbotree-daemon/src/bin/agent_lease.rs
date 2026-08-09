//! `symbotree-agent-lease` — WORLD-3605 same-host lease acquire/release/refresh/admit.
//!
//! Library + thin CI/agent helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-agent-lease -- \
//!   acquire --world-id tenant:alpha:job --agent-id agent-A \
//!   --scope continent --target symbotree-daemon --mode write
//! ```

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use symbotree_daemon::agent_leases::{
    acquire_lease, admit_read, admit_write, load_leases, now_epoch_secs, refresh_lease,
    release_lease, AcquireLeaseOpts, OverlapPolicy, RefreshLeaseOpts, AGENT_LEASE_TICKET,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-agent-lease",
    about = "WORLD-3605 agent lease acquire/release/refresh/admit (no new MCP tool)",
    long_about = "Persist continent/hub/file leases into WorldCommit.leases[] and \
admit/refuse writes under ADR D5. Overlap default = refuse; HorizonCrdt is explicit."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Acquire a write/read lease (MatchTip WorldCommit required).
    Acquire {
        #[arg(long)]
        world_id: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        scope: String,
        #[arg(long)]
        target: String,
        #[arg(long, default_value = "write")]
        mode: String,
        #[arg(long)]
        expires_at: Option<String>,
        #[arg(long, default_value = "refuse")]
        overlap_policy: String,
        #[arg(long)]
        caller_tenant_world: Option<String>,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Release a lease (owner only; steal refuses).
    Release {
        #[arg(long)]
        world_id: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        scope: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        gen: Option<u64>,
        #[arg(long)]
        caller_tenant_world: Option<String>,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Refresh expiry / bump gen (owner only).
    Refresh {
        #[arg(long)]
        world_id: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        scope: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        expires_at: Option<String>,
        #[arg(long)]
        gen: Option<u64>,
        #[arg(long)]
        caller_tenant_world: Option<String>,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Admit a write or read against the current lease table.
    Admit {
        #[arg(long)]
        world_id: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        locus: String,
        #[arg(long, default_value = "write")]
        mode: String,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::Acquire {
            world_id,
            agent_id,
            scope,
            target,
            mode,
            expires_at,
            overlap_policy,
            caller_tenant_world,
            root,
        } => {
            let policy = if overlap_policy.eq_ignore_ascii_case("horizon_crdt") {
                OverlapPolicy::HorizonCrdt
            } else {
                OverlapPolicy::Refuse
            };
            let result = acquire_lease(
                &root,
                &world_id,
                AcquireLeaseOpts {
                    agent_id,
                    scope,
                    target,
                    mode,
                    expires_at,
                    overlap_policy: policy,
                    caller_tenant_world,
                },
            )
            .map_err(|e| anyhow::anyhow!(e))?;
            result.to_honesty()
        }
        Cmd::Release {
            world_id,
            agent_id,
            scope,
            target,
            gen,
            caller_tenant_world,
            root,
        } => {
            let result = release_lease(
                &root,
                &world_id,
                &agent_id,
                &scope,
                &target,
                gen,
                caller_tenant_world.as_deref(),
            )
            .map_err(|e| anyhow::anyhow!(e))?;
            result.to_honesty()
        }
        Cmd::Refresh {
            world_id,
            agent_id,
            scope,
            target,
            expires_at,
            gen,
            caller_tenant_world,
            root,
        } => {
            let result = refresh_lease(
                &root,
                &world_id,
                RefreshLeaseOpts {
                    agent_id,
                    scope,
                    target,
                    new_expires_at: expires_at,
                    expected_gen: gen,
                    caller_tenant_world,
                },
            )
            .map_err(|e| anyhow::anyhow!(e))?;
            result.to_honesty()
        }
        Cmd::Admit {
            world_id,
            agent_id,
            locus,
            mode,
            root,
        } => {
            let leases = load_leases(&root, &world_id);
            let now = now_epoch_secs();
            let decision = if mode.eq_ignore_ascii_case("read") {
                admit_read(&leases, &agent_id, &locus, now)
            } else {
                admit_write(&leases, &agent_id, &locus, now)
            };
            decision.to_honesty()
        }
    };
    let mut payload = out;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("tool".into(), serde_json::json!("symbotree-agent-lease"));
        obj.entry("ticket")
            .or_insert_with(|| serde_json::json!(AGENT_LEASE_TICKET));
    }
    println!("{}", serde_json::to_string_pretty(&payload)?);
    if payload.get("ok").and_then(|v| v.as_bool()) == Some(false)
        || payload.get("admitted").and_then(|v| v.as_bool()) == Some(false)
    {
        std::process::exit(2);
    }
    Ok(())
}
