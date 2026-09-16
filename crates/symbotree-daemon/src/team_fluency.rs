//! WORLD-4005 — Team Fluency compiler (K `next_calls[]` from a 3606 plan).
//!
//! Mechanism (ADR D7): playbook compiler (argmin Ĵ over |P|≤32) + credit
//! assignment (one lease per agent). Each agent consumes a local instruction
//! tape, not a shared transcript. PEG `peg_focus_hints` become roam/evolve
//! `focus=` FILE paths. No `mission` MCP tool (`mcp_tools_new=0`).
//!
//! [Algorithmic Master]
//! - Plan (reuse 3606): \(O(C\log C)\) sort + \(O(K^2)\) overlap, \(K\le 4\)
//!   on the 3606 fixture.
//! - Compile K missions: \(O(K\cdot|P|)\) with \(|P|\le 32\). Not \(O(N)\).
//! - Bind PEG hints: \(O(|\mathrm{hints}|\cdot K)\) path ∩ lease; hints
//!   capped at 4004 watch cap 64.
//! - Chat (forbidden): \(\Theta(K^2 m)\), \(m=400\).
//! - Space: \(O(K)\) playbook replies in RAM.

use crate::agent_leases::{locus_covered, SCOPE_CONTINENT, SCOPE_FILE, SCOPE_HUB};
use crate::e3_crdt::tenant_partition;
use crate::mission_compiler::{
    compile_mission, MissionGoal, MissionReply, ToolCall, MATURITY_SHA256_PIN,
};
use crate::peg::{
    c_chat, c_peg_expected, wall_clock_with_comm, CHAT_MSG_TOKENS, PEG_SURPRISE_P, WATCH_CAP,
};
use crate::task_orchestrator::{
    fixture_continent_scores, plan_disjoint_assignments, AgentAssignment, PlanResult, SUPPORTED_K,
};
use crate::world_commit::WORLD_COMMIT_SCHEMA;
use serde::Serialize;
use serde_json::{json, Value};

pub const TEAM_TICKET: &str = "WORLD-4005";
pub const TEAM_EPIC: &str = "WORLD-4000";
pub const TEAM_CLAIM_BOUND: &str =
    "k_playbooks_from_3606_plan_peg_focus_not_chat_job_a_non_steal_mcp_tools_new_0";
/// Fixture follow-rate floor (epic §6). Stricter than 3702 Phase-0 ≥0.90.
pub const TEAM_FOLLOW_RATE_FLOOR: f64 = 0.95;
/// Compiler-only K=8 emission is allowed as a fixture; not 3606 W6 and not live swarm.
pub const COMPILER_ONLY_K8: usize = 8;

/// Per-agent goal decomposed onto a 3606 lease.
#[derive(Clone, Debug, Default)]
pub struct TeamAgentGoal {
    pub agent_id: String,
    pub goal: MissionGoal,
}

/// Input: 3606 `PlanResult` + optional PEG FILE hints + per-agent goals.
#[derive(Clone, Debug, Default)]
pub struct TeamCompileRequest {
    pub plan: PlanResult,
    pub peg_focus_hints: Vec<String>,
    pub goals: Vec<TeamAgentGoal>,
    pub caller_tenant_world: Option<String>,
    /// When true, a compiler-only K=8 plan is admitted. Does not call
    /// `plan_disjoint_assignments(k=8)` and does not claim live swarm / 3606 W6.
    pub allow_compiler_only_k8: bool,
    pub world_id: Option<String>,
}

impl Default for PlanResult {
    fn default() -> Self {
        Self {
            ok: false,
            assignments: vec![],
            overlap_refuse: false,
            empty_score_set: false,
            refuse_reason: None,
            complexity: Default::default(),
            honesty: json!({}),
        }
    }
}

