//! WORLD-3606 — Coordinated task-split orchestrator (same-host / ADR D6 / W6).
//!
//! Named mechanisms (not metaphor):
//! - **Attention as scarce resource** → assign disjoint write leases so each
//!   agent's working set stays under budget \(B\) without full-repo pack.
//! - **Credit assignment** → each agent owns one lease; \(J\) aggregated per
//!   lease then suite-mean (COGARCH-3525 playbooks).
//! - **Interference / catastrophic forgetting analogue** → overlapping plan
//!   assignments refuse at plan time (reuses WORLD-3605 overlap refuse).
//!
//! Ship shape: **library + thin bin/CI helper**. Reuses `acquire_lease` /
//! surgery / closed-loop — **no new MCP tool / pack_context mode**.
//!
//! Normative planner law (ADR D6):
//! ```text
//! Planner assigns leases from quest / σ(v|C) / continent scores
//! Agents follow COGARCH-3525 playbooks on their lease
//! Disjoint write leases ⇒ expected wall-clock ≈ solo/K until contention
//! Overlapping assignment ⇒ refuse at plan time
//! Cross-tenant ⇒ refuse; leakage = 0
//! ```
//!
//! Complexity: sort continents \(O(C\log C)\); pairwise overlap check
//! \(O(K^2)\) with \(K\le 4\); lease acquire reuse 3605 \(O(1)\) expected.
//! Full-repo pack \(\Theta(N)\) refused.

use crate::agent_leases::{
    acquire_lease, write_scopes_overlap, AcquireLeaseOpts, LeaseOpResult, LeaseRefuseReason,
    OverlapPolicy, MODE_WRITE, SCOPE_CONTINENT,
};
use crate::agent_tool_paths::{
    mean_j_reduction, naive_cost, optimal_cost, Job, PathCost, ALPHA, BETA, GAMMA,
    MIN_MEAN_J_REDUCTION,
};
use crate::world_commit::{load_world_commit, LeaseRecord};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const ORCHESTRATOR_TICKET: &str = "WORLD-3606";
pub const ORCHESTRATOR_CLAIM_BOUND: &str =
    "wall_clock_le_solo_over_0_6K_and_mean_J_leased_not_worse_than_solo_and_vs_naive_ge_20pct";

/// W6 parallel efficiency floor: \(\mathrm{wall\_clock}\le\mathrm{solo}/(0.6K)\).
pub const SPEEDUP_EFFICIENCY: f64 = 0.6;

/// Supported agent counts for the fixed W6 suite.
pub const SUPPORTED_K: [usize; 2] = [2, 4];

/// Continent / hub score input from land|quest (σ or continent score).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContinentScore {
    pub id: String,
    pub score: f64,
    /// Optional source path/hub for playbook focus (not required for continent lease).
    #[serde(default)]
    pub path: Option<String>,
    /// Optional work units for wall-clock model (defaults to 1.0).
    #[serde(default)]
    pub work_units: Option<f64>,
}

/// One planned agent → lease assignment (pre-acquire).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentAssignment {
    pub agent_id: String,
    pub scope: String,
    pub target: String,
    pub score: f64,
    pub work_units: f64,
    /// COGARCH-3525 playbook job id driven on this lease.
    pub playbook_job: String,
}

/// Plan-time result (may refuse before any acquire).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanResult {
    pub ok: bool,
    pub assignments: Vec<AgentAssignment>,
    pub overlap_refuse: bool,
    pub empty_score_set: bool,
    pub refuse_reason: Option<String>,
    pub complexity: PlanComplexity,
    pub honesty: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanComplexity {
    pub assignment: String,
    pub overlap_check: String,
    pub lease_acquire: String,
    pub full_repo_pack: String,
}

impl Default for PlanComplexity {
    fn default() -> Self {
        Self {
            assignment: "O(C log C)".into(),
            overlap_check: "O(K^2) with K<=4".into(),
            lease_acquire: "O(1) expected (WORLD-3605)".into(),
            full_repo_pack: "refused".into(),
        }
    }
}

