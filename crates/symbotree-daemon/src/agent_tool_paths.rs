//! COGARCH-3525: agent tool-use path scoring harness.
//!
//! Scores fixed playbook policies under the Phase 0 objective
//! \(J = \alpha T + \beta S + \gamma E\) using live-measured constants.
//! This is **not** an online MDP solver — it is a falsifiable CI gate that the
//! documented optimal playbooks beat naive baselines on the canonical job suite.

/// Objective weights from COGARCH-3525 Phase 0 evidence.
pub const ALPHA: f64 = 1.0;
pub const BETA: f64 = 50.0;
pub const GAMMA: f64 = 200.0;

/// Minimum mean relative reduction \(1 - J_{opt}/J_{naive}\) across the suite.
pub const MIN_MEAN_J_REDUCTION: f64 = 0.20;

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
    LocateEditKnownSymbol,
    ExploreUnknownCrate,
    HealSastKnownFile,
    WorldNavigate,
    ClosedLoopStatus,
}

impl Job {
    pub const ALL: [Job; 5] = [
        Job::LocateEditKnownSymbol,
        Job::ExploreUnknownCrate,
        Job::HealSastKnownFile,
        Job::WorldNavigate,
        Job::ClosedLoopStatus,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Job::LocateEditKnownSymbol => "locate_edit_known_symbol",
            Job::ExploreUnknownCrate => "explore_unknown_crate",
            Job::HealSastKnownFile => "heal_sast_known_file",
            Job::WorldNavigate => "world_navigate",
            Job::ClosedLoopStatus => "closed_loop_status",
        }
    }
}

/// Phase 0 live-measured naive vs optimal body costs.
///
/// Sources: `COGARCH-3525-agent-tool-use-standard-evidence.json` path matrix.
pub fn naive_cost(job: Job) -> PathCost {
    match job {
        // Bare index dump (~1800 body-token estimate) + 2 steps; 0 hard errors
        // but high T and high mis-locate risk modeled in T, not E.
        Job::LocateEditKnownSymbol => PathCost {
            t: 1800.0,
            s: 2.0,
            e: 0.0,
        },
        // land(1104) + comprehend three files (1490)
        Job::ExploreUnknownCrate => PathCost {
            t: 1104.0 + 1490.0,
            s: 2.0,
            e: 0.0,
        },
        // land-first anti-pattern before SAST
        Job::HealSastKnownFile => PathCost {
            t: 1104.0 + 40.0,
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
            t: 1104.0 + 80.0,
            s: 3.0,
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
        // land + roam(file)
        Job::ExploreUnknownCrate => PathCost {
            t: 1104.0 + 419.0,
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
    }
}

pub fn j_reduction(job: Job) -> f64 {
    let j_n = naive_cost(job).j();
    let j_o = optimal_cost(job).j();
    debug_assert!(j_n > 0.0);
    1.0 - (j_o / j_n)
}

pub fn mean_j_reduction() -> f64 {
    let sum: f64 = Job::ALL.iter().copied().map(j_reduction).sum();
    sum / Job::ALL.len() as f64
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
        Job::ClosedLoopStatus => {
            "list_promote_status -> run_closed_loop(dry_run=true)"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimal_beats_naive_on_every_job() {
        for job in Job::ALL {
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
        // Phase 0 derivation: J_naive/J_R3 >= ~6 for known symbol.
        let ratio = naive_cost(Job::LocateEditKnownSymbol).j()
            / optimal_cost(Job::LocateEditKnownSymbol).j();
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
        for job in Job::ALL {
            assert!(!recommended_path(job).is_empty());
        }
    }
}