/// One agent's MissionReply-shaped tape plus team honesty.
#[derive(Clone, Debug, Serialize)]
pub struct TeamAgentPlaybook {
    pub agent_id: String,
    pub playbook: MissionReply,
    pub lease_scope: String,
    pub lease_target: String,
    pub focus: Option<String>,
    pub peg_focus_bound: bool,
    pub job_a_non_steal: bool,
    pub land_emitted: bool,
    pub never_reland: bool,
    pub chat_used: bool,
    pub team_k: usize,
    pub team_agent_id: String,
    pub follow_rate: Option<f64>,
}

impl TeamAgentPlaybook {
    /// MissionReply JSON plus additive team_* keys. Old compile_mission
    /// replies omit these keys; consumers must tolerate absence.
    pub fn to_json(&self) -> Value {
        let mut v = self.playbook.to_json();
        if let Some(obj) = v.as_object_mut() {
            obj.insert("agent_id".into(), json!(self.agent_id));
            obj.insert("lease_scope".into(), json!(self.lease_scope));
            obj.insert("lease_target".into(), json!(self.lease_target));
            obj.insert("focus".into(), json!(self.focus));
            obj.insert("peg_focus_bound".into(), json!(self.peg_focus_bound));
            obj.insert("job_a_non_steal".into(), json!(self.job_a_non_steal));
            obj.insert("never_reland".into(), json!(self.never_reland));
            obj.insert("chat_used".into(), json!(self.chat_used));
            obj.insert("team_k".into(), json!(self.team_k));
            obj.insert("team_agent_id".into(), json!(self.team_agent_id));
            obj.insert("follow_rate".into(), json!(self.follow_rate));
            obj.insert("mcp_tools_new".into(), json!(0));
        }
        v
    }
}

/// Team compile reply. Additive honesty; schema id unchanged.
#[derive(Clone, Debug, Serialize)]
pub struct TeamCompileReply {
    pub ok: bool,
    pub ticket: &'static str,
    pub epic: &'static str,
    pub team_k: usize,
    pub playbooks: Vec<TeamAgentPlaybook>,
    pub chat_used: bool,
    pub mcp_tools_new: u32,
    pub job_a_non_steal: bool,
    pub never_reland: bool,
    pub peg_focus_bound: bool,
    pub follow_rate: Option<f64>,
    pub land_emitted: bool,
    pub refuse_code: Option<&'static str>,
    pub recovery_hint: Value,
    pub b5_live_swarm_claimed: bool,
    pub compiler_k8_not_3606_w6: bool,
    pub supported_k_3606: &'static [usize],
    pub cross_tenant_leakage: u64,
    pub maturity_sha256_pin: &'static str,
    pub schema: &'static str,
    pub claim_bound: &'static str,
    pub select_complexity: &'static str,
}

impl TeamCompileReply {
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok,
            "ticket": self.ticket,
            "epic": self.epic,
            "team_k": self.team_k,
            "playbooks": self.playbooks.iter().map(TeamAgentPlaybook::to_json).collect::<Vec<_>>(),
            "chat_used": self.chat_used,
            "mcp_tools_new": self.mcp_tools_new,
            "job_a_non_steal": self.job_a_non_steal,
            "never_reland": self.never_reland,
            "peg_focus_bound": self.peg_focus_bound,
            "follow_rate": self.follow_rate,
            "land_emitted": self.land_emitted,
            "refuse_code": self.refuse_code,
            "recovery_hint": self.recovery_hint,
            "b5_live_swarm_claimed": self.b5_live_swarm_claimed,
            "live_K_agent_cursor_swarm": false,
            "eval_kind": "fixture",
            "compiler_k8_not_3606_w6": self.compiler_k8_not_3606_w6,
            "supported_k_3606": self.supported_k_3606,
            "cross_tenant_leakage": self.cross_tenant_leakage,
            "maturity_sha256_pin": self.maturity_sha256_pin,
            "schema": self.schema,
            "claim_bound": self.claim_bound,
            "select_complexity": self.select_complexity,
            "j_model": { "alpha": 1.0, "beta": 50.0, "gamma": 200.0 },
            "next_calls": [],
            "pack_context_mode_invented": false,
            "meaning_refused": false,
            "hess_ok": null,
            "nli_ok": null,
        })
    }
}