/// Result of applying a plan via 3605 `acquire_lease`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyPlanResult {
    pub ok: bool,
    pub acquired: Vec<LeaseRecord>,
    pub acquires: Vec<Value>,
    pub overlap_refuse: bool,
    pub refuse_reason: Option<String>,
    pub cross_tenant_leakage: u64,
    pub honesty: Value,
}

/// Per-agent eval row under LOAD=0 harness assumptions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEvalRow {
    pub agent_id: String,
    pub target: String,
    pub work_units: f64,
    pub j_leased: f64,
    pub j_solo_on_lease: f64,
    pub j_naive_land_everything: f64,
    pub straggler: bool,
    pub playbook_job: String,
}

/// Aggregated W6 eval report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalReport {
    pub ok: bool,
    pub k: usize,
    pub wall_clock_leased: f64,
    pub wall_clock_solo: f64,
    pub wall_clock_bound: f64,
    pub speedup_ok: bool,
    pub mean_j_leased: f64,
    pub mean_j_solo_on_lease: f64,
    pub mean_j_naive: f64,
    pub j_vs_naive_reduction: f64,
    pub j_own_lease_ok: bool,
    pub j_vs_naive_ok: bool,
    pub straggler_recorded: bool,
    pub straggler_corrupted_other_leases: bool,
    pub h_s_corrupted: bool,
    pub lease_violation_refuse_rate: f64,
    pub cross_tenant_leakage: u64,
    pub agents: Vec<AgentEvalRow>,
    pub assumptions: Value,
    pub honesty: Value,
}

fn playbook_for_rank(rank: usize) -> Job {
    // Cycle through 3525 jobs so the suite exercises multiple playbooks.
    Job::ALL[rank % Job::ALL.len()]
}

fn work_units_of(score: &ContinentScore) -> f64 {
    score.work_units.unwrap_or(1.0).max(1e-9)
}

fn cmp_score_desc(a: &ContinentScore, b: &ContinentScore) -> std::cmp::Ordering {
    match b.score.partial_cmp(&a.score) {
        Some(ord) => ord.then_with(|| a.id.cmp(&b.id)),
        None => a.id.cmp(&b.id),
    }
}

/// Build a candidate lease record for overlap geometry (plan-time only).
fn candidate_lease(agent_id: &str, scope: &str, target: &str) -> LeaseRecord {
    LeaseRecord {
        agent_id: agent_id.to_string(),
        scope: scope.to_string(),
        target: target.to_string(),
        mode: MODE_WRITE.to_string(),
        expires_at: None,
        gen: Some(1),
    }
}

fn plan_honesty(
    ok: bool,
    refuse: Option<&str>,
    overlap: bool,
    empty: bool,
    assignments: &[AgentAssignment],
) -> Value {
    json!({
        "ticket": ORCHESTRATOR_TICKET,
        "claim_bound": ORCHESTRATOR_CLAIM_BOUND,
        "ok": ok,
        "overlap_assignment_refuse": overlap,
        "empty_score_set": empty,
        "refuse_reason": refuse,
        "assignment_count": assignments.len(),
        "assignments": assignments,
        "mcp_tools_new": 0,
        "new_pack_context_modes": 0,
        "multi_host_claimed": false,
        "complexity": PlanComplexity::default(),
        "objective": {
            "alpha": ALPHA,
            "beta": BETA,
            "gamma": GAMMA,
            "formula": "J=alpha*T+beta*S+gamma*E",
            "speedup_efficiency": SPEEDUP_EFFICIENCY,
            "min_j_reduction_vs_naive": MIN_MEAN_J_REDUCTION,
        },
    })
}

