//! COGARCH-3514 — E∞ continuous Cov→1 soak (working-set coverage under \(B\)).
//!
//! Named mechanism (not metaphor):
//! - “Coverage → 1” is **not** omniscience. Borrowed engineering property is
//!   **working-set coverage under capacity \(B\)**: as land→roam→evolve
//!   (and sticky/merge when applicable) proceeds over a declared corpus +
//!   horizon \(T\), the union of retained loci’ measured Cov rises toward 1
//!   *without* violating eviction≻clamp or inventing a second MCP tool.
//! - Instantaneous `hub_stream_cov` (WORLD-3302) remains a secondary honesty
//!   field. Primary soak metric is **cumulative hub coverage**
//!   \(\mathrm{Cov}^{\mathrm{cum}}_{\mathrm{hub}}(t)=|W_t|/|C|\) where \(C\)
//!   is the declared corpus of hub paths and \(W_t=\bigcup_{i\le t}S_i\) the
//!   union of per-turn retained hubs (each \(S_i\) already Evict\(_B\)-bounded).
//! - This is **coverage / retrieval completeness under budget**, not plasticity
//!   SGD (COGARCH-3515 stays chartered; \(\sigma\) weights never update here).
//!
//! Complexity: Cov update \(O(n\log n)\) over hubs/loci per turn (BTreeSet
//! insert + trajectory push); space \(O(n)\) with caps — refuse full-corpus
//! rescan each turn and exponential history.
//!
//! Bound (soak protocol): closed-form \(\mathbb{E}[\mathrm{Cov}(T)]\) under
//! adversarial density ranking is intractable without a generative model of
//! value-density. Substitute: under fixed \(B\), policy=`fast`, LOAD=0 eval
//! pin, if each turn admits \(\ge k\ge 1\) previously-unseen corpus hubs while
//! uncovered remain, then \(\mathrm{Cov}^{\mathrm{cum}}(t)\ge\min(1,\,t\cdot k/|C|)\).
//! PoC measures the trajectory; does **not** claim Cov=1 from a single cold
//! land when \(|C|\) exceeds what \(B\) can retain in one turn.

use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

/// Ticket / epoch markers for honesty envelope.
pub const TICKET: &str = "COGARCH-3514";
pub const EPOCH: &str = "E∞";

/// Primary soak metric name.
pub const PRIMARY_METRIC: &str = "cum_hub_cov";

/// KPI floor for cumulative hub coverage under an operable soak (WORLD-3302
/// hub_stream_cov floor reused as the progressive floor).
pub const CUM_HUB_COV_FLOOR: f64 = 0.45;

/// Default horizon length \(T\) for the bounded soak PoC.
pub const DEFAULT_HORIZON_T: usize = 8;

/// Cap cumulative seen-hub bookkeeping (space bound).
pub const MAX_SOAK_LOCI: usize = 256;

/// Cap trajectory samples retained in the envelope.
pub const MAX_TRAJECTORY: usize = 64;

/// Cap declared corpus size (refuse unbounded atlas).
pub const MAX_CORPUS_HUBS: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub struct SoakTurnInput<'a> {
    pub world_id: &'a str,
    pub mode: &'a str,
    pub budget_tokens: usize,
    pub retained_tokens: usize,
    pub hub_stream_cov_instant: f64,
    pub continent_cov: f64,
    pub homeostasis_cov: f64,
    pub clamped: bool,
    pub retained_hub_paths: &'a [String],
    /// Declared corpus (candidate hubs). Empty → bootstrap from retained.
    pub corpus_hub_paths: &'a [String],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoakState {
    pub world_id: String,
    pub corpus: BTreeSet<String>,
    pub seen: BTreeSet<String>,
    pub turns: usize,
    pub horizon_t: usize,
    pub trajectory: Vec<f64>,
    pub cov0: f64,
    pub last_budget: usize,
    pub last_retained: usize,
    pub last_clamped: bool,
    pub last_instant: f64,
    pub last_continent: f64,
    pub last_homeostasis: f64,
}

impl SoakState {
    pub fn cum_hub_cov(&self) -> f64 {
        if self.corpus.is_empty() {
            return 1.0;
        }
        let covered = self.seen.intersection(&self.corpus).count();
        covered as f64 / self.corpus.len() as f64
    }