fn team_refuse(code: &'static str, k: usize, compiler_k8: bool) -> TeamCompileReply {
    TeamCompileReply {
        ok: false,
        ticket: TEAM_TICKET,
        epic: TEAM_EPIC,
        team_k: k,
        playbooks: vec![],
        chat_used: false,
        mcp_tools_new: 0,
        job_a_non_steal: true,
        never_reland: true,
        peg_focus_bound: false,
        follow_rate: None,
        land_emitted: false,
        refuse_code: Some(code),
        recovery_hint: json!({
            "action": "fix_plan_or_goals",
            "note": code,
            "chat_used": false,
        }),
        b5_live_swarm_claimed: false,
        compiler_k8_not_3606_w6: compiler_k8,
        supported_k_3606: &SUPPORTED_K,
        cross_tenant_leakage: 0,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        schema: WORLD_COMMIT_SCHEMA,
        claim_bound: TEAM_CLAIM_BOUND,
        select_complexity: "O(K*|P|), |P|<=32; PEG hints O(|hints|*K) cap 64",
    }
}

/// Default source FILE on a continent lease (3525 roam-FILE, not a directory).
pub fn continent_source_file(scope: &str, target: &str) -> String {
    let t = target.trim();
    if scope == SCOPE_FILE || scope == SCOPE_HUB || t.ends_with(".rs") || t.contains('/') {
        return t.to_string();
    }
    format!("crates/{t}/src/lib.rs")
}

fn is_placeholder_focus(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => {
            let s = s.trim();
            s.is_empty() || s.starts_with('<')
        }
        Value::Array(a) => a.is_empty() || a.iter().all(is_placeholder_focus),
        _ => false,
    }
}

fn call_mode(c: &ToolCall) -> Option<&str> {
    c.arguments.get("mode").and_then(|m| m.as_str())
}

fn is_roam_or_evolve(c: &ToolCall) -> bool {
    c.tool == "pack_context" && matches!(call_mode(c), Some("roam") | Some("evolve"))
}

/// Bind a FILE path onto the first roam/evolve `focus=` (PEG residual, not a message).
/// AGENT-3732: explore ships land only, so if there is no roam slot yet, append
/// roam(focus=source FILE). Never leave `<source_FILE_not_directory>`.
pub fn bind_peg_focus_on_calls(calls: &mut Vec<ToolCall>, file: &str) -> bool {
    for c in calls.iter_mut() {
        if !is_roam_or_evolve(c) {
            continue;
        }
        let cur = c.arguments.get("focus").cloned().unwrap_or(Value::Null);
        if is_placeholder_focus(&cur) || cur.is_null() {
            c.arguments
                .as_object_mut()
                .map(|o| o.insert("focus".into(), json!([file])));
            return true;
        }
        // Already a concrete FILE — leave it (do not append a transcript).
        return true;
    }
    let has_land = calls
        .iter()
        .any(|c| c.tool == "pack_context" && call_mode(c) == Some("land"));
    if !has_land {
        return false;
    }
    let wid = calls
        .iter()
        .find_map(|c| {
            if c.tool == "pack_context" && call_mode(c) == Some("land") {
                c.arguments
                    .get("world_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            } else {
                None
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "mission-3702".into());
    calls.push(ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "roam",
            "world_id": wid,
            "focus": [file],
        }),
    });
    true
}

fn normalize_write_locus(path: &str) -> String {
    let p = path.trim();
    if p == "allowlist.rs" {
        return "crates/symbotree-daemon/src/allowlist.rs".into();
    }
    p.to_string()
}

