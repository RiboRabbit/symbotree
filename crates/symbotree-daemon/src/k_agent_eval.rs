//! WORLD-4007 — K-agent PEG vs chat vs solo eval harness (B5).
//!
//! Library (+ optional thin bin). **Not** an MCP tool. **Not** a
//! `pack_context` mode (`eval` / `swarm` / `bench` / `chat` / `gossip`
//! remain uninvented). Chat is an *eval arm* (ADR D4 + D7), never a
//! Fluency transport. `mcp_tools_new=0`.
//!
//! Reuses [`crate::peg::wall_clock_with_comm`], [`crate::peg::c_peg_expected`],
//! [`crate::peg::c_chat`] and WORLD-3606 [`crate::task_orchestrator::plan_disjoint_assignments`].
//! Does **not** fork a second W6 algebra. Does **not** retune B4 constants
//! (\(p=0.25\), \(s=4\), \(e=80\), \(m=400\)) or `PEG_TAU=0`.
//!
//! [Cognitive Neuroscientist]: mechanism = **predictive-processing bandwidth**
//! (cortex transmits prediction error, not the full stream) vs **all-to-all
//! broadcast**. Borrowed property: measure whether stigmergy (PEG) beats
//! transcript chat on wall-clock under scarce attention \(B\). We did **not**
//! implement cortex. A single Job A agent (\(\Gamma=8.64\)) already beats a
//! noisy \(p\to 1\) swarm on the closed form; the harness is allowed to
//! *report that*.
//!
//! [AI/ML]: this is an *eval*, not training. No online fit of \(p\), \(\tau\),
//! or W6. Credit assignment stays per-lease (3605). Fixture follow-rate is
//! **not** a live swarm.
//!
//! [Algorithmic Master]
//! - PEG expected tokens: \(\mathbb{E}[C_{\mathrm{PEG}}]=Kpse\). Default
//!   \(K=8,p=0.25,s=4,e=80\to 640\).
//! - Chat: \(C_{\mathrm{chat}}=K(K-1)m\). \(K=8,m=400\to 22400\).
//!   Ratio \(640/22400\approx 1/35\le 1/K=1/8\) (B4).
//! - W6 work-unit bound: \(\mathrm{wall}\le\mathrm{solo}/(0.6K)\) with
//!   \(\mathrm{solo}=K\cdot 10\) so the bound is \(10/0.6\approx 16.67\)
//!   for every \(K\) (WORLD-3606). PEG \(p=0.25\): \(T=13.28\le 16.67\)
//!   pass. Chat: \(T=56.8\) fail. PEG \(p=1\): \(T=17.12>16.67\) miss.
//! - Job A pin \(\Gamma=1900/220\approx 8.64\) is a **\(J\)-ratio**, not the
//!   Amdahl \(T\). Compared to \(T_{p=1}=17.12\) as required; units differ
//!   and the harness reports that. \(8.64/(0.6\cdot 8)=1.8\) is **not**
//!   the W6 bound (do not mix \(\Gamma\) into the work-unit algebra).
//! - Eval: \(O(1)\) closed form per \((\mathrm{arm},K)\) plus \(O(K\cdot|P|)\)
//!   if it compiles tapes. Not \(\Theta(N)\) corpus. Not \(\Theta(K^2 m)\)
//!   product chat.
//!
//! Honesty: `live_K_agent_cursor_swarm=true` **iff** a real multi-client
//! Cursor swarm was timed (documented `world_id`/`session_id`, \(K\) agents,
//! measured wall-clock, not a single-process loop). Estimator / fixture /
//! `compile_team_missions` / LOAD=0 closed form → `false`.

use crate::engram_replay::ENGRAM_E;
use crate::mission_compiler::{compile_mission, MissionGoal};
use crate::peg::{
    c_chat, c_peg_expected, refuse_chat_protocol, wall_clock_with_comm, CHAT_MSG_TOKENS,
    PEG_SURPRISE_P, TOUCHED_SITES,
};
use crate::task_orchestrator::{
    fixture_continent_scores, plan_disjoint_assignments, SUPPORTED_K,
};
use crate::team_fluency::{
    compile_team_missions, mixed_fixture_goals, synthetic_k8_plan, TeamCompileRequest,
    COMPILER_ONLY_K8,
};
use crate::world_commit::WORLD_COMMIT_SCHEMA;
use serde::Serialize;
use serde_json::{json, Value};

pub const EVAL_TICKET: &str = "WORLD-4007";
pub const EVAL_EPIC: &str = "WORLD-4000";
pub const EVAL_CLAIM_BOUND: &str =
    "peg_vs_chat_vs_solo_w6_honest_eval_kind_live_swarm_not_from_estimator";
