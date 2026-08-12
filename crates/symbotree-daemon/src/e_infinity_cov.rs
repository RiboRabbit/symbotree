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
//!
//! AGENT-3708 — scheduled unseen-hub soak (soak-then-act): mission /
//! `pack_context` land|roam consume focus token [`SOAK_FORCE_UNSEEN_FOCUS`] to
//! admit previously-unseen corpus hubs under Evict\(_B\). Abort when
//! \(\bar L_t > \tau_L\) ([`TAU_L_SOAK`]); never fake `meets_floor` via
//! double-count. Claim: \(\mathbb{E}[T]\le(\phi-c_0)/(\varepsilon p)\) with
//! \(\phi=0.45\), suite \(N_{\mathrm{hubs}}=12\), \(\varepsilon=k/N\), \(p\approx 1\)
//! ⇒ ≤8 scheduled turns when per-turn progress succeeds.

use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

/// Ticket / epoch markers for honesty envelope.
pub const TICKET: &str = "COGARCH-3514";
/// AGENT-3708 schedule honesty (same envelope; not a new MCP tool/mode).
pub const AGENT_TICKET: &str = "AGENT-3708";
pub const EPOCH: &str = "E∞";

/// Primary soak metric name.
pub const PRIMARY_METRIC: &str = "cum_hub_cov";

/// KPI floor for cumulative hub coverage under an operable soak (WORLD-3302
/// hub_stream_cov floor reused as the progressive floor).
pub const CUM_HUB_COV_FLOOR: f64 = 0.45;

/// Default horizon length \(T\) for the bounded soak PoC.
pub const DEFAULT_HORIZON_T: usize = 8;

/// AGENT-3708: suite corpus size for the ≤8-turn gate (live tip may be 13).
pub const SCHEDULED_CORPUS_N: usize = 12;

/// AGENT-3708: scheduled turn budget (land + force-unseen roams).
pub const SCHEDULED_TURN_BUDGET: usize = 8;

/// Focus token (sticky-style) forcing next unseen corpus hubs on roam.
/// Not a new `pack_context` mode — filtered from file focus like `sticky:`.
pub const SOAK_FORCE_UNSEEN_FOCUS: &str = "soak_force_unseen";

/// Overload abort threshold \(\tau_L\) for \(\bar L_t\) (aligned with homeostasis
/// [`crate::homeostasis::L_HARD`] = 1.0). Honest abort; no fake floor.
pub const TAU_L_SOAK: f64 = 1.0;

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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SoakScheduleNote {
    pub force_unseen: bool,
    pub aborted_overload: bool,
    pub l_bar: f64,
    pub tau_l: f64,
    pub forced_hubs: Vec<String>,
    pub unseen_remaining_before: usize,
    pub turn_budget: usize,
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
    /// AGENT-3708: last schedule honesty (force-unseen / overload abort).
    pub schedule: SoakScheduleNote,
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
        self.trajectory.windows(2).all(|w| w[1] + 1e-12 >= w[0])
    }

    pub fn budget_ok(&self) -> bool {
        self.last_retained <= self.last_budget
    }

    pub fn meets_floor(&self) -> bool {
        self.cum_hub_cov() + 1e-12 >= CUM_HUB_COV_FLOOR
    }

    /// Unique covered hub ids (corpus ∩ seen) — double-count refuse basis.
    pub fn unique_covered_hubs(&self) -> BTreeSet<String> {
        self.seen.intersection(&self.corpus).cloned().collect()
    }
}

/// Strip [`SOAK_FORCE_UNSEEN_FOCUS`] tokens from focus; return (armed, file paths).
///
/// Complexity: \(O(m)\) over focus entries. Policy tokens are not file paths.
pub fn parse_soak_force_unseen_focus(focus: &[String]) -> (bool, Vec<String>) {
    let mut armed = false;
    let mut files = Vec::with_capacity(focus.len());
    for s in focus {
        let t = s.trim();
        if t.is_empty() {
            continue;
        }
        if t == SOAK_FORCE_UNSEEN_FOCUS || t.eq_ignore_ascii_case("soak_force_unseen") {
            armed = true;
            continue;
        }
        // Allow `soak_force_unseen:<k>` for optional per-turn hub count hint.
        if let Some(rest) = t.strip_prefix("soak_force_unseen:") {
            armed = true;
            let _ = rest; // k parsed by caller via hub_cap; token alone arms policy
            continue;
        }
        files.push(s.clone());
    }
    (armed, files)
}