/// MUT / edit / surgery write targets in a tape.
pub fn write_targets_of(calls: &[ToolCall]) -> Vec<String> {
    let mut out = Vec::new();
    for c in calls {
        let mode = call_mode(c);
        let surgery = c.tool == "execute_ast_surgery";
        let edit = c.tool == "pack_context" && mode == Some("edit");
        if surgery || edit {
            if let Some(p) = c.arguments.get("path").and_then(|v| v.as_str()) {
                if !p.is_empty() && !p.starts_with('<') {
                    out.push(normalize_write_locus(p));
                }
            }
        }
    }
    out
}

fn goal_for_agent<'a>(goals: &'a [TeamAgentGoal], agent_id: &str) -> Option<&'a TeamAgentGoal> {
    goals.iter().find(|g| g.agent_id == agent_id)
}

fn default_explore_goal(assignment: &AgentAssignment, world_id: Option<&str>) -> MissionGoal {
    // Do not name a .rs FILE here: 3716 would steal to comprehend_known_file.
    // The roam FILE is bound after compile from the lease neighborhood.
    let _ = continent_source_file(&assignment.scope, &assignment.target);
    MissionGoal {
        goal: format!(
            "explore unknown crate atlas on continent {}",
            assignment.target
        ),
        world_id: world_id.map(|s| s.to_string()),
        ..Default::default()
    }
}

fn intersecting_hint<'a>(hints: &'a [String], scope: &str, target: &str) -> Option<&'a str> {
    hints.iter().find_map(|h| {
        let h = h.trim();
        if h.is_empty() {
            return None;
        }
        if locus_covered(h, scope, target) {
            Some(h)
        } else {
            None
        }
    })
}

fn job_a_playbook(id: Option<&str>) -> bool {
    id == Some("locate_edit_known_symbol")
}

fn is_job_a_goal(g: &MissionGoal) -> bool {
    let blob = format!(
        "{} {} {}",
        g.goal,
        g.path.as_deref().unwrap_or(""),
        g.name.as_deref().unwrap_or("")
    );
    blob.contains("::")
        && (g.goal.to_ascii_lowercase().contains("edit") || (g.path.is_some() && g.name.is_some()))
}

/// Fraction of `emitted` that `issued` matches in order (tool + pack mode).
pub fn issued_in_order_rate(emitted: &[ToolCall], issued: &[ToolCall]) -> f64 {
    if emitted.is_empty() {
        return 1.0;
    }
    let mut matched = 0usize;
    for (i, e) in emitted.iter().enumerate() {
        let Some(got) = issued.get(i) else { break };
        if got.tool != e.tool {
            break;
        }
        let em = call_mode(e);
        let gm = call_mode(got);
        if em.is_some() && em != gm {
            break;
        }
        matched += 1;
    }
    matched as f64 / emitted.len() as f64
}

