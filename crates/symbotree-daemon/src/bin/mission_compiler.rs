//! AGENT-3702 — Mission compiler CLI (not an MCP tool by default).
//!
//! Emits `{ playbook_id, next_calls[], J_estimate, stop_when, recovery_hint, refuse_if[] }`.
//! MCP `mission` remains locked unless `human_unlock_3702_mcp_mission` — and even then
//! this ticket keeps `mcp_tools_new=0` (library/bin/skill first).

use clap::{Parser, Subcommand};
use serde_json::Value;
use std::path::{Path, PathBuf};
use symbotree_daemon::mission_compiler::{
    ci_gate_report, compile_mission, mcp_mission_refuse, playbook_fingerprint_sidecar,
    resolve_unlock, run_scripted_eval, MissionGoal, ToolCall, MISSION_TICKET,
    PLAYBOOKS_FINGERPRINT_SIDECAR_REL, UNLOCK_ID,
};
use symbotree_daemon::task_orchestrator::{
    fixture_continent_scores, plan_disjoint_assignments, PlanResult,
};
use symbotree_daemon::team_fluency::{
    compile_team_missions, mixed_fixture_goals, synthetic_k8_plan, TeamAgentGoal,
    TeamCompileRequest, COMPILER_ONLY_K8,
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
        /// AGENT-3717: JSON object (or path to JSON file) of the last MCP reply.
        #[arg(long)]
        last_reply: Option<String>,
        /// AGENT-3717: JSON object of the tool call that produced last_reply.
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
    /// AGENT-3742: rewrite the committed PLAYBOOKS/mcp_tools fingerprint sidecar.
    /// CI never does this; drift fails the lock test instead.
    UpdateFingerprints {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// WORLD-4005: compile K Fluency playbooks from a 3606 plan (not an MCP tool).
    CompileTeam {
        #[arg(long, default_value_t = 2)]
        k: usize,
        #[arg(long, default_value = "world-4005")]
        agent_prefix: String,
        #[arg(long, default_value = "world-4005-team")]
        world_id: String,
        /// JSON array of {agent_id, goal, path?, name?, last_reply?, last_call?}.
        #[arg(long)]
        goals_json: Option<String>,
        /// PEG focus hint FILE paths (repeatable).
        #[arg(long)]
        peg_hint: Vec<String>,
        #[arg(long)]
        caller_tenant_world: Option<String>,
        /// Compiler-only K=8 fixture (does not expand 3606 SUPPORTED_K / not live swarm).
        #[arg(long, default_value_t = false)]
        allow_compiler_k8: bool,
        /// Optional PlanResult JSON; default is fixture_continent_scores + plan_disjoint.
        #[arg(long)]
        plan_json: Option<String>,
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

fn parse_team_goals(raw: &str, world_id: &str) -> Vec<TeamAgentGoal> {
    let v = parse_json_or_path(raw);
    let Some(arr) = v.as_array() else {
        return vec![];
    };
    arr.iter()
        .filter_map(|item| {
            let agent_id = item.get("agent_id")?.as_str()?.to_string();
            let goal = item
                .get("goal")
                .and_then(|g| g.as_str())
                .unwrap_or("")
                .to_string();
            let path = item
                .get("path")
                .and_then(|p| p.as_str())
                .map(|s| s.to_string());
            let name = item
                .get("name")
                .and_then(|p| p.as_str())
                .map(|s| s.to_string());
            let last_reply = item.get("last_reply").cloned();
            let last_call = item.get("last_call").and_then(|c| {
                let tool = c.get("tool")?.as_str()?.to_string();
                let arguments = c.get("arguments").cloned().unwrap_or(serde_json::json!({}));
                Some(ToolCall { tool, arguments })
            });
            let force_playbook = item
                .get("force_playbook")
                .and_then(|p| p.as_str())
                .map(|s| s.to_string());
            let wid = item
                .get("world_id")
                .and_then(|w| w.as_str())
                .map(|s| s.to_string())
                .or_else(|| Some(world_id.to_string()));
            Some(TeamAgentGoal {
                agent_id,
                goal: MissionGoal {
                    goal,
                    path,
                    name,
                    force_playbook,
                    world_id: wid,
                    last_reply,
                    last_call,
                },
            })
        })
        .collect()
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
        Cmd::CompileTeam {
            k,
            agent_prefix,
            world_id,
            goals_json,
            peg_hint,
            caller_tenant_world,
            allow_compiler_k8,
            plan_json,
        } => {
            let plan: PlanResult = if let Some(raw) = plan_json.as_deref() {
                serde_json::from_value(parse_json_or_path(raw)).unwrap_or_else(|_| PlanResult {
                    ok: false,
                    assignments: vec![],
                    overlap_refuse: false,
                    empty_score_set: true,
                    refuse_reason: Some("plan_json_invalid".into()),
                    complexity: Default::default(),
                    honesty: serde_json::json!({}),
                })
            } else if allow_compiler_k8 && k == COMPILER_ONLY_K8 {
                synthetic_k8_plan(&agent_prefix)
            } else {
                let scores = fixture_continent_scores(k);
                plan_disjoint_assignments(&scores, k, &agent_prefix)
            };
            let goals = if let Some(raw) = goals_json.as_deref() {
                parse_team_goals(raw, &world_id)
            } else {
                mixed_fixture_goals(k, &agent_prefix, Some(&world_id))
            };
            compile_team_missions(&TeamCompileRequest {
                plan,
                peg_focus_hints: peg_hint,
                goals,
                caller_tenant_world,
                allow_compiler_only_k8: allow_compiler_k8,
                world_id: Some(world_id),
            })
            .to_json()
        }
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
        Cmd::UpdateFingerprints { root, out } => {
            let dest = out.unwrap_or_else(|| root.join(PLAYBOOKS_FINGERPRINT_SIDECAR_REL));
            let sidecar = playbook_fingerprint_sidecar();
            let body = serde_json::to_string_pretty(&sidecar).expect("fingerprint json") + "\n";
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&dest, &body).expect("write fingerprint sidecar");
            serde_json::json!({
                "ok": true,
                "ticket": "AGENT-3742",
                "path": dest.display().to_string(),
                "catalog_size": sidecar.get("catalog_size"),
                "playbook_rows": sidecar.get("playbooks").and_then(|v| v.as_array()).map(|a| a.len()),
                "mcp_tool_rows": sidecar.get("mcp_tools").and_then(|v| v.as_array()).map(|a| a.len()),
                "mcp_tools_new": 0,
                "note": "explicit regen only; compile_mission never writes this sidecar",
            })
        }
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
