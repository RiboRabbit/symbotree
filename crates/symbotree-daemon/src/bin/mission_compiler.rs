//! AGENT-3702 — Mission compiler CLI (not an MCP tool by default).
//!
//! Emits `{ playbook_id, next_calls[], J_estimate, stop_when, recovery_hint, refuse_if[] }`.
//! MCP `mission` remains locked unless `human_unlock_3702_mcp_mission` — and even then
//! this ticket keeps `mcp_tools_new=0` (library/bin/skill first).

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use symbotree_daemon::mission_compiler::{
    ci_gate_report, compile_mission, mcp_mission_refuse, resolve_unlock, run_scripted_eval,
    MissionGoal, MISSION_TICKET, UNLOCK_ID,
};

#[derive(Parser)]
#[command(
    name = "symbotree-mission-compiler",
    about = "AGENT-3702 mission compiler — SelectPlaybook + MissionStep → next_calls"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compile a goal into next_calls / J_estimate / stop_when.
    Compile {
        /// Free-text goal (e.g. "edit allowlist.rs::from_names").
        #[arg(long)]
        goal: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        force_playbook: Option<String>,
        #[arg(long)]
        world_id: Option<String>,
    },
    /// Phase-0 scripted eval + honesty gate JSON.
    CiGate {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Scripted eval metrics only.
    Eval,
    /// Unlock + MCP refuse-path honesty (tool not registered).
    McpRefuse {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    UnlockStatus {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::Compile {
            goal,
            path,
            name,
            force_playbook,
            world_id,
        } => compile_mission(&MissionGoal {
            goal,
            path,
            name,
            force_playbook,
            world_id,
        })
        .to_json(),
        Cmd::CiGate { root } => ci_gate_report(&root),
        Cmd::Eval => serde_json::to_value(run_scripted_eval()).expect("eval json"),
        Cmd::McpRefuse { root } => mcp_mission_refuse(&root),
        Cmd::UnlockStatus { root } => {
            let u = resolve_unlock(&root);
            serde_json::json!({
                "ticket": MISSION_TICKET,
                "unlock_id": UNLOCK_ID,
                "unlock_status": u.as_str(),
                "unlock_present": u.is_present(),
                "mcp_tools_new": 0,
                "note": "MCP mission tool is not registered by default; use library/bin/skill.",
            })
        }
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