/// Select up to `k` previously-unseen corpus hubs (stable BTree order).
///
/// Complexity: \(O(|C|)\) scan + \(O(k)\) output; space \(O(k)\). Does not mutate
/// state. Evict_B still bounds retained set after roam admits these paths.
pub fn select_unseen_hubs(state: &SoakState, k: usize) -> Vec<String> {
    if k == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(k.min(state.corpus.len()));
    for p in &state.corpus {
        if !state.seen.contains(p) {
            out.push(p.clone());
            if out.len() >= k {
                break;
            }
        }
    }
    out
}

/// Unseen corpus hubs remaining: \(|C\setminus W|\).
pub fn unseen_remaining(state: &SoakState) -> usize {
    state
        .corpus
        .iter()
        .filter(|p| !state.seen.contains(*p))
        .count()
}

/// \(\mathbb{E}[T]\le(\phi-c_0)/(\varepsilon p)\) upper bound (exact under i.i.d.
/// Bernoulli progress with success probability \(p\) and per-success lift
/// \(\varepsilon\)). Closed-form when \(\varepsilon p>0\); else \(+\infty\).
pub fn expected_turns_upper_bound(phi: f64, c0: f64, eps: f64, p: f64) -> f64 {
    if phi <= c0 + 1e-15 {
        return 0.0;
    }
    let denom = eps * p;
    if denom <= 1e-15 {
        return f64::INFINITY;
    }
    (phi - c0) / denom
}

/// Look up soak state for `world_id` (clone) — used by roam force-unseen.
pub fn peek_soak_state(world_id: &str) -> Option<SoakState> {
    soak_registry()
        .lock()
        .ok()
        .and_then(|g| g.get(world_id).cloned())
}