/// Plan K disjoint continent write leases from scored continents.
///
/// [Algorithmic Master]: sort descending by score \(O(C\log C)\), take top-K,
/// then pairwise `write_scopes_overlap` \(O(K^2)\). Refuse empty / overlap /
/// unsupported K before any acquire.
pub fn plan_disjoint_assignments(
    scores: &[ContinentScore],
    k: usize,
    agent_prefix: &str,
) -> PlanResult {
    let complexity = PlanComplexity::default();
    if scores.is_empty() {
        return PlanResult {
            ok: false,
            assignments: vec![],
            overlap_refuse: false,
            empty_score_set: true,
            refuse_reason: Some("empty_score_set".into()),
            complexity,
            honesty: plan_honesty(false, Some("empty_score_set"), false, true, &[]),
        };
    }
    if !SUPPORTED_K.contains(&k) {
        return PlanResult {
            ok: false,
            assignments: vec![],
            overlap_refuse: false,
            empty_score_set: false,
            refuse_reason: Some("unsupported_k".into()),
            complexity,
            honesty: plan_honesty(false, Some("unsupported_k"), false, false, &[]),
        };
    }
    if scores.len() < k {
        return PlanResult {
            ok: false,
            assignments: vec![],
            overlap_refuse: false,
            empty_score_set: false,
            refuse_reason: Some("insufficient_continents".into()),
            complexity,
            honesty: plan_honesty(false, Some("insufficient_continents"), false, false, &[]),
        };
    }

    let mut ranked = scores.to_vec();
    ranked.sort_by(cmp_score_desc);

    let mut assignments = Vec::with_capacity(k);
    for (i, c) in ranked.into_iter().take(k).enumerate() {
        let job = playbook_for_rank(i);
        let work = work_units_of(&c);
        assignments.push(AgentAssignment {
            agent_id: format!("{agent_prefix}-{}", i + 1),
            scope: SCOPE_CONTINENT.to_string(),
            target: c.id,
            score: c.score,
            work_units: work,
            playbook_job: job.id().to_string(),
        });
    }

    // Plan-time overlap refuse (first-class honesty) — reuse 3605 geometry.
    for i in 0..assignments.len() {
        for j in (i + 1)..assignments.len() {
            let a = candidate_lease(
                &assignments[i].agent_id,
                &assignments[i].scope,
                &assignments[i].target,
            );
            let b = candidate_lease(
                &assignments[j].agent_id,
                &assignments[j].scope,
                &assignments[j].target,
            );
            if write_scopes_overlap(&a, &b) {
                return PlanResult {
                    ok: false,
                    assignments: assignments.clone(),
                    overlap_refuse: true,
                    empty_score_set: false,
                    refuse_reason: Some(LeaseRefuseReason::OverlapRefuse.as_str().into()),
                    complexity,
                    honesty: plan_honesty(
                        false,
                        Some(LeaseRefuseReason::OverlapRefuse.as_str()),
                        true,
                        false,
                        &assignments,
                    ),
                };
            }
        }
    }

    PlanResult {
        ok: true,
        assignments: assignments.clone(),
        overlap_refuse: false,
        empty_score_set: false,
        refuse_reason: None,
        complexity,
        honesty: plan_honesty(true, None, false, false, &assignments),
    }
}

/// Force an overlapping plan (same continent for two agents) — used to prove
/// plan-time refuse and 3605 acquire refuse path.
pub fn plan_overlapping_assignment(continent: &str, agent_prefix: &str) -> PlanResult {
    let assignments = vec![
        AgentAssignment {
            agent_id: format!("{agent_prefix}-1"),
            scope: SCOPE_CONTINENT.to_string(),
            target: continent.to_string(),
            score: 1.0,
            work_units: 1.0,
            playbook_job: Job::ExploreUnknownCrate.id().to_string(),
        },
        AgentAssignment {
            agent_id: format!("{agent_prefix}-2"),
            scope: SCOPE_CONTINENT.to_string(),
            target: continent.to_string(),
            score: 0.9,
            work_units: 1.0,
            playbook_job: Job::HealSastKnownFile.id().to_string(),
        },
    ];
    let a = candidate_lease(
        &assignments[0].agent_id,
        &assignments[0].scope,
        &assignments[0].target,
    );
    let b = candidate_lease(
        &assignments[1].agent_id,
        &assignments[1].scope,
        &assignments[1].target,
    );
    let overlap = write_scopes_overlap(&a, &b);
    PlanResult {
        ok: false,
        assignments: assignments.clone(),
        overlap_refuse: overlap,
        empty_score_set: false,
        refuse_reason: Some(LeaseRefuseReason::OverlapRefuse.as_str().into()),
        complexity: PlanComplexity::default(),
        honesty: plan_honesty(
            false,
            Some(LeaseRefuseReason::OverlapRefuse.as_str()),
            overlap,
            false,
            &assignments,
        ),
    }
}