/// Job A \(\Gamma=J_{\mathrm{naive}}/J_{\mathrm{opt}}=1900/220\) pin (3606 / 4001).
pub const SOLO_JOB_A_GAMMA: f64 = 8.64;
pub const SOLO_JOB_A_J: f64 = 220.0;
pub const SOLO_JOB_A_J_NAIVE: f64 = 1900.0;
/// Estimator closed-form pins (WORLD-4001 / 4004; not live swarm).
pub const T_PEG_K8_P025: f64 = 13.28;
pub const T_CHAT_K8: f64 = 56.8;
pub const T_PEG_K8_P1: f64 = 17.12;
pub const W6_BOUND_PIN: f64 = 16.67;

const _: () = {
    assert!(CHAT_MSG_TOKENS == 400);
    assert!(TOUCHED_SITES == 4);
    assert!(ENGRAM_E == 80);
};

/// Eval arm. Chat is measured as a *counterfactual*, never shipped as protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalArm {
    Peg,
    Chat,
    SoloJobA,
}

impl EvalArm {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Peg => "peg",
            Self::Chat => "chat",
            Self::SoloJobA => "solo_job_a",
        }
    }
}

/// How the numbers were produced. Estimator/fixture cannot claim a live swarm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalKind {
    Fixture,
    Estimator,
    LiveSwarm,
}

impl EvalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fixture => "fixture",
            Self::Estimator => "estimator",
            Self::LiveSwarm => "live_swarm",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "fixture" => Some(Self::Fixture),
            "estimator" => Some(Self::Estimator),
            "live_swarm" => Some(Self::LiveSwarm),
            _ => None,
        }
    }
}

/// Documented multi-client Cursor swarm timing. Empty / single-process → not live.
#[derive(Debug, Clone, Default)]
pub struct LiveSwarmTiming {
    pub k_agents: usize,
    pub wall_clock: f64,
    pub world_id: String,
    pub session_id: String,
    pub host_count: usize,
    /// True when the "swarm" was a for-loop in one process (forbidden claim).
    pub single_process_loop: bool,
}

/// Input. `claimed_live` is ignored unless [`live_swarm_honest`] holds.
#[derive(Debug, Clone)]
pub struct EvalRequest {
    pub arm: EvalArm,
    pub k: usize,
    pub p: f64,
    pub eval_kind: EvalKind,
    pub live: Option<LiveSwarmTiming>,
    /// When true, compile 3606/4005 tapes (\(O(K\cdot|P|)\)); K=8 uses the
    /// compiler-only plan labeled `compiler_k8_not_3606_w6`.
    pub compile_tapes: bool,
    pub world_id: Option<String>,
    /// Caller-supplied claim; honesty law overrides.
    pub claimed_live: bool,
}

impl Default for EvalRequest {
    fn default() -> Self {
        Self {
            arm: EvalArm::Peg,
            k: 4,
            p: PEG_SURPRISE_P,
            eval_kind: EvalKind::Fixture,
            live: None,
            compile_tapes: false,
            world_id: None,
            claimed_live: false,
        }
    }
}

/// Additive honesty report. Schema id unchanged. Old replies without these
/// fields still parse (this struct is the eval surface, not WorldCommit).
#[derive(Debug, Clone, Serialize)]
pub struct EvalReport {
    pub ok: bool,
    pub ticket: &'static str,
    pub epic: &'static str,
    pub arm: &'static str,
    pub k: usize,
    pub wall_clock: f64,
    pub w6_bound: f64,
    pub w6_pass: bool,
    #[serde(rename = "live_K_agent_cursor_swarm")]
    pub live_k_agent_cursor_swarm: bool,
    pub eval_kind: &'static str,
    pub mcp_tools_new: u32,
    pub chat_used: bool,
    pub comm_tokens: f64,
    pub p: f64,
    pub solo_job_a_gamma: f64,
    pub land_emitted: bool,
    pub j_locate_edit: Option<f64>,
    pub compiler_k8_not_3606_w6: bool,
    pub supported_k_3606: &'static [usize],
    pub refuse_code: Option<&'static str>,
    pub protocol_refused: Option<&'static str>,
    pub solo_beats_p1_peg_k8: bool,
    pub p1_w6_miss: bool,
    pub switches_to_chat: bool,
    pub schema: &'static str,
    pub claim_bound: &'static str,
    pub plan_ok: Option<bool>,
    pub tapes_compiled: usize,
    pub host_count: Option<usize>,
    pub live_world_id: Option<String>,
    pub live_session_id: Option<String>,
}