/// Attach AGENT-3708 schedule honesty before the next `record_soak_turn`.
pub fn note_soak_schedule(world_id: &str, note: SoakScheduleNote) {
    let mut guard = soak_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = guard
        .entry(world_id.to_string())
        .or_insert_with(|| SoakState {
            world_id: world_id.to_string(),
            corpus: BTreeSet::new(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: DEFAULT_HORIZON_T,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 0,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.0,
            last_continent: 0.0,
            last_homeostasis: 0.0,
            schedule: SoakScheduleNote::default(),
        });
    state.schedule = note;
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
/// beyond set intersection cardinality. Re-inserting an already-seen hub is a
/// no-op (unique-hub honesty / double-count refuse).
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
    let mut guard = soak_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = guard
        .entry(input.world_id.to_string())
        .or_insert_with(|| SoakState {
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
            schedule: SoakScheduleNote::default(),
        });
    let _cov = apply_soak_turn(state, &input);
    envelope_from_state(state, input.mode)
}

/// Build envelope JSON from a soak state snapshot.
pub fn envelope_from_state(state: &SoakState, mode: &str) -> Value {
    let cum = state.cum_hub_cov();
    let unique = state.unique_covered_hubs();
    let meets = state.meets_floor();
    // Honesty: never claim floor when meets_floor is false; abort never fakes it.
    let schedule = &state.schedule;
    json!({
        "ticket": TICKET,
        "agent_ticket": AGENT_TICKET,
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
        "seen_hubs": unique.len(),
        "unique_hub_ids": unique.iter().cloned().collect::<Vec<_>>(),
        "lift": state.lift(),
        "soak_floor": CUM_HUB_COV_FLOOR,
        "meets_floor": meets,
        "monotonic_nondecreasing": state.monotonic_nondecreasing(),
        "trajectory": state.trajectory,
        "mode": mode,
        "claim_bound": "working_set_coverage_under_B_not_omniscience",
        "soak_force_unseen": schedule.force_unseen,
        "soak_aborted_overload": schedule.aborted_overload,
        "L_bar": schedule.l_bar,
        "tau_L": schedule.tau_l,
        "forced_hubs": schedule.forced_hubs,
        "unseen_remaining_before": schedule.unseen_remaining_before,
        "turn_budget": if schedule.turn_budget == 0 {
            SCHEDULED_TURN_BUDGET
        } else {
            schedule.turn_budget
        },
        "complexity": {
            "update": "O(n log n)",
            "select_unseen": "O(|C|)",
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
        schedule: SoakScheduleNote::default(),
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

/// AGENT-3708 offline forced-unseen soak: land `land_slots`, then admit
/// `per_turn` unseen hubs until \(\mathrm{cum}\ge\phi\) or `max_turns`.
///
/// Under \(p=1\), \(\varepsilon=k/N\), \(\mathbb{E}[T]\le(\phi-c_0)/\varepsilon\).
/// Suite gate: \(N=12\), \(\phi=0.45\), \(T\le 8\).
#[derive(Debug, Clone)]
pub struct ForcedSoakReport {
    pub trajectory: Vec<f64>,
    pub turns: usize,
    pub meets_floor: bool,
    pub aborted_overload: bool,
    pub unique_hub_count: usize,
    pub cov0: f64,
    pub expected_t_bound: f64,
}

pub fn simulate_forced_unseen_soak(
    corpus_size: usize,
    land_slots: usize,
    per_turn: usize,
    max_turns: usize,
    overload_at_turn: Option<usize>,
) -> ForcedSoakReport {
    let n = corpus_size.max(1);
    let land_k = land_slots.max(1).min(n);
    let k = per_turn.max(1).min(n);
    let corpus: Vec<String> = (0..n).map(|i| format!("hub-{i:04}")).collect();
    let mut state = SoakState {
        world_id: "forced-sim".into(),
        corpus: corpus.iter().cloned().collect(),
        seen: BTreeSet::new(),
        turns: 0,
        horizon_t: max_turns,
        trajectory: Vec::new(),
        cov0: 0.0,
        last_budget: land_k,
        last_retained: 0,
        last_clamped: false,
        last_instant: 0.0,
        last_continent: 1.0,
        last_homeostasis: 1.0,
        schedule: SoakScheduleNote::default(),
    };
    // Turn 1: land retains first land_k hubs (may be < φ).
    let land_ret: Vec<String> = corpus.iter().take(land_k).cloned().collect();
    apply_soak_turn(
        &mut state,
        &SoakTurnInput {
            world_id: "forced-sim",
            mode: "land",
            budget_tokens: land_k,
            retained_tokens: land_k,
            hub_stream_cov_instant: land_k as f64 / n as f64,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &land_ret,
            corpus_hub_paths: &corpus,
        },
    );
    let mut aborted = false;
    while state.turns < max_turns && !state.meets_floor() {
        if overload_at_turn.is_some_and(|t| state.turns + 1 >= t) {
            state.schedule = SoakScheduleNote {
                force_unseen: true,
                aborted_overload: true,
                l_bar: TAU_L_SOAK + 0.1,
                tau_l: TAU_L_SOAK,
                forced_hubs: Vec::new(),
                unseen_remaining_before: unseen_remaining(&state),
                turn_budget: max_turns,
            };
            // Honest abort: re-record current retained set (no new hubs).
            let retained: Vec<String> = state.seen.iter().cloned().collect();
            let abort_cov = state.cum_hub_cov();
            apply_soak_turn(
                &mut state,
                &SoakTurnInput {
                    world_id: "forced-sim",
                    mode: "roam",
                    budget_tokens: land_k,
                    retained_tokens: retained.len().min(land_k),
                    hub_stream_cov_instant: abort_cov,
                    continent_cov: 1.0,
                    homeostasis_cov: 0.5,
                    clamped: false,
                    retained_hub_paths: &retained,
                    corpus_hub_paths: &[],
                },
            );
            aborted = true;
            break;
        }
        let before = unseen_remaining(&state);
        let forced = select_unseen_hubs(&state, k);
        if forced.is_empty() {
            break;
        }
        state.schedule = SoakScheduleNote {
            force_unseen: true,
            aborted_overload: false,
            l_bar: 0.2,
            tau_l: TAU_L_SOAK,
            forced_hubs: forced.clone(),
            unseen_remaining_before: before,
            turn_budget: max_turns,
        };
        // Working set after Evict_B proxy: keep last land_k of (seen ∪ forced).
        let mut retained: Vec<String> = state.seen.iter().cloned().collect();
        retained.extend(forced.iter().cloned());
        if retained.len() > land_k {
            let skip = retained.len() - land_k;
            retained = retained.into_iter().skip(skip).collect();
        }
        apply_soak_turn(
            &mut state,
            &SoakTurnInput {
                world_id: "forced-sim",
                mode: "roam",
                budget_tokens: land_k,
                retained_tokens: retained.len(),
                hub_stream_cov_instant: retained.len() as f64 / n as f64,
                continent_cov: 1.0,
                homeostasis_cov: 1.0,
                clamped: false,
                retained_hub_paths: &retained,
                corpus_hub_paths: &[],
            },
        );
    }
    let eps = k as f64 / n as f64;
    let bound = expected_turns_upper_bound(CUM_HUB_COV_FLOOR, state.cov0, eps, 1.0);
    ForcedSoakReport {
        trajectory: state.trajectory.clone(),
        turns: state.turns,
        meets_floor: state.meets_floor(),
        aborted_overload: aborted,
        unique_hub_count: state.unique_covered_hubs().len(),
        cov0: state.cov0,
        expected_t_bound: bound,
    }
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
            schedule: SoakScheduleNote::default(),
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
            schedule: SoakScheduleNote::default(),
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
        assert_eq!(env["agent_ticket"], AGENT_TICKET);
        assert_eq!(env["epoch"], EPOCH);
        assert_eq!(env["primary_metric"], PRIMARY_METRIC);
        assert!((env["cum_hub_cov"].as_f64().unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(env["clamped"], false);
        assert_eq!(env["budget_ok"], true);
        assert_eq!(env["complexity"]["full_corpus_rescan"], "refused");
        assert_eq!(env["meets_floor"], true);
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
            schedule: SoakScheduleNote::default(),
        };
        let huge: Vec<String> = (0..(MAX_CORPUS_HUBS + 50))
            .map(|i| format!("h{i}"))
            .collect();
        let retained: Vec<String> = (0..(MAX_SOAK_LOCI + 20)).map(|i| format!("h{i}")).collect();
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
            schedule: SoakScheduleNote::default(),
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
        assert!(!state.meets_floor());
    }

    #[test]
    fn double_count_same_hub_does_not_inflate_cov() {
        let corpus: Vec<String> = (0..12).map(|i| format!("hub-{i:04}")).collect();
        let retained = vec!["hub-0000".into(), "hub-0001".into()];
        let mut state = SoakState {
            world_id: "dc".into(),
            corpus: corpus.iter().cloned().collect(),
            seen: BTreeSet::new(),
            turns: 0,
            horizon_t: 8,
            trajectory: Vec::new(),
            cov0: 0.0,
            last_budget: 2,
            last_retained: 0,
            last_clamped: false,
            last_instant: 0.0,
            last_continent: 1.0,
            last_homeostasis: 1.0,
            schedule: SoakScheduleNote::default(),
        };
        let input = SoakTurnInput {
            world_id: "dc",
            mode: "roam",
            budget_tokens: 2,
            retained_tokens: 2,
            hub_stream_cov_instant: 2.0 / 12.0,
            continent_cov: 1.0,
            homeostasis_cov: 1.0,
            clamped: false,
            retained_hub_paths: &retained,
            corpus_hub_paths: &corpus,
        };
        let c1 = apply_soak_turn(&mut state, &input);
        let c2 = apply_soak_turn(&mut state, &input);
        assert!((c1 - 2.0 / 12.0).abs() < 1e-12);
        assert!((c2 - c1).abs() < 1e-12, "double-count inflated cov");
        assert_eq!(state.unique_covered_hubs().len(), 2);
    }

    #[test]
    fn empty_unseen_set_selects_nothing() {
        let corpus = ["a".into(), "b".into()];
        let mut state = SoakState {
            world_id: "empty".into(),
            corpus: corpus.iter().cloned().collect(),
            seen: corpus.iter().cloned().collect(),
            turns: 1,
            horizon_t: 8,
            trajectory: vec![1.0],
            cov0: 1.0,
            last_budget: 2,
            last_retained: 2,
            last_clamped: false,
            last_instant: 1.0,
            last_continent: 1.0,
            last_homeostasis: 1.0,
            schedule: SoakScheduleNote::default(),
        };
        assert!(select_unseen_hubs(&state, 3).is_empty());
        assert_eq!(unseen_remaining(&state), 0);
        let _ = &mut state;
    }

    #[test]
    fn forced_unseen_reaches_phi_within_eight_on_12_hub_corpus() {
        // Stall baseline: land keeps 2/12 ≈ 0.167; force k=1 unseen until φ.
        // E[T] ≤ (0.45 − 0.167) / (1/12) ≈ 3.4 ⇒ ≤8 with margin.
        let report = simulate_forced_unseen_soak(
            SCHEDULED_CORPUS_N,
            /*land_slots*/ 2,
            /*per_turn*/ 1,
            SCHEDULED_TURN_BUDGET,
            None,
        );
        assert!(
            report.meets_floor,
            "traj={:?} turns={}",
            report.trajectory, report.turns
        );
        assert!(
            report.turns <= SCHEDULED_TURN_BUDGET,
            "turns={} > {}",
            report.turns,
            SCHEDULED_TURN_BUDGET
        );
        assert!(!report.aborted_overload);
        assert!(report.expected_t_bound <= SCHEDULED_TURN_BUDGET as f64 + 1e-9);
        assert_eq!(
            report.unique_hub_count,
            report
                .trajectory
                .last()
                .map(|c| (c * SCHEDULED_CORPUS_N as f64).round() as usize)
                .unwrap_or(0)
        );
        let env_meets = report.meets_floor
            && report.trajectory.last().copied().unwrap_or(0.0) + 1e-12 >= CUM_HUB_COV_FLOOR;
        assert!(env_meets);
    }

    #[test]
    fn overload_abort_stops_without_fake_floor() {
        let report = simulate_forced_unseen_soak(
            SCHEDULED_CORPUS_N,
            2,
            1,
            SCHEDULED_TURN_BUDGET,
            Some(2), // abort on first force-unseen attempt
        );
        assert!(report.aborted_overload);
        assert!(
            !report.meets_floor
                || report.trajectory.last().copied().unwrap_or(0.0) >= CUM_HUB_COV_FLOOR,
            "abort must not claim floor falsely: traj={:?}",
            report.trajectory
        );
        // With land-only 2/12, floor not met.
        assert!(!report.meets_floor);
    }

    #[test]
    fn parse_force_unseen_strips_policy_token() {
        let (armed, files) = parse_soak_force_unseen_focus(&[
            SOAK_FORCE_UNSEEN_FOCUS.into(),
            "crates/symbotree-daemon/src/world.rs".into(),
        ]);
        assert!(armed);
        assert_eq!(files.len(), 1);
        let (armed2, files2) = parse_soak_force_unseen_focus(&["soak_force_unseen:2".into()]);
        assert!(armed2);
        assert!(files2.is_empty());
    }

    #[test]
    fn expected_turns_bound_matches_claim() {
        let phi = CUM_HUB_COV_FLOOR;
        let c0 = 2.0 / 12.0;
        let eps = 1.0 / 12.0;
        let p = 1.0;
        let bound = expected_turns_upper_bound(phi, c0, eps, p);
        assert!((bound - (phi - c0) / eps).abs() < 1e-12);
        assert!(bound <= SCHEDULED_TURN_BUDGET as f64);
    }
}