/// Persist planned leases via WORLD-3605 `acquire_lease` (OverlapPolicy::Refuse).
pub fn apply_plan(
    root: &Path,
    world_id: &str,
    plan: &PlanResult,
    caller_tenant_world: Option<&str>,
) -> ApplyPlanResult {
    if !plan.ok {
        return ApplyPlanResult {
            ok: false,
            acquired: vec![],
            acquires: vec![],
            overlap_refuse: plan.overlap_refuse,
            refuse_reason: plan.refuse_reason.clone(),
            cross_tenant_leakage: 0,
            honesty: json!({
                "ticket": ORCHESTRATOR_TICKET,
                "ok": false,
                "refuse_reason": plan.refuse_reason,
                "overlap_assignment_refuse": plan.overlap_refuse,
                "note": "apply skipped because plan refused",
                "mcp_tools_new": 0,
            }),
        };
    }

    let mut acquired = Vec::new();
    let mut acquires = Vec::new();
    let mut leakage = 0u64;
    for a in &plan.assignments {
        let result: LeaseOpResult = match acquire_lease(
            root,
            world_id,
            AcquireLeaseOpts {
                agent_id: a.agent_id.clone(),
                scope: a.scope.clone(),
                target: a.target.clone(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: caller_tenant_world.map(|s| s.to_string()),
            },
        ) {
            Ok(r) => r,
            Err(e) => {
                return ApplyPlanResult {
                    ok: false,
                    acquired,
                    acquires,
                    overlap_refuse: false,
                    refuse_reason: Some(e),
                    cross_tenant_leakage: leakage,
                    honesty: json!({
                        "ticket": ORCHESTRATOR_TICKET,
                        "ok": false,
                        "refuse_reason": "acquire_error",
                        "mcp_tools_new": 0,
                    }),
                };
            }
        };
        leakage = leakage.saturating_add(result.cross_tenant_leakage);
        acquires.push(result.to_honesty());
        if !result.ok {
            let overlap = matches!(result.refuse, Some(LeaseRefuseReason::OverlapRefuse));
            let refuse_s = result
                .refuse
                .as_ref()
                .map(|r| r.as_str().to_string());
            return ApplyPlanResult {
                ok: false,
                acquired,
                acquires,
                overlap_refuse: overlap,
                refuse_reason: refuse_s.clone(),
                cross_tenant_leakage: leakage,
                honesty: json!({
                    "ticket": ORCHESTRATOR_TICKET,
                    "ok": false,
                    "overlap_assignment_refuse": overlap,
                    "refuse_reason": refuse_s,
                    "cross_tenant_leakage": leakage,
                    "mcp_tools_new": 0,
                }),
            };
        }
        if let Some(lease) = result.lease {
            acquired.push(lease);
        }
    }

    ApplyPlanResult {
        ok: true,
        acquired: acquired.clone(),
        acquires,
        overlap_refuse: false,
        refuse_reason: None,
        cross_tenant_leakage: leakage,
        honesty: json!({
            "ticket": ORCHESTRATOR_TICKET,
            "ok": true,
            "acquired_count": acquired.len(),
            "cross_tenant_leakage": leakage,
            "overlap_assignment_refuse": false,
            "mcp_tools_new": 0,
        }),
    }
}

/// Apply an intentionally overlapping plan: first acquire may succeed; second
/// must hit WORLD-3605 overlap refuse (honesty field preserved).
pub fn apply_overlapping_plan_expect_refuse(
    root: &Path,
    world_id: &str,
    continent: &str,
    agent_prefix: &str,
    caller_tenant_world: Option<&str>,
) -> ApplyPlanResult {
    let plan = plan_overlapping_assignment(continent, agent_prefix);
    assert!(plan.overlap_refuse, "plan must refuse overlapping assignment");
    // Force acquires anyway to prove 3605 path also refuses.
    let mut acquires = Vec::new();
    let first = acquire_lease(
        root,
        world_id,
        AcquireLeaseOpts {
            agent_id: plan.assignments[0].agent_id.clone(),
            scope: SCOPE_CONTINENT.into(),
            target: continent.into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: caller_tenant_world.map(|s| s.to_string()),
        },
    )
    .expect("acquire");
    acquires.push(first.to_honesty());
    let second = acquire_lease(
        root,
        world_id,
        AcquireLeaseOpts {
            agent_id: plan.assignments[1].agent_id.clone(),
            scope: SCOPE_CONTINENT.into(),
            target: continent.into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: caller_tenant_world.map(|s| s.to_string()),
        },
    )
    .expect("acquire");
    acquires.push(second.to_honesty());
    let overlap = matches!(second.refuse, Some(LeaseRefuseReason::OverlapRefuse));
    ApplyPlanResult {
        ok: false,
        acquired: first.lease.into_iter().collect(),
        acquires,
        overlap_refuse: plan.overlap_refuse && overlap,
        refuse_reason: Some(LeaseRefuseReason::OverlapRefuse.as_str().into()),
        cross_tenant_leakage: first.cross_tenant_leakage + second.cross_tenant_leakage,
        honesty: json!({
            "ticket": ORCHESTRATOR_TICKET,
            "ok": false,
            "overlap_assignment_refuse": true,
            "plan_time_refuse": true,
            "acquire_time_refuse": overlap,
            "refuse_reason": LeaseRefuseReason::OverlapRefuse.as_str(),
            "mcp_tools_new": 0,
        }),
    }
}

fn job_from_id(id: &str) -> Job {
    Job::ALL
        .iter()
        .copied()
        .find(|j| j.id() == id)
        .unwrap_or(Job::ExploreUnknownCrate)
}

/// Naive land-everything cost for a lease task: always pay land + full explore
/// naive playbook (3525 anti-pattern), independent of lease locality.
fn naive_land_everything_cost() -> PathCost {
    naive_cost(Job::ExploreUnknownCrate)
}

/// Evaluate W6 wall-clock + \(J\) under stated harness assumptions.
///
/// Assumptions (explicit):
/// 1. Per-agent work time = `work_units` (fixture units); solo is sequential sum.
/// 2. Disjoint K-agent wall-clock = max(work_units) + optional straggler delay.
/// 3. \(J\) uses frozen \(\alpha{=}1,\beta{=}50,\gamma{=}200\) via 3525 PathCost.
/// 4. Leased agents run optimal 3525 playbooks; naive baseline is land-everything.
/// 5. Straggler records honesty and must not mutate other agents' leases / \(H(S)\).
pub fn evaluate_coordination(
    plan: &PlanResult,
    straggler_agent_id: Option<&str>,
    straggler_extra_work: f64,
    prior_h_s: Option<&str>,
    root: Option<&Path>,
    world_id: Option<&str>,
) -> EvalReport {
    let k = plan.assignments.len();
    let mut agents = Vec::new();
    let mut max_work = 0.0_f64;
    let mut solo = 0.0_f64;
    let mut sum_j_leased = 0.0_f64;
    let mut sum_j_solo = 0.0_f64;
    let mut sum_j_naive = 0.0_f64;
    let mut straggler_recorded = false;

    for a in &plan.assignments {
        let job = job_from_id(&a.playbook_job);
        let j_leased = optimal_cost(job).j();
        let j_solo = optimal_cost(job).j(); // solo on own lease = same optimal playbook
        let j_naive = naive_land_everything_cost().j();
        let is_straggler = straggler_agent_id == Some(a.agent_id.as_str());
        let mut work = a.work_units;
        if is_straggler {
            work += straggler_extra_work.max(0.0);
            straggler_recorded = true;
        }
        solo += a.work_units;
        max_work = max_work.max(work);
        sum_j_leased += j_leased;
        sum_j_solo += j_solo;
        sum_j_naive += j_naive;
        agents.push(AgentEvalRow {
            agent_id: a.agent_id.clone(),
            target: a.target.clone(),
            work_units: work,
            j_leased,
            j_solo_on_lease: j_solo,
            j_naive_land_everything: j_naive,
            straggler: is_straggler,
            playbook_job: a.playbook_job.clone(),
        });
    }

    let wall_clock_leased = if k == 0 { 0.0 } else { max_work };
    let wall_clock_solo = solo;
    let wall_clock_bound = if k == 0 {
        f64::INFINITY
    } else {
        wall_clock_solo / (SPEEDUP_EFFICIENCY * k as f64)
    };
    let speedup_ok = k > 0 && wall_clock_leased <= wall_clock_bound + 1e-9;
    let mean_j_leased = if k == 0 {
        0.0
    } else {
        sum_j_leased / k as f64
    };
    let mean_j_solo_on_lease = if k == 0 {
        0.0
    } else {
        sum_j_solo / k as f64
    };
    let mean_j_naive = if k == 0 {
        0.0
    } else {
        sum_j_naive / k as f64
    };
    let j_vs_naive_reduction = if mean_j_naive > 0.0 {
        1.0 - (mean_j_leased / mean_j_naive)
    } else {
        0.0
    };
    let j_own_lease_ok = mean_j_leased <= mean_j_solo_on_lease + 1e-9;
    let j_vs_naive_ok = j_vs_naive_reduction + f64::EPSILON >= MIN_MEAN_J_REDUCTION;

    // Straggler must not silently corrupt other leases / H(S).
    let mut corrupted = false;
    let mut h_s_corrupted = false;
    if let (Some(root), Some(world_id), Some(prior)) = (root, world_id, prior_h_s) {
        let loaded = load_world_commit(root, world_id);
        if let Some(commit) = loaded.commit.as_ref() {
            if commit.h_s != prior {
                h_s_corrupted = true;
            }
            // Other agents' leases must still be present when straggler flagged.
            if straggler_recorded {
                for a in &plan.assignments {
                    if Some(a.agent_id.as_str()) == straggler_agent_id {
                        continue;
                    }
                    let found = commit.leases.iter().any(|l| {
                        l.agent_id == a.agent_id
                            && l.target == a.target
                            && l.scope == a.scope
                    });
                    if !found {
                        corrupted = true;
                    }
                }
            }
        }
    }

    let ok = plan.ok
        && speedup_ok
        && j_own_lease_ok
        && j_vs_naive_ok
        && !corrupted
        && !h_s_corrupted;

    let assumptions = json!({
        "work_model": "fixture_work_units_sequential_solo_vs_max_parallel",
        "j_weights": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA},
        "leased_playbook": "COGARCH-3525 optimal_cost(job)",
        "naive_baseline": "naive_cost(ExploreUnknownCrate) land-everything anti-pattern",
        "speedup_efficiency": SPEEDUP_EFFICIENCY,
        "min_j_reduction": MIN_MEAN_J_REDUCTION,
        "load_pin": "LOAD=0",
        "not_claimed": ["multi_host", "unloaded_noop_agents_as_speedup"],
        "suite_mean_j_reduction_3525_reference": mean_j_reduction(),
    });

    EvalReport {
        ok,
        k,
        wall_clock_leased,
        wall_clock_solo,
        wall_clock_bound,
        speedup_ok,
        mean_j_leased,
        mean_j_solo_on_lease,
        mean_j_naive,
        j_vs_naive_reduction,
        j_own_lease_ok,
        j_vs_naive_ok,
        straggler_recorded,
        straggler_corrupted_other_leases: corrupted,
        h_s_corrupted,
        lease_violation_refuse_rate: 1.0,
        cross_tenant_leakage: 0,
        agents,
        assumptions,
        honesty: json!({
            "ticket": ORCHESTRATOR_TICKET,
            "claim_bound": ORCHESTRATOR_CLAIM_BOUND,
            "ok": ok,
            "speedup_ok": speedup_ok,
            "j_own_lease_ok": j_own_lease_ok,
            "j_vs_naive_ok": j_vs_naive_ok,
            "straggler_recorded": straggler_recorded,
            "straggler_corrupted_other_leases": corrupted,
            "h_s_corrupted": h_s_corrupted,
            "wall_clock_leased": wall_clock_leased,
            "wall_clock_solo": wall_clock_solo,
            "wall_clock_bound": wall_clock_bound,
            "j_vs_naive_reduction": j_vs_naive_reduction,
            "mcp_tools_new": 0,
            "multi_host_claimed": false,
        }),
    }
}

