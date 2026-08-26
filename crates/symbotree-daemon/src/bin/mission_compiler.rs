//! AGENT-3702 — Mission compiler CLI (not an MCP tool by default).
//!
//! Emits `{ playbook_id, next_calls[], J_estimate, stop_when, recovery_hint, refuse_if[] }`.
//! MCP `mission` remains locked unless `human_unlock_3702_mcp_mission` — and even then
//! this ticket keeps `mcp_tools_new=0` (library/bin/skill first).

use clap::{Parser, Subcommand};
use serde_json::Value;
use std::path::{Path, PathBuf};
use symbotree_daemon::mission_compiler::{
    ci_gate_report, compile_mission, mcp_mission_refuse, resolve_unlock, run_scripted_eval,
    MissionGoal, ToolCall, MISSION_TICKET, UNLOCK_ID,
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
        /// AGENT-3716: JSON object (or path to JSON file) of the last MCP reply.
        #[arg(long)]
        last_reply: Option<String>,
        /// AGENT-3716: JSON object of the tool call that produced last_reply.
        #[arg(long)]
        last_call: Option<String>,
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

fn parse_json_or_path(raw: &str) -> Value {
    let p = Path::new(raw);
    let text = if p.is_file() {
        std::fs::read_to_string(p).unwrap_or_else(|_| raw.to_string())
    } else {
        raw.to_string()
    };
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn parse_last_call(raw: &str) -> Option<ToolCall> {
    let v = parse_json_or_path(raw);
    let tool = v.get("tool")?.as_str()?.to_string();
    let arguments = v.get("arguments").cloned().unwrap_or(serde_json::json!({}));
    Some(ToolCall { tool, arguments })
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
            last_reply,
            last_call,
        } => compile_mission(&MissionGoal {
            goal,
            path,
            name,
            force_playbook,
            world_id,
            last_reply: last_reply.as_deref().map(parse_json_or_path),
            last_call: last_call.as_deref().and_then(parse_last_call),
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