    pub fn lift(&self) -> f64 {
        self.cum_hub_cov() - self.cov0
    }

    pub fn monotonic_nondecreasing(&self) -> bool {
        self.trajectory
            .windows(2)
            .all(|w| w[1] + 1e-12 >= w[0])
    }

    pub fn budget_ok(&self) -> bool {
        self.last_retained <= self.last_budget
    }

    pub fn meets_floor(&self) -> bool {
        self.cum_hub_cov() + 1e-12 >= CUM_HUB_COV_FLOOR
    }
}

fn soak_registry() -> &'static Mutex<HashMap<String, SoakState>> {
    use std::sync::OnceLock;
    static REG: OnceLock<Mutex<HashMap<String, SoakState>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Pure Cov update used by unit tests and the daemon soak ledger.
///
/// Complexity: \(O(n\log n)\) over incoming hub paths (BTreeSet inserts) plus
/// \(O(1)\) trajectory push with a fixed cap — never rescans the full corpus
/// beyond set intersection cardinality.
pub fn apply_soak_turn(state: &mut SoakState, input: &SoakTurnInput<'_>) -> f64 {
    if state.corpus.is_empty() {
        let bootstrap: BTreeSet<String> = if input.corpus_hub_paths.is_empty() {
            input.retained_hub_paths.iter().cloned().collect()
        } else {
            input
                .corpus_hub_paths
                .iter()
                .take(MAX_CORPUS_HUBS)
                .cloned()
                .collect()
        };
        state.corpus = bootstrap;
    } else if !input.corpus_hub_paths.is_empty() {
        for p in input.corpus_hub_paths.iter().take(MAX_CORPUS_HUBS) {
            if state.corpus.len() >= MAX_CORPUS_HUBS {
                break;
            }
            state.corpus.insert(p.clone());
        }
    }

    for p in input.retained_hub_paths {
        if state.seen.len() >= MAX_SOAK_LOCI {
            break;
        }
        state.seen.insert(p.clone());
    }

    state.turns = state.turns.saturating_add(1);
    let cov = state.cum_hub_cov();
    if state.turns == 1 {
        state.cov0 = cov;
    }
    if state.trajectory.len() < MAX_TRAJECTORY {
        state.trajectory.push(cov);
    } else if let Some(last) = state.trajectory.last_mut() {
        *last = cov;
    }
    state.last_budget = input.budget_tokens;
    state.last_retained = input.retained_tokens;
    state.last_clamped = input.clamped;
    state.last_instant = input.hub_stream_cov_instant;
    state.last_continent = input.continent_cov;
    state.last_homeostasis = input.homeostasis_cov;
    cov
}