impl EvalReport {
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok,
            "ticket": self.ticket,
            "epic": self.epic,
            "arm": self.arm,
            "k": self.k,
            "wall_clock": self.wall_clock,
            "w6_bound": self.w6_bound,
            "w6_pass": self.w6_pass,
            "live_K_agent_cursor_swarm": self.live_k_agent_cursor_swarm,
            "eval_kind": self.eval_kind,
            "mcp_tools_new": self.mcp_tools_new,
            "chat_used": self.chat_used,
            "comm_tokens": self.comm_tokens,
            "p": self.p,
            "solo_job_a_gamma": self.solo_job_a_gamma,
            "land_emitted": self.land_emitted,
            "j_locate_edit": self.j_locate_edit,
            "compiler_k8_not_3606_w6": self.compiler_k8_not_3606_w6,
            "supported_k_3606": self.supported_k_3606,
            "refuse_code": self.refuse_code,
            "protocol_refused": self.protocol_refused,
            "solo_beats_p1_peg_k8": self.solo_beats_p1_peg_k8,
            "p1_w6_miss": self.p1_w6_miss,
            "switches_to_chat": self.switches_to_chat,
            "schema": self.schema,
            "claim_bound": self.claim_bound,
            "plan_ok": self.plan_ok,
            "tapes_compiled": self.tapes_compiled,
            "host_count": self.host_count,
            "live_world_id": self.live_world_id,
            "live_session_id": self.live_session_id,
            "pack_context_mode_invented": false,
            "chat_bus_shipped": false,
            "j_model": { "alpha": 1.0, "beta": 50.0, "gamma": 200.0 },
        })
    }
}

/// `true` ⇔ a real multi-client Cursor swarm was timed.
///
/// `false` ⇔ estimator, unit fixture, `compile_team_missions`, LOAD=0
/// closed form, single-process loop, missing world/session ids, or
/// `host_count < 2`.
pub fn live_swarm_honest(kind: EvalKind, live: Option<&LiveSwarmTiming>, k: usize) -> bool {
    if kind != EvalKind::LiveSwarm {
        return false;
    }
    let Some(l) = live else {
        return false;
    };
    !l.single_process_loop
        && !l.world_id.trim().is_empty()
        && !l.session_id.trim().is_empty()
        && l.k_agents == k
        && l.k_agents >= 2
        && l.host_count >= 2
        && l.wall_clock.is_finite()
        && l.wall_clock > 0.0
}

fn p1_peg_k8_wall() -> f64 {
    wall_clock_with_comm(8, c_peg_expected(8, 1.0, TOUCHED_SITES, ENGRAM_E)).0
}