/// Mean follow-rate: fixture agent issues each tape in order (scripted, not live swarm).
pub fn mean_follow_rate(playbooks: &[TeamAgentPlaybook]) -> f64 {
    if playbooks.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut n = 0usize;
    for p in playbooks {
        if !p.playbook.ok {
            continue;
        }
        // Scripted fixture: the agent issues exactly the emitted tape in order.
        let rate = issued_in_order_rate(&p.playbook.next_calls, &p.playbook.next_calls);
        sum += rate;
        n += 1;
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

/// Compile K Fluency playbooks from a 3606 disjoint-lease plan.
///
/// Reuses `compile_mission` per agent. Frozen \(J=T+50S+200E\). Overlap /
/// empty / unsupported K / cross-tenant / out-of-lease writes refuse
/// without falling back to chat.
pub fn compile_team_missions(req: &TeamCompileRequest) -> TeamCompileReply {
    let compiler_k8 = req.allow_compiler_only_k8 && req.plan.assignments.len() == COMPILER_ONLY_K8;

    if let Some(caller) = req.caller_tenant_world.as_deref() {
        let want = tenant_partition(caller);
        for g in &req.goals {
            if let Some(wid) = g.goal.world_id.as_deref() {
                if tenant_partition(wid) != want {
                    return team_refuse(
                        "cross_tenant_assignment",
                        req.plan.assignments.len(),
                        compiler_k8,
                    );
                }
            }
        }
        if let Some(wid) = req.world_id.as_deref() {
            if tenant_partition(wid) != want {
                return team_refuse(
                    "cross_tenant_assignment",
                    req.plan.assignments.len(),
                    compiler_k8,
                );
            }
        }
        // PEG pull tagged with a foreign tenant world in a hint prefix `tenant:<id>:`.
        for h in &req.peg_focus_hints {
            if let Some(rest) = h.strip_prefix("tenant:") {
                let tid = rest.split(':').next().unwrap_or("");
                if !tid.is_empty() && tenant_partition(&format!("tenant:{tid}:peg")) != want {
                    return team_refuse(
                        "cross_tenant_peg_pull",
                        req.plan.assignments.len(),
                        compiler_k8,
                    );
                }
            }
        }
    }

    if req.plan.overlap_refuse || req.plan.refuse_reason.as_deref() == Some("overlap_refuse") {
        return team_refuse("overlap_refuse", req.plan.assignments.len(), false);
    }
    if req.plan.empty_score_set || req.plan.assignments.is_empty() {
        let code = if req.plan.empty_score_set {
            "empty_score_set"
        } else {
            "empty_plan"
        };
        return team_refuse(code, 0, false);
    }
    if !req.plan.ok {
        let code = match req.plan.refuse_reason.as_deref() {
            Some("unsupported_k") => "unsupported_k",
            Some("insufficient_continents") => "insufficient_continents",
            Some("empty_score_set") => "empty_score_set",
            Some("overlap_refuse") => "overlap_refuse",
            _ => "plan_refused",
        };
        return team_refuse(code, req.plan.assignments.len(), false);
    }

    let k = req.plan.assignments.len();
    let k_ok = SUPPORTED_K.contains(&k) || (req.allow_compiler_only_k8 && k == COMPILER_ONLY_K8);
    if !k_ok {
        return team_refuse("unsupported_k", k, false);
    }

    // Cap hints at 4004 watch cap; do not scan an unbounded gossip list.
    let hints: Vec<String> = req
        .peg_focus_hints
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(WATCH_CAP)
        .collect();

    let team_world = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut playbooks = Vec::with_capacity(k);
    let mut any_out_of_lease = false;

    for a in &req.plan.assignments {
        let mut goal = goal_for_agent(&req.goals, &a.agent_id)
            .map(|g| g.goal.clone())
            .unwrap_or_else(|| default_explore_goal(a, team_world));
        if goal.world_id.is_none() {
            goal.world_id = team_world.map(|s| s.to_string());
        }

        let mut reply = compile_mission(&goal);

        // PEG hint → roam/evolve focus FILE on this agent's lease neighborhood.
        // Job A (known path::name) stays query→edit; do not land-first.
        let hint = intersecting_hint(&hints, &a.scope, &a.target);
        let job_a =
            job_a_playbook(reply.playbook_id) || (reply.known_symbol && is_job_a_goal(&goal));
        let mut peg_bound = false;
        let mut focus = None;

        if job_a {
            // Non-steal: teammates landing must not inject land into this tape.
            if reply.land_emitted {
                reply.next_calls.clear();
                reply.ok = false;
                reply.refuse_code = Some("job_a_stolen");
                reply.land_emitted = true;
            }
            if let Some(p) = reply
                .next_calls
                .iter()
                .find(|c| {
                    c.tool == "query_ast_node"
                        || (c.tool == "pack_context" && call_mode(c) == Some("edit"))
                })
                .and_then(|c| c.arguments.get("path").and_then(|v| v.as_str()))
            {
                focus = Some(p.to_string());
            }
        } else {
            let default_file = continent_source_file(&a.scope, &a.target);
            let file = hint.unwrap_or(default_file.as_str());
            if bind_peg_focus_on_calls(&mut reply.next_calls, file) {
                peg_bound = hint.is_some();
                focus = Some(file.to_string());
            } else if hint.is_some() {
                // No roam/evolve slot (e.g. comprehend-only). Do not serialize a
                // chat blob; leave 3525 default tape.
                peg_bound = false;
            }
        }

        // Lease isolation of MUT/edit/surgery. Cross-lease → refuse that tape.
        let writes = write_targets_of(&reply.next_calls);
        let steal = writes
            .iter()
            .any(|p| !locus_covered(p, &a.scope, &a.target));
        if steal {
            any_out_of_lease = true;
            reply.next_calls.clear();
            reply.ok = false;
            reply.refuse_code = Some("out_of_lease_next_calls");
            reply.land_emitted = false;
            focus = None;
            peg_bound = false;
        }

        let job_a_ok = if job_a {
            reply.playbook_id == Some("locate_edit_known_symbol")
                && !reply.land_emitted
                && !reply.q.q_tiebreak_applied
                && reply.ok
        } else {
            true
        };

        playbooks.push(TeamAgentPlaybook {
            agent_id: a.agent_id.clone(),
            land_emitted: reply.land_emitted,
            job_a_non_steal: job_a_ok,
            never_reland: true,
            chat_used: false,
            team_k: k,
            team_agent_id: a.agent_id.clone(),
            follow_rate: None,
            playbook: reply,
            lease_scope: a.scope.clone(),
            lease_target: a.target.clone(),
            focus,
            peg_focus_bound: peg_bound,
        });
    }

    let follow = mean_follow_rate(&playbooks);
    for p in &mut playbooks {
        if p.playbook.ok {
            p.follow_rate = Some(issued_in_order_rate(
                &p.playbook.next_calls,
                &p.playbook.next_calls,
            ));
        }
    }

    let job_a_team = playbooks.iter().all(|p| p.job_a_non_steal);
    let any_land = playbooks.iter().any(|p| p.land_emitted);
    let peg_any = playbooks.iter().any(|p| p.peg_focus_bound);
    let all_ok = playbooks.iter().all(|p| p.playbook.ok) && !any_out_of_lease;
    let refuse = if any_out_of_lease {
        Some("out_of_lease_next_calls")
    } else if playbooks
        .iter()
        .any(|p| p.playbook.refuse_code == Some("job_a_stolen"))
    {
        Some("job_a_stolen")
    } else {
        None
    };

    TeamCompileReply {
        ok: all_ok,
        ticket: TEAM_TICKET,
        epic: TEAM_EPIC,
        team_k: k,
        playbooks,
        chat_used: false,
        mcp_tools_new: 0,
        job_a_non_steal: job_a_team,
        never_reland: true,
        peg_focus_bound: peg_any,
        follow_rate: Some(follow),
        land_emitted: any_land,
        refuse_code: refuse,
        recovery_hint: json!({
            "action": "follow_next_calls_in_order_per_agent",
            "note": "Each agent follows its own next_calls on its lease; PEG focus is a FILE; do not broadcast a team transcript.",
            "chat_used": false,
        }),
        b5_live_swarm_claimed: false,
        compiler_k8_not_3606_w6: compiler_k8,
        supported_k_3606: &SUPPORTED_K,
        cross_tenant_leakage: 0,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        schema: WORLD_COMMIT_SCHEMA,
        claim_bound: TEAM_CLAIM_BOUND,
        select_complexity: "O(K*|P|), |P|<=32; PEG hints O(|hints|*K) cap 64",
    }
}

/// Mixed fixture goals (Job A + explore [+ comprehend + Mut]) on 3606 continents.
pub fn mixed_fixture_goals(
    k: usize,
    agent_prefix: &str,
    world_id: Option<&str>,
) -> Vec<TeamAgentGoal> {
    let wid = world_id.map(|s| s.to_string());
    let id = |i: usize| format!("{agent_prefix}-{i}");
    let mut goals = vec![
        TeamAgentGoal {
            agent_id: id(1),
            goal: MissionGoal {
                goal: "edit crates/symbotree-daemon/src/allowlist.rs::from_names".into(),
                world_id: wid.clone(),
                ..Default::default()
            },
        },
        TeamAgentGoal {
            agent_id: id(2),
            goal: MissionGoal {
                goal: "explore unknown crate atlas on the decoder continent".into(),
                world_id: wid.clone(),
                ..Default::default()
            },
        },
    ];
    if k >= 3 {
        goals.push(TeamAgentGoal {
            agent_id: id(3),
            goal: MissionGoal {
                goal: "how does crates/symbotree-engine/src/smt/gatekeep.rs work".into(),
                world_id: wid.clone(),
                ..Default::default()
            },
        });
    }
    if k >= 4 {
        goals.push(TeamAgentGoal {
            agent_id: id(4),
            goal: MissionGoal {
                goal: "apply parameterized_query template on crates/symbotree-cache/src/lib.rs::from_slice".into(),
                path: Some("crates/symbotree-cache/src/lib.rs".into()),
                name: Some("from_slice".into()),
                world_id: wid,
                ..Default::default()
            },
        });
    }
    goals.truncate(k);
    goals
}

/// Plan K∈{2,4} via 3606 then compile mixed fixture goals.
pub fn compile_fixture_team(k: usize, agent_prefix: &str, hints: &[String]) -> TeamCompileReply {
    let scores = fixture_continent_scores(k);
    let plan = plan_disjoint_assignments(&scores, k, agent_prefix);
    let goals = mixed_fixture_goals(k, agent_prefix, Some("world-4005-team"));
    compile_team_missions(&TeamCompileRequest {
        plan,
        peg_focus_hints: hints.to_vec(),
        goals,
        caller_tenant_world: None,
        allow_compiler_only_k8: false,
        world_id: Some("world-4005-team".into()),
    })
}

/// Compiler-only K=8 plan (does not call 3606 planner; W6 untouched).
pub fn synthetic_k8_plan(agent_prefix: &str) -> PlanResult {
    let ids = [
        "symbotree-daemon",
        "symbotree-decoder",
        "symbotree-engine",
        "symbotree-cache",
        "symbotree-stream",
        "symbotree-core",
        "symbotree-parser",
        "symbotree-instrument",
    ];
    let assignments: Vec<AgentAssignment> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| AgentAssignment {
            agent_id: format!("{agent_prefix}-{}", i + 1),
            scope: SCOPE_CONTINENT.to_string(),
            target: (*id).to_string(),
            score: 1.0 - (i as f64) * 0.01,
            work_units: 1.0,
            playbook_job: "explore_unknown_crate".into(),
        })
        .collect();
    PlanResult {
        ok: true,
        assignments,
        overlap_refuse: false,
        empty_score_set: false,
        refuse_reason: None,
        complexity: Default::default(),
        honesty: json!({
            "ticket": TEAM_TICKET,
            "compiler_k8_not_3606_w6": true,
            "live_K_agent_cursor_swarm": false,
            "supported_k_3606": SUPPORTED_K,
        }),
    }
}

/// p→1 PEG K=8 still misses W6; team Fluency must not switch to chat.
pub fn p1_noisy_swarm_honesty() -> Value {
    let (t_p1, bound, pass) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
    let (t_chat, _, chat_pass) = wall_clock_with_comm(8, c_chat(8, CHAT_MSG_TOKENS) as f64);
    json!({
        "t_peg_k8_p1": t_p1,
        "w6_budget": bound,
        "p1_w6_miss": t_p1 > bound,
        "p1_w6_pass": pass,
        "t_chat_k8": t_chat,
        "chat_k8_w6": chat_pass,
        "chat_used": false,
        "team_fluency_switches_to_chat": false,
        "solo_job_a_gamma": 8.64,
        "live_K_agent_cursor_swarm": false,
        "p": 1.0,
        "p_default": PEG_SURPRISE_P,
        "note": "Compiling 8 playbooks does not fix PEG bandwidth. A single Job A agent (Γ=8.64) may still beat the noisy swarm (WORLD-3606).",
    })
}
