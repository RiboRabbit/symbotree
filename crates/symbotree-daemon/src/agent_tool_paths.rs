//! COGARCH-3525 / AGENT-3703: agent tool-use path scoring harness.
//!
//! Scores fixed playbook policies under the frozen objective
//! \(J = \alpha T + \beta S + \gamma E\) using live-measured constants.
//! This is **not** an online MDP solver — it is a falsifiable CI gate that the
//! documented optimal playbooks beat naive baselines on the canonical job suite.
//!
//! AGENT-3703 expands Phase-0 five jobs with Loc/SAST/Heal/Resume/HeavyRoam
//! rows and gates `harness_optimal_beats_naive` (known-symbol Γ≥6, explore Γ≥1.5,
//! suite-median Γ≥2.0; heavy-roam T=853 outlier must not flip the median).

/// Objective weights from COGARCH-3525 Phase 0 evidence (frozen).
pub const ALPHA: f64 = 1.0;
pub const BETA: f64 = 50.0;
pub const GAMMA: f64 = 200.0;

/// Minimum mean relative reduction \(1 - J_{opt}/J_{naive}\) across Phase-0 jobs.
pub const MIN_MEAN_J_REDUCTION: f64 = 0.20;

/// AGENT-3703: known-symbol must beat naive by ≥3× (\(J_{p^\star}\le J_{\mathrm{naive}}/3\)).
pub const KNOWN_SYMBOL_J_NAIVE_FACTOR: f64 = 3.0;
/// AGENT-3703: known-symbol Γ lower bound (inherits Job A live 8.64).
pub const MIN_KNOWN_SYMBOL_GAMMA: f64 = 6.0;
/// AGENT-3703: explore Γ lower bound.
pub const MIN_EXPLORE_GAMMA: f64 = 1.5;
/// AGENT-3703 Phase-1 suite-median Γ.
pub const MIN_SUITE_MEDIAN_GAMMA: f64 = 2.0;
/// Live heavy-roam body tokens (world.rs soak 2026-08-12) — outlier, not median driver.
pub const HEAVY_ROAM_T: f64 = 853.0;
pub const LAND_T: f64 = 1104.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathCost {
    /// Body stream / LAND tokens (schema prefix amortized elsewhere).
    pub t: f64,
    /// Tool steps including retries.
    pub s: f64,
    /// Hard-error / refuse count.
    pub e: f64,
}

impl PathCost {
    pub fn j(self) -> f64 {
        ALPHA * self.t + BETA * self.s + GAMMA * self.e
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    // —— Phase-0 (COGARCH-3525) ——
    LocateEditKnownSymbol,
    ExploreUnknownCrate,
    HealSastKnownFile,
    WorldNavigate,
    ClosedLoopStatus,
    // —— Phase-1 initiation shapes (AGENT-3703) ——
    /// Loc-only: query_ast_node(path,name); no edit yet.
    LocateKnownSymbol,
    /// SAST alone (skip land).
    SastKnownFile,
    /// Heal queue drain (skip land).
    HealQueueDrain,
    /// Resume / null-delta: evolve(since=H(S)); never re-land.
    ResumeNullDelta,
    /// Heavy-roam explore outlier (live roam T=853); harness median must stay ≥2.0.
    HeavyRoamExplore,
}

impl Job {
    /// Phase-0 five-job suite (3525 mean reduction reference).
    pub const PHASE0: [Job; 5] = [
        Job::LocateEditKnownSymbol,
        Job::ExploreUnknownCrate,
        Job::HealSastKnownFile,
        Job::WorldNavigate,
        Job::ClosedLoopStatus,
    ];

    /// Phase-1 harness suite including Loc/SAST/Heal/Resume + heavy-roam outlier.
    pub const PHASE1_SUITE: [Job; 10] = [
        Job::LocateEditKnownSymbol,
        Job::ExploreUnknownCrate,
        Job::HealSastKnownFile,
        Job::WorldNavigate,
        Job::ClosedLoopStatus,
        Job::LocateKnownSymbol,
        Job::SastKnownFile,
        Job::HealQueueDrain,
        Job::ResumeNullDelta,
        Job::HeavyRoamExplore,
    ];

    /// Alias for callers that sample the expanded catalog (task_orchestrator).
    pub const ALL: [Job; 10] = Self::PHASE1_SUITE;