/// Closed-form + optional tape compile. Never sets live swarm from estimator.
pub fn evaluate(req: &EvalRequest) -> EvalReport {
    let live_ok = live_swarm_honest(req.eval_kind, req.live.as_ref(), req.k);
    // Honesty law overrides any caller claim (fixture/estimator cannot).
    let _ = req.claimed_live;
    let live_flag = live_ok && req.eval_kind == EvalKind::LiveSwarm;
    let kind = if live_flag {
        EvalKind::LiveSwarm
    } else if req.eval_kind == EvalKind::LiveSwarm {
        // Claimed live but undocumented → estimator honesty, not a fake swarm.
        EvalKind::Estimator
    } else {
        req.eval_kind
    };

    let compiler_k8 = req.k == COMPILER_ONLY_K8 && !live_flag;
    let p = if req.arm == EvalArm::Peg {
        req.p
    } else {
        PEG_SURPRISE_P
    };

    let (comm, wall, bound, w6_pass, land_emitted, j_locate, protocol_refused) = match req.arm {
        EvalArm::Peg => {
            let c = c_peg_expected(req.k.max(1), p, TOUCHED_SITES, ENGRAM_E);
            let (t_est, b, pass_est) = wall_clock_with_comm(req.k.max(1), c);
            if live_flag {
                let t = req.live.as_ref().map(|l| l.wall_clock).unwrap_or(t_est);
                (c, t, b, t <= b + 1e-9, false, None, None)
            } else {
                (c, t_est, b, pass_est, false, None, None)
            }
        }
        EvalArm::Chat => {
            // Counterfactual measure; product path stays chat_used=false.
            let _ = refuse_chat_protocol();
            let c = c_chat(req.k.max(1), CHAT_MSG_TOKENS) as f64;
            let (t, b, pass) = wall_clock_with_comm(req.k.max(1), c);
            (
                c,
                t,
                b,
                pass,
                false,
                None,
                Some("chat_protocol_forbidden"),
            )
        }
        EvalArm::SoloJobA => {
            // Γ pin (ratio), compared to p→1 PEG K=8 T=17.12 on the closed form.
            let (_, b, _) = wall_clock_with_comm(8, 0.0);
            let mut j = Some(SOLO_JOB_A_J);
            let mut land = false;
            if req.compile_tapes {
                let reply = compile_mission(&MissionGoal {
                    goal: "edit allowlist.rs::from_names".into(),
                    ..Default::default()
                });
                land = reply.land_emitted;
                j = reply.j_estimate;
            }
            (
                0.0,
                SOLO_JOB_A_GAMMA,
                b,
                SOLO_JOB_A_GAMMA <= b + 1e-9,
                land,
                j,
                None,
            )
        }
    };

    let t_p1 = p1_peg_k8_wall();
    let p1_miss = t_p1 > W6_BOUND_PIN - 0.01;
    let solo_beats = SOLO_JOB_A_GAMMA < t_p1;

    let mut plan_ok = None;
    let mut tapes = 0usize;
    let mut refuse = None;
    if req.compile_tapes && req.arm != EvalArm::SoloJobA {
        let prefix = req.world_id.as_deref().unwrap_or("world-4007-eval");
        let (team, pok) = compile_eval_tapes(req.k, prefix, live_flag);
        plan_ok = Some(pok);
        tapes = team.playbooks.len();
        if !team.ok {
            refuse = team.refuse_code;
        }
        // Product path: compiling tapes never uses chat.
        debug_assert!(!team.chat_used);
        debug_assert_eq!(team.mcp_tools_new, 0);
        debug_assert!(!team.b5_live_swarm_claimed);
    } else if req.compile_tapes && req.arm == EvalArm::SoloJobA {
        tapes = 1;
        plan_ok = Some(true);
    }

    EvalReport {
        ok: refuse.is_none(),
        ticket: EVAL_TICKET,
        epic: EVAL_EPIC,
        arm: req.arm.as_str(),
        k: req.k,
        wall_clock: wall,
        w6_bound: bound,
        w6_pass,
        live_k_agent_cursor_swarm: live_flag,
        eval_kind: kind.as_str(),
        mcp_tools_new: 0,
        chat_used: false,
        comm_tokens: comm,
        p,
        solo_job_a_gamma: SOLO_JOB_A_GAMMA,
        land_emitted,
        j_locate_edit: j_locate,
        compiler_k8_not_3606_w6: compiler_k8,
        supported_k_3606: &SUPPORTED_K,
        refuse_code: refuse,
        protocol_refused,
        solo_beats_p1_peg_k8: solo_beats,
        p1_w6_miss: p1_miss,
        switches_to_chat: false,
        schema: WORLD_COMMIT_SCHEMA,
        claim_bound: EVAL_CLAIM_BOUND,
        plan_ok,
        tapes_compiled: tapes,
        host_count: req.live.as_ref().map(|l| l.host_count),
        live_world_id: req.live.as_ref().map(|l| l.world_id.clone()),
        live_session_id: req.live.as_ref().map(|l| l.session_id.clone()),
    }
}

fn compile_eval_tapes(
    k: usize,
    prefix: &str,
    live_flag: bool,
) -> (crate::team_fluency::TeamCompileReply, bool) {
    if SUPPORTED_K.contains(&k) {
        let scores = fixture_continent_scores(k);
        let plan = plan_disjoint_assignments(&scores, k, prefix);
        let pok = plan.ok;
        let goals = mixed_fixture_goals(k, prefix, Some("world-4007-eval"));
        let team = compile_team_missions(&TeamCompileRequest {
            plan,
            peg_focus_hints: vec![],
            goals,
            caller_tenant_world: None,
            allow_compiler_only_k8: false,
            world_id: Some("world-4007-eval".into()),
        });
        (team, pok)
    } else if k == COMPILER_ONLY_K8 && !live_flag {
        let plan = synthetic_k8_plan(prefix);
        let goals = mixed_fixture_goals(k, prefix, Some("world-4007-eval"));
        let team = compile_team_missions(&TeamCompileRequest {
            plan,
            peg_focus_hints: vec![],
            goals,
            caller_tenant_world: None,
            allow_compiler_only_k8: true,
            world_id: Some("world-4007-eval".into()),
        });
        (team, true)
    } else {
        // Do not silently expand SUPPORTED_K. K=8 live without a timed swarm
        // is the compiler-only arm; other K refuse.
        let plan = plan_disjoint_assignments(&fixture_continent_scores(k.min(4)), k, prefix);
        let pok = plan.ok;
        let team = compile_team_missions(&TeamCompileRequest {
            plan,
            world_id: Some("world-4007-eval".into()),
            ..Default::default()
        });
        (team, pok)
    }
}