/// Record one soak turn for `world_id` and return the honesty envelope.
pub fn record_soak_turn(input: SoakTurnInput<'_>) -> Value {
    let mut guard = soak_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let state = guard.entry(input.world_id.to_string()).or_insert_with(|| {
        SoakState {
            world_id: input.world_id.to_string(),
            corpus: BTreeSet::new(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: DEFAULT_HORIZON_T,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: input.budget_tokens,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.0,
            last_continent: 0.0,
            last_homeostasis: 0.0,
        }
    });
    let _cov = apply_soak_turn(state, &input);
    envelope_from_state(state, input.mode)
}

/// Build envelope JSON from a soak state snapshot.
pub fn envelope_from_state(state: &SoakState, mode: &str) -> Value {
    let cum = state.cum_hub_cov();
    json!({
        "ticket": TICKET,
        "epoch": EPOCH,
        "primary_metric": PRIMARY_METRIC,
        "cum_hub_cov": cum,
        "hub_stream_cov_instant": state.last_instant,
        "continent_cov": state.last_continent,
        "homeostasis_cov": state.last_homeostasis,
        "turns": state.turns,
        "horizon_T": state.horizon_t,
        "budget_tokens": state.last_budget,
        "retained_tokens": state.last_retained,
        "budget_ok": state.budget_ok(),
        "clamped": state.last_clamped,
        "corpus_hubs": state.corpus.len(),
        "seen_hubs": state.seen.intersection(&state.corpus).count(),
        "lift": state.lift(),
        "soak_floor": CUM_HUB_COV_FLOOR,
        "meets_floor": state.meets_floor(),
        "monotonic_nondecreasing": state.monotonic_nondecreasing(),
        "trajectory": state.trajectory,
        "mode": mode,
        "claim_bound": "working_set_coverage_under_B_not_omniscience",
        "complexity": {
            "update": "O(n log n)",
            "space": "O(n) capped",
            "full_corpus_rescan": "refused",
            "exponential_history": "refused",
        },
    })
}

/// Offline constrained-\(B\) soak: admit `per_turn` fresh corpus hubs each turn.
///
/// Proof sketch: with \(|C|=n\), \(k=\)`per_turn`, after \(t\) turns
/// \(\mathrm{Cov}\ge\min(1,\,tk/n)\). Returns the trajectory.
pub fn simulate_constrained_soak(
    corpus_size: usize,
    budget_slots: usize,
    turns: usize,
) -> Vec<f64> {
    let n = corpus_size.max(1);
    let k = budget_slots.max(1).min(n);
    let corpus: Vec<String> = (0..n).map(|i| format!("hub-{i:04}")).collect();
    let mut state = SoakState {
        world_id: "sim".into(),
        corpus: corpus.iter().cloned().collect(),
        seen: BTreeSet::new(),
        turns: 0,
        horizon_t: turns,
        trajectory: Vec::new(),
        cov0: 0.0,
        last_budget: k,
        last_retained: 0,
        last_clamped: false,
        last_instant: 0.0,
        last_continent: 1.0,
        last_homeostasis: 1.0,
    };
    for t in 0..turns {
        let start = (t * k) % n;
        let mut retained = Vec::with_capacity(k);
        for i in 0..k {
            retained.push(corpus[(start + i) % n].clone());
        }
        // Instant cov under B: k/n
        let instant = k as f64 / n as f64;
        let input = SoakTurnInput {
            world_id: "sim",
            mode: "land",
            budget_tokens: k,
            retained_tokens: k,
            hub_stream_cov_instant: instant,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &retained,
            corpus_hub_paths: &corpus,
        };
        apply_soak_turn(&mut state, &input);
    }
    state.trajectory
}

/// Expected lower bound \(\min(1, tk/n)\) after `turns` under the protocol above.
pub fn expected_cov_lower_bound(corpus_size: usize, per_turn: usize, turns: usize) -> f64 {
    let n = corpus_size.max(1) as f64;
    let k = per_turn.max(1) as f64;
    (turns as f64 * k / n).min(1.0)
}

pub fn clear_soak_registry_for_tests() {
    if let Ok(mut g) = soak_registry().lock() {
        g.clear();
    }
}

pub fn soak_test_lock() -> std::sync::MutexGuard<'static, ()> {
    use std::sync::OnceLock;
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constrained_soak_lifts_toward_one() {
        let _g = soak_test_lock();
        clear_soak_registry_for_tests();
        let traj = simulate_constrained_soak(/*corpus*/ 20, /*slots*/ 4, /*T*/ 5);
        assert_eq!(traj.len(), 5);
        assert!(traj[0] + 1e-12 >= 0.2); // 4/20
        assert!(traj.last().copied().unwrap_or(0.0) + 1e-12 >= 0.8); // 16/20 after wrap-free progress
        assert!(traj.windows(2).all(|w| w[1] + 1e-12 >= w[0]));
        let bound = expected_cov_lower_bound(20, 4, 5);
        assert!(
            traj.last().copied().unwrap_or(0.0) + 1e-9 >= bound - 1e-9,
            "traj={traj:?} bound={bound}"
        );
    }

    #[test]
    fn saturating_corpus_stays_at_one() {
        let corpus = vec!["a".into(), "b".into()];
        let mut state = SoakState {
            world_id: "sat".into(),
            corpus: corpus.iter().cloned().collect(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: 4,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 10,
            last_retained: 0,
            last_clamped: false,
            last_instant: 1.0,
            last_continent: 1.0,
            last_homeostasis: 1.0,
        };
        let input = SoakTurnInput {
            world_id: "sat",
            mode: "land",
            budget_tokens: 10,
            retained_tokens: 2,
            hub_stream_cov_instant: 1.0,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &corpus,
            corpus_hub_paths: &corpus,
        };
        let cov = apply_soak_turn(&mut state, &input);
        assert!((cov - 1.0).abs() < 1e-12);
        assert!(state.meets_floor());
        assert!(state.budget_ok());
    }

    #[test]
    fn budget_law_flagged_when_retained_exceeds_b() {
        let corpus = vec!["a".into()];
        let mut state = SoakState {
            world_id: "b".into(),
            corpus: corpus.iter().cloned().collect(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: 1,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 0,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.0,
            last_continent: 1.0,
            last_homeostasis: 1.0,
        };
        let input = SoakTurnInput {
            world_id: "b",
            mode: "land",
            budget_tokens: 5,
            retained_tokens: 9,
            hub_stream_cov_instant: 1.0,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &corpus,
            corpus_hub_paths: &corpus,
        };
        apply_soak_turn(&mut state, &input);
        assert!(!state.budget_ok());
    }

    #[test]
    fn record_soak_turn_emits_envelope() {
        let _g = soak_test_lock();
        clear_soak_registry_for_tests();
        let paths = vec!["p1".into(), "p2".into(), "p3".into(), "p4".into()];
        let retained = vec!["p1".into(), "p2".into()];
        let env = record_soak_turn(SoakTurnInput {
            world_id: "tenant:alpha:soak-1",
            mode: "land",
            budget_tokens: 100,
            retained_tokens: 40,
            hub_stream_cov_instant: 0.5,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &retained,
            corpus_hub_paths: &paths,
        });
        assert_eq!(env["ticket"], TICKET);
        assert_eq!(env["epoch"], EPOCH);
        assert_eq!(env["primary_metric"], PRIMARY_METRIC);
        assert!((env["cum_hub_cov"].as_f64().unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(env["clamped"], false);
        assert_eq!(env["budget_ok"], true);
        assert_eq!(env["complexity"]["full_corpus_rescan"], "refused");
    }

    #[test]
    fn complexity_caps_refuse_unbounded_growth() {
        let mut state = SoakState {
            world_id: "cap".into(),
            corpus: BTreeSet::new(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: 1,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 1,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.0,
            last_continent: 1.0,
            last_homeostasis: 1.0,
        };
        let huge: Vec<String> = (0..(MAX_CORPUS_HUBS + 50))
            .map(|i| format!("h{i}"))
            .collect();
        let retained: Vec<String> = (0..(MAX_SOAK_LOCI + 20))
            .map(|i| format!("h{i}"))
            .collect();
        let input = SoakTurnInput {
            world_id: "cap",
            mode: "land",
            budget_tokens: 1,
            retained_tokens: 1,
            hub_stream_cov_instant: 0.01,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &retained,
            corpus_hub_paths: &huge,
        };
        apply_soak_turn(&mut state, &input);
        assert!(state.corpus.len() <= MAX_CORPUS_HUBS);
        assert!(state.seen.len() <= MAX_SOAK_LOCI);
    }

    #[test]
    fn single_cold_land_does_not_claim_omniscience_on_partial() {
        // Partial retain under B: Cov=0.25, not 1.0 — honesty.
        let corpus: Vec<String> = (0..8).map(|i| format!("c{i}")).collect();
        let retained = vec!["c0".into(), "c1".into()];
        let mut state = SoakState {
            world_id: "partial".into(),
            corpus: corpus.iter().cloned().collect(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: 8,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 2,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.25,
            last_continent: 1.0,
            last_homeostasis: 1.0,
        };
        let cov = apply_soak_turn(
            &mut state,
            &SoakTurnInput {
                world_id: "partial",
                mode: "land",
                budget_tokens: 2,
                retained_tokens: 2,
                hub_stream_cov_instant: 0.25,
                continent_cov: 1.0,
                homeostasis_cov: 1.0,
                clamped: false,
                retained_hub_paths: &retained,
                corpus_hub_paths: &corpus,
            },
        );
        assert!((cov - 0.25).abs() < 1e-12);
        assert!(cov < 1.0 - 1e-9);
    }
}