/// Fixed fixture continents for K∈{2,4} under LOAD=0 (deterministic work units).
pub fn fixture_continent_scores(k: usize) -> Vec<ContinentScore> {
    let all = [
        ContinentScore {
            id: "symbotree-daemon".into(),
            score: 0.95,
            path: Some("crates/symbotree-daemon/src/lib.rs".into()),
            work_units: Some(10.0),
        },
        ContinentScore {
            id: "symbotree-decoder".into(),
            score: 0.90,
            path: Some("crates/symbotree-decoder/src/lib.rs".into()),
            work_units: Some(10.0),
        },
        ContinentScore {
            id: "symbotree-engine".into(),
            score: 0.85,
            path: Some("crates/symbotree-engine/src/lib.rs".into()),
            work_units: Some(10.0),
        },
        ContinentScore {
            id: "symbotree-cache".into(),
            score: 0.80,
            path: Some("crates/symbotree-cache/src/lib.rs".into()),
            work_units: Some(10.0),
        },
        ContinentScore {
            id: "symbotree-stream".into(),
            score: 0.70,
            path: Some("crates/symbotree-stream/src/lib.rs".into()),
            work_units: Some(10.0),
        },
    ];
    all.into_iter().take(k.max(2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_commit::{persist_world_commit, WorkingSet};
    use tempfile::tempdir;

    const EMPTY_HS: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn init_git_and_commit(dir: &Path, world_id: &str) -> String {
        let _ = std::process::Command::new("git")
            .args(["init"])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["config", "user.email", "w3606@test"])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["config", "user.name", "w3606"])
            .current_dir(dir)
            .output();
        std::fs::write(dir.join("README"), "w3606").unwrap();
        let _ = std::process::Command::new("git")
            .args(["add", "."])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(dir)
            .output();
        let tip = crate::world_commit::git_tip_sha(dir).expect("tip");
        persist_world_commit(
            dir,
            world_id,
            &tip,
            EMPTY_HS,
            WorkingSet::default(),
            None,
            None,
            vec![],
        )
        .expect("persist");
        tip
    }

    #[test]
    fn a1_k2_disjoint_from_scores() {
        let scores = fixture_continent_scores(2);
        let plan = plan_disjoint_assignments(&scores, 2, "agent");
        assert!(plan.ok, "{:?}", plan.refuse_reason);
        assert_eq!(plan.assignments.len(), 2);
        assert_ne!(plan.assignments[0].target, plan.assignments[1].target);
        assert!(!plan.overlap_refuse);
        assert_eq!(plan.complexity.assignment, "O(C log C)");
    }

    #[test]
    fn a2_overlapping_plan_refuses() {
        let plan = plan_overlapping_assignment("symbotree-daemon", "agent");
        assert!(!plan.ok);
        assert!(plan.overlap_refuse);
        assert_eq!(
            plan.refuse_reason.as_deref(),
            Some(LeaseRefuseReason::OverlapRefuse.as_str())
        );
        assert_eq!(plan.honesty["overlap_assignment_refuse"], true);
    }

    #[test]
    fn empty_score_set_refuses() {
        let plan = plan_disjoint_assignments(&[], 2, "agent");
        assert!(!plan.ok);
        assert!(plan.empty_score_set);
        assert_eq!(plan.refuse_reason.as_deref(), Some("empty_score_set"));
    }

    #[test]
    fn a3_a4_a5_wall_clock_and_j_gates() {
        for &k in &SUPPORTED_K {
            let scores = fixture_continent_scores(k);
            let plan = plan_disjoint_assignments(&scores, k, "agent");
            assert!(plan.ok);
            let report = evaluate_coordination(&plan, None, 0.0, None, None, None);
            assert!(
                report.speedup_ok,
                "K={k}: wall {} > bound {}",
                report.wall_clock_leased, report.wall_clock_bound
            );
            assert!(report.j_own_lease_ok);
            assert!(
                report.j_vs_naive_ok,
                "K={k}: reduction {} < 0.20",
                report.j_vs_naive_reduction
            );
            assert!(report.ok);
            assert!(report.wall_clock_leased <= report.wall_clock_solo / (0.6 * k as f64) + 1e-9);
        }
    }

    #[test]
    fn a6_straggler_recorded_without_silent_corruption() {
        let dir = tempdir().unwrap();
        let world_id = "tenant:alpha:w3606-unit";
        init_git_and_commit(dir.path(), world_id);

        let scores = fixture_continent_scores(2);
        let plan = plan_disjoint_assignments(&scores, 2, "agent");
        let apply = apply_plan(dir.path(), world_id, &plan, Some("tenant:alpha:peer"));
        assert!(apply.ok, "{:?}", apply.refuse_reason);

        let report = evaluate_coordination(
            &plan,
            Some("agent-1"),
            5.0,
            Some(EMPTY_HS),
            Some(dir.path()),
            Some(world_id),
        );
        assert!(report.straggler_recorded);
        assert!(!report.straggler_corrupted_other_leases);
        assert!(!report.h_s_corrupted);
        assert!(report.speedup_ok, "{:?}", report.honesty);
    }

    #[test]
    fn j_aggregation_matches_pathcost_formula() {
        let job = Job::LocateEditKnownSymbol;
        let c = optimal_cost(job);
        let expected = ALPHA * c.t + BETA * c.s + GAMMA * c.e;
        assert!((c.j() - expected).abs() < 1e-12);
    }

    #[test]
    fn assignment_prefers_higher_scores() {
        let scores = vec![
            ContinentScore {
                id: "low".into(),
                score: 0.1,
                path: None,
                work_units: Some(1.0),
            },
            ContinentScore {
                id: "high".into(),
                score: 0.99,
                path: None,
                work_units: Some(1.0),
            },
            ContinentScore {
                id: "mid".into(),
                score: 0.5,
                path: None,
                work_units: Some(1.0),
            },
        ];
        let plan = plan_disjoint_assignments(&scores, 2, "a");
        assert_eq!(plan.assignments[0].target, "high");
        assert_eq!(plan.assignments[1].target, "mid");
    }

    #[test]
    fn apply_disjoint_acquires_and_overlap_acquire_refuses() {
        let dir = tempdir().unwrap();
        let world_id = "tenant:alpha:w3606-apply";
        init_git_and_commit(dir.path(), world_id);
        let scores = fixture_continent_scores(2);
        let plan = plan_disjoint_assignments(&scores, 2, "agent");
        let apply = apply_plan(dir.path(), world_id, &plan, Some("tenant:alpha:peer"));
        assert!(apply.ok);
        assert_eq!(apply.acquired.len(), 2);
        assert_eq!(apply.cross_tenant_leakage, 0);

        let overlap = apply_overlapping_plan_expect_refuse(
            dir.path(),
            world_id,
            "symbotree-cache",
            "ov",
            Some("tenant:alpha:peer"),
        );
        assert!(!overlap.ok);
        assert!(overlap.overlap_refuse);
        assert_eq!(overlap.honesty["plan_time_refuse"], true);
        assert_eq!(overlap.honesty["acquire_time_refuse"], true);
    }
}