/// LOAD=0 closed-form suite (fixture K=4 + estimator K=8 + chat + solo + p→1).
pub fn load0_suite() -> Vec<EvalReport> {
    vec![
        evaluate(&EvalRequest {
            arm: EvalArm::Peg,
            k: 4,
            p: PEG_SURPRISE_P,
            eval_kind: EvalKind::Fixture,
            compile_tapes: true,
            world_id: Some("world-4007-eval".into()),
            ..Default::default()
        }),
        evaluate(&EvalRequest {
            arm: EvalArm::Peg,
            k: 8,
            p: PEG_SURPRISE_P,
            eval_kind: EvalKind::Estimator,
            compile_tapes: true,
            world_id: Some("world-4007-eval".into()),
            ..Default::default()
        }),
        evaluate(&EvalRequest {
            arm: EvalArm::Chat,
            k: 8,
            eval_kind: EvalKind::Estimator,
            ..Default::default()
        }),
        evaluate(&EvalRequest {
            arm: EvalArm::SoloJobA,
            k: 1,
            eval_kind: EvalKind::Fixture,
            compile_tapes: true,
            ..Default::default()
        }),
        evaluate(&EvalRequest {
            arm: EvalArm::Peg,
            k: 8,
            p: 1.0,
            eval_kind: EvalKind::Estimator,
            ..Default::default()
        }),
    ]
}

/// Stamp additive eval honesty. Does **not** change PEG Hamming emit / τ.
/// Quiet evolve / team / mission replies may call this; `w6_pass` is omitted
/// unless a full [`EvalReport`] is supplied.
pub fn attach_eval(payload: &mut Value, report: &EvalReport) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("eval_kind".into(), json!(report.eval_kind));
        obj.insert("w6_pass".into(), json!(report.w6_pass));
        obj.insert(
            "live_K_agent_cursor_swarm".into(),
            json!(report.live_k_agent_cursor_swarm),
        );
        obj.insert("mcp_tools_new".into(), json!(0));
        obj.insert("chat_used".into(), json!(false));
        obj.insert("arm".into(), json!(report.arm));
        obj.insert("eval_k".into(), json!(report.k));
        obj.insert("wall_clock".into(), json!(report.wall_clock));
        obj.insert("w6_bound".into(), json!(report.w6_bound));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.insert("eval_kind".into(), json!(report.eval_kind));
            g.insert(
                "live_K_agent_cursor_swarm".into(),
                json!(report.live_k_agent_cursor_swarm),
            );
            g.insert("chat_used".into(), json!(false));
        }
    }
}

/// Quiet evolve / product path: fixture honesty, never a live-swarm claim.
pub fn attach_eval_quiet(payload: &mut Value) {
    if let Some(obj) = payload.as_object_mut() {
        obj.entry("eval_kind".to_string())
            .or_insert(json!("fixture"));
        obj.insert("live_K_agent_cursor_swarm".into(), json!(false));
        obj.entry("mcp_tools_new".to_string()).or_insert(json!(0));
        obj.entry("chat_used".to_string()).or_insert(json!(false));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.entry("eval_kind".to_string())
                .or_insert(json!("fixture"));
            g.insert("live_K_agent_cursor_swarm".into(), json!(false));
            g.insert("chat_used".into(), json!(false));
        }
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn estimator_cannot_claim_live() {
        let r = evaluate(&EvalRequest {
            arm: EvalArm::Peg,
            k: 8,
            p: PEG_SURPRISE_P,
            eval_kind: EvalKind::Estimator,
            claimed_live: true,
            live: Some(LiveSwarmTiming {
                k_agents: 8,
                wall_clock: 13.28,
                world_id: "fake".into(),
                session_id: "fake".into(),
                host_count: 8,
                single_process_loop: false,
            }),
            ..Default::default()
        });
        assert!(!r.live_k_agent_cursor_swarm);
        assert_eq!(r.eval_kind, "estimator");
    }

    #[test]
    fn single_process_loop_is_not_live() {
        let r = evaluate(&EvalRequest {
            arm: EvalArm::Peg,
            k: 4,
            eval_kind: EvalKind::LiveSwarm,
            live: Some(LiveSwarmTiming {
                k_agents: 4,
                wall_clock: 12.0,
                world_id: "world-4007-eval".into(),
                session_id: "world-4007-eval".into(),
                host_count: 1,
                single_process_loop: true,
            }),
            ..Default::default()
        });
        assert!(!r.live_k_agent_cursor_swarm);
        assert_eq!(r.eval_kind, "estimator");
    }
}