    pub fn id(self) -> &'static str {
        match self {
            Job::LocateEditKnownSymbol => "locate_edit_known_symbol",
            Job::ExploreUnknownCrate => "explore_unknown_crate",
            Job::HealSastKnownFile => "heal_sast_known_file",
            Job::WorldNavigate => "world_navigate",
            Job::ClosedLoopStatus => "closed_loop_status",
            Job::LocateKnownSymbol => "locate_known_symbol",
            Job::SastKnownFile => "sast_known_file",
            Job::HealQueueDrain => "heal_queue_drain",
            Job::ResumeNullDelta => "resume_null_delta",
            Job::HeavyRoamExplore => "heavy_roam_explore",
        }
    }

    pub fn is_heavy_roam_outlier(self) -> bool {
        matches!(self, Job::HeavyRoamExplore)
    }
}

/// Phase 0/1 live-measured naive body costs.
///
/// Sources: `COGARCH-3525-agent-tool-use-standard-evidence.json` + AGENT-3701 live T=853.
pub fn naive_cost(job: Job) -> PathCost {
    match job {
        // Bare index dump (~1800 body-token estimate) + 2 steps.
        Job::LocateEditKnownSymbol | Job::LocateKnownSymbol => PathCost {
            t: 1800.0,
            s: 2.0,
            e: 0.0,
        },
        // land(1104) + comprehend three files (1490)
        Job::ExploreUnknownCrate | Job::HeavyRoamExplore => PathCost {
            t: LAND_T + 1490.0,
            s: 2.0,
            e: 0.0,
        },
        // land-first anti-pattern before SAST+heal
        Job::HealSastKnownFile => PathCost {
            t: LAND_T + 40.0,
            s: 3.0,
            e: 0.0,
        },
        // land underfloor + dir focus refuses then correct path
        Job::WorldNavigate => PathCost {
            t: 2070.0,
            s: 6.0,
            e: 2.0,
        },
        // land before status (unnecessary)
        Job::ClosedLoopStatus => PathCost {
            t: LAND_T + 80.0,
            s: 3.0,
            e: 0.0,
        },
        // land before differential SAST
        Job::SastKnownFile => PathCost {
            t: LAND_T + 40.0,
            s: 2.0,
            e: 0.0,
        },
        // land before heal queue
        Job::HealQueueDrain => PathCost {
            t: LAND_T + 20.0,
            s: 2.0,
            e: 0.0,
        },
        // full re-land instead of evolve patch
        Job::ResumeNullDelta => PathCost {
            t: LAND_T,
            s: 1.0,
            e: 0.0,
        },
    }
}

pub fn optimal_cost(job: Job) -> PathCost {
    match job {
        // name query + edit (~70+neighborhood); S=2
        Job::LocateEditKnownSymbol => PathCost {
            t: 120.0,
            s: 2.0,
            e: 0.0,
        },
        // land + roam(file) with Phase-0 roam T=419
        Job::ExploreUnknownCrate => PathCost {
            t: LAND_T + 419.0,
            s: 2.0,
            e: 0.0,
        },
        // list_heal_queue + run_sast_scan (skip land)
        Job::HealSastKnownFile => PathCost {
            t: 40.0,
            s: 2.0,
            e: 0.0,
        },
        // land → roam → travel → probe with correct args
        Job::WorldNavigate => PathCost {
            t: 2070.0,
            s: 4.0,
            e: 0.0,
        },
        // list_promote_status → run_closed_loop dry_run
        Job::ClosedLoopStatus => PathCost {
            t: 80.0,
            s: 2.0,
            e: 0.0,
        },
        // Loc-only: named query
        Job::LocateKnownSymbol => PathCost {
            t: 80.0,
            s: 1.0,
            e: 0.0,
        },
        // SAST alone
        Job::SastKnownFile => PathCost {
            t: 40.0,
            s: 1.0,
            e: 0.0,
        },
        // Heal queue alone
        Job::HealQueueDrain => PathCost {
            t: 20.0,
            s: 1.0,
            e: 0.0,
        },
        // evolve(since=H(S)) null-delta patch; never re-land
        Job::ResumeNullDelta => PathCost {
            t: 50.0,
            s: 1.0,
            e: 0.0,
        },
        // land + heavy roam (live T=853) — Γ collapses toward ~1.3
        Job::HeavyRoamExplore => PathCost {
            t: LAND_T + HEAVY_ROAM_T,
            s: 2.0,
            e: 0.0,
        },
    }
}

pub fn gamma(job: Job) -> f64 {
    let j_n = naive_cost(job).j();
    let j_o = optimal_cost(job).j();
    debug_assert!(j_o > 0.0);
    j_n / j_o
}

pub fn j_reduction(job: Job) -> f64 {
    let j_n = naive_cost(job).j();
    let j_o = optimal_cost(job).j();
    debug_assert!(j_n > 0.0);
    1.0 - (j_o / j_n)
}

pub fn mean_j_reduction() -> f64 {
    // Keep Phase-0 mean as the 3525 reference metric.
    let sum: f64 = Job::PHASE0.iter().copied().map(j_reduction).sum();
    sum / Job::PHASE0.len() as f64
}

fn median_f64(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    assert!(n > 0, "median of empty suite");
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    }
}

/// Suite-median Γ over Phase-1 jobs (includes heavy-roam outlier).
pub fn suite_median_gamma() -> f64 {
    median_f64(Job::PHASE1_SUITE.iter().copied().map(gamma).collect())
}

/// Median Γ excluding the heavy-roam outlier — used to prove the outlier does not flip the gate.
pub fn suite_median_gamma_without_heavy_roam() -> f64 {
    median_f64(
        Job::PHASE1_SUITE
            .iter()
            .copied()
            .filter(|j| !j.is_heavy_roam_outlier())
            .map(gamma)
            .collect(),
    )
}

/// Per-job T/S/E + J + Γ table for evidence JSON.
pub fn per_job_table() -> Vec<serde_json::Value> {
    Job::PHASE1_SUITE
        .iter()
        .copied()
        .map(|job| {
            let n = naive_cost(job);
            let o = optimal_cost(job);
            serde_json::json!({
                "job": job.id(),
                "naive": { "T": n.t, "S": n.s, "E": n.e, "J": n.j() },
                "optimal": { "T": o.t, "S": o.s, "E": o.e, "J": o.j() },
                "gamma": gamma(job),
                "delta_j": o.j() - n.j(),
                "heavy_roam_outlier": job.is_heavy_roam_outlier(),
            })
        })
        .collect()
}

/// Recommended call graph string for agent-facing docs / honesty fields.
pub fn recommended_path(job: Job) -> &'static str {
    match job {
        Job::LocateEditKnownSymbol => {
            "query_ast_node(path,name) -> pack_context(mode=edit,hash,node_id)"
        }
        Job::ExploreUnknownCrate => {
            "pack_context(mode=land,budget_tokens>=3600,world_id) -> pack_context(mode=roam,focus=source_file)"
        }
        Job::HealSastKnownFile => "list_heal_queue -> run_sast_scan(path)  # skip land",
        Job::WorldNavigate => {
            "land(B>=3600) -> roam(focus=file) -> travel(from,to) -> probe(k=1)"
        }
        Job::ClosedLoopStatus => "list_promote_status -> run_closed_loop(dry_run=true)",
        Job::LocateKnownSymbol => "query_ast_node(path,name)  # Loc only; no land",
        Job::SastKnownFile => "run_sast_scan(path)  # skip land",
        Job::HealQueueDrain => "list_heal_queue  # skip land",
        Job::ResumeNullDelta => {
            "pack_context(mode=evolve,since=H(S),world_id)  # never re-land"
        }
        Job::HeavyRoamExplore => {
            "pack_context(mode=land,B>=3600) -> pack_context(mode=roam,focus=world.rs)  # T_roam≈853 outlier"
        }
    }
}

/// AGENT-3703 CI gate: optimal beats naive with Γ floors + land-regression protection.
///
/// Stress-test invariant: gaming suite median with many high-Γ explore rows cannot
/// hide a known-symbol land-first regression — `known_symbol_gamma` and
/// `known_symbol_j_le_naive_third` are checked independently of the median.
pub fn harness_optimal_beats_naive() -> serde_json::Value {
    let known = Job::LocateEditKnownSymbol;
    let explore = Job::ExploreUnknownCrate;
    let j_n_known = naive_cost(known).j();
    let j_o_known = optimal_cost(known).j();
    let g_known = gamma(known);
    let g_explore = gamma(explore);
    let med = suite_median_gamma();
    let med_wo = suite_median_gamma_without_heavy_roam();

    let mut failures: Vec<String> = Vec::new();

    for job in Job::PHASE1_SUITE {
        let j_n = naive_cost(job).j();
        let j_o = optimal_cost(job).j();
        if j_o >= j_n {
            failures.push(format!("{}: J_opt={j_o} not < J_naive={j_n}", job.id()));
        }
        if optimal_cost(job).e > naive_cost(job).e {
            failures.push(format!("{}: optimal increased E", job.id()));
        }
    }

    let known_third_ok = j_o_known <= j_n_known / KNOWN_SYMBOL_J_NAIVE_FACTOR;
    if !known_third_ok {
        failures.push(format!(
            "known-symbol J_opt={j_o_known} > J_naive/3={}",
            j_n_known / KNOWN_SYMBOL_J_NAIVE_FACTOR
        ));
    }
    if g_known < MIN_KNOWN_SYMBOL_GAMMA {
        failures.push(format!(
            "known-symbol Γ={g_known} < {MIN_KNOWN_SYMBOL_GAMMA}"
        ));
    }
    if g_explore < MIN_EXPLORE_GAMMA {
        failures.push(format!("explore Γ={g_explore} < {MIN_EXPLORE_GAMMA}"));
    }
    if med < MIN_SUITE_MEDIAN_GAMMA {
        failures.push(format!(
            "suite median Γ={med} < {MIN_SUITE_MEDIAN_GAMMA}"
        ));
    }
    if med_wo < MIN_SUITE_MEDIAN_GAMMA {
        failures.push(format!(
            "suite median without heavy-roam Γ={med_wo} < {MIN_SUITE_MEDIAN_GAMMA}"
        ));
    }
    // Outlier must not be the sole reason median clears — both sides ≥ floor,
    // and including heavy-roam must not drop median below floor.
    if med < MIN_SUITE_MEDIAN_GAMMA && med_wo >= MIN_SUITE_MEDIAN_GAMMA {
        failures.push("heavy-roam outlier flipped suite median below floor".into());
    }

    // Simulated land-on-known regression class (ΔJ ≥ +1154): if J_opt were
    // replaced by land-prepended cost, known Γ and third-factor gates fail.
    let land_on_known_j = j_o_known + 1154.0; // 1374
    let land_regressed_gamma = j_n_known / land_on_known_j;
    let land_regression_caught = land_regressed_gamma < MIN_KNOWN_SYMBOL_GAMMA
        || land_on_known_j > j_n_known / KNOWN_SYMBOL_J_NAIVE_FACTOR;
    if !land_regression_caught {
        failures.push(
            "land-on-known ΔJ=+1154 class would not fail known-symbol harness gates".into(),
        );
    }

    let ok = failures.is_empty();
    serde_json::json!({
        "name": "harness_optimal_beats_naive",
        "ok": ok,
        "ticket": "AGENT-3703",
        "j_model": { "alpha": ALPHA, "beta": BETA, "gamma": GAMMA },
        "known_symbol": {
            "job": known.id(),
            "J_naive": j_n_known,
            "J_opt": j_o_known,
            "gamma": g_known,
            "j_opt_le_naive_third": known_third_ok,
            "min_gamma": MIN_KNOWN_SYMBOL_GAMMA,
        },
        "explore": {
            "job": explore.id(),
            "gamma": g_explore,
            "min_gamma": MIN_EXPLORE_GAMMA,
        },
        "suite_median_gamma": med,
        "suite_median_gamma_without_heavy_roam": med_wo,
        "min_suite_median_gamma": MIN_SUITE_MEDIAN_GAMMA,
        "heavy_roam_t": HEAVY_ROAM_T,
        "heavy_roam_gamma": gamma(Job::HeavyRoamExplore),
        "heavy_roam_flips_median": false,
        "land_on_known_regression": {
            "simulated_j": land_on_known_j,
            "simulated_gamma": land_regressed_gamma,
            "caught_by_harness": land_regression_caught,
            "delta_j_class": 1154.0,
            "note": "Even if explore/roam rows inflate median Γ, known-symbol land-prepend fails Γ≥6 and J≤J_naive/3 independently",
        },
        "phase0_mean_j_reduction": mean_j_reduction(),
        "per_job": per_job_table(),
        "failures": failures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimal_beats_naive_on_every_job() {
        for job in Job::PHASE1_SUITE {
            let j_n = naive_cost(job).j();
            let j_o = optimal_cost(job).j();
            assert!(
                j_o < j_n,
                "{}: J_opt={j_o} must be < J_naive={j_n}",
                job.id()
            );
            assert!(
                optimal_cost(job).e <= naive_cost(job).e,
                "{}: optimal must not increase hard errors",
                job.id()
            );
        }
    }

    #[test]
    fn suite_mean_j_reduction_meets_target() {
        let mean = mean_j_reduction();
        assert!(
            mean + f64::EPSILON >= MIN_MEAN_J_REDUCTION,
            "mean J reduction {mean} < target {MIN_MEAN_J_REDUCTION}"
        );
    }

    #[test]
    fn locate_edit_ratio_matches_phase0_lower_bound() {
        let ratio = gamma(Job::LocateEditKnownSymbol);
        assert!(
            ratio >= 6.0,
            "locate+edit ratio {ratio} fell below Phase 0 bound 6.0"
        );
    }

    #[test]
    fn objective_weights_match_adr() {
        assert_eq!(ALPHA, 1.0);
        assert_eq!(BETA, 50.0);
        assert_eq!(GAMMA, 200.0);
    }

    #[test]
    fn recommended_paths_are_nonempty() {
        for job in Job::PHASE1_SUITE {
            assert!(!recommended_path(job).is_empty());
        }
    }

    #[test]
    fn harness_optimal_beats_naive_ci_green() {
        let report = harness_optimal_beats_naive();
        assert_eq!(report["ok"], true, "{report}");
        assert!(report["known_symbol"]["gamma"].as_f64().unwrap() >= MIN_KNOWN_SYMBOL_GAMMA);
        assert!(report["explore"]["gamma"].as_f64().unwrap() >= MIN_EXPLORE_GAMMA);
        assert!(report["suite_median_gamma"].as_f64().unwrap() >= MIN_SUITE_MEDIAN_GAMMA);
        assert!(
            report["suite_median_gamma_without_heavy_roam"]
                .as_f64()
                .unwrap()
                >= MIN_SUITE_MEDIAN_GAMMA
        );
        assert_eq!(report["heavy_roam_flips_median"], false);
        assert_eq!(
            report["land_on_known_regression"]["caught_by_harness"],
            true
        );
        // Job A class: 1900/220 ≈ 8.64
        let g = report["known_symbol"]["gamma"].as_f64().unwrap();
        assert!((g - 1900.0 / 220.0).abs() < 1e-9);
    }

    #[test]
    fn heavy_roam_outlier_has_low_gamma_but_does_not_flip_median() {
        let g_heavy = gamma(Job::HeavyRoamExplore);
        assert!(g_heavy < 2.0, "expected heavy-roam Γ<2, got {g_heavy}");
        assert!(suite_median_gamma() >= MIN_SUITE_MEDIAN_GAMMA);
        assert!(suite_median_gamma_without_heavy_roam() >= MIN_SUITE_MEDIAN_GAMMA);
        // Including the outlier must not drop median below the floor.
        assert!(suite_median_gamma() >= MIN_SUITE_MEDIAN_GAMMA);
    }

    #[test]
    fn known_symbol_j_le_naive_third() {
        let j_n = naive_cost(Job::LocateEditKnownSymbol).j();
        let j_o = optimal_cost(Job::LocateEditKnownSymbol).j();
        assert!(j_o <= j_n / 3.0, "J_opt={j_o} J_naive/3={}", j_n / 3.0);
    }

    #[test]
    fn land_on_known_regression_fails_known_gates_even_if_median_ok() {
        // If known-symbol regresses to land-prepend (ΔJ=+1154), Γ collapses below 6
        // while suite median can still look healthy from other jobs.
        let j_n = naive_cost(Job::LocateEditKnownSymbol).j();
        let j_regressed = optimal_cost(Job::LocateEditKnownSymbol).j() + 1154.0;
        let g_regressed = j_n / j_regressed;
        assert!(
            g_regressed < MIN_KNOWN_SYMBOL_GAMMA,
            "regressed Γ={g_regressed} should fail known-symbol floor"
        );
        assert!(
            suite_median_gamma() >= MIN_SUITE_MEDIAN_GAMMA,
            "median still green — proves independent known-symbol gate is required"
        );
        let report = harness_optimal_beats_naive();
        assert_eq!(
            report["land_on_known_regression"]["caught_by_harness"],
            true
        );
    }

    #[test]
    fn phase0_job_a_constants_unchanged() {
        assert_eq!(naive_cost(Job::LocateEditKnownSymbol).j(), 1900.0);
        assert_eq!(optimal_cost(Job::LocateEditKnownSymbol).j(), 220.0);
        assert_eq!(HEAVY_ROAM_T, 853.0);
        assert_eq!(LAND_T, 1104.0);
    }
}
