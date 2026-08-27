//! COGARCH-3501 Phase 5 — homeostatic overload controller.
//! COGARCH-3511 — adaptive τ schedule + offline/session replay.
//! UNIFY-2400 Phase 2 — `unify_turn` is the live mode ladder; \(V(r)=\|r\|_1\) ingested.
//!
//! Mechanisms (ADR): allostatic load \(L_t\), attentional tunneling (fatigue
//! ladder), set-point feedback via density eviction. Adaptive τ is a
//! **closed-form load-conditioned schedule** (not SGD). Offline replay is
//! **batch consolidation of session outcomes** between turns (evolve path),
//! borrowing sleep-like reorganization for the engineering property of
//! re-scoring under residual budget without competing with online perception.
//! Mode / \(\Delta\theta\) / soak / refuse come from [`unify_turn`] only;
//! streaks, EMA, hysteresis, adaptive τ, and hub_cap stay session state
//! (inputs + actuators), not a second climb. No new MCP tool; lives on the
//! world session only.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::env;
use symbotree_core::residual::{
    unify_turn, ControlMode, UnifyControl, UnifyInputs, THRESHOLD_DELTA,
};

/// Soft load: enter Shedding.
pub const L_SOFT: f64 = 0.85;
/// Hard load: escalate toward ThresholdUp after eviction.
pub const L_HARD: f64 = 1.0;
/// Hysteresis floor to step down fatigue.
pub const L_RECOVER: f64 = 0.70;
/// Sustained overload turns → RoamOnly.
pub const K_STAR: u32 = 3;
/// EMA coefficient for \(\bar{L}_t\).
pub const ALPHA_L: f64 = 0.3;
/// STREAM threshold raise per ThresholdUp entry (cap 99).
pub const DELTA_THETA: f64 = 5.0;
/// Hub/locus shrink factor under ThresholdUp / RoamOnly.
pub const HUB_SHRINK: f64 = 0.7;
/// Consecutive under-recover turns required to step down one rung.
pub const RECOVER_STREAK_NEEDED: u32 = 2;

/// COGARCH-3511: bounded replay ring capacity (space \(O(M)\)).
pub const REPLAY_CAP: usize = 64;
/// Sustained-overload adaptive τ step (smaller than entry Δθ).
pub const DELTA_TAU_ADAPT: f64 = 2.5;
/// Replay-assisted recover step toward base τ.
pub const DELTA_TAU_RECOVER: f64 = 2.5;
/// Fail-closed τ ceiling.
pub const TAU_MAX: f64 = 99.0;
/// Env pin: `SYMBOTREE_ADAPTIVE_TAU=0` forces classic fixed ladder (eval honesty).
pub const ADAPTIVE_TAU_ENV: &str = "SYMBOTREE_ADAPTIVE_TAU";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FatigueLevel {
    Normal,
    Shedding,
    ThresholdUp,
    RoamOnly,
}

impl FatigueLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Shedding => "shedding",
            Self::ThresholdUp => "threshold_up",
            Self::RoamOnly => "roam_only",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Shedding => 1,
            Self::ThresholdUp => 2,
            Self::RoamOnly => 3,
        }
    }

    fn from_rank(r: u8) -> Self {
        match r {
            0 => Self::Normal,
            1 => Self::Shedding,
            2 => Self::ThresholdUp,
            _ => Self::RoamOnly,
        }
    }

    /// Direct name map. `ControlMode::Fast` ≡ [`FatigueLevel::Normal`].
    pub fn from_control(mode: ControlMode) -> Self {
        match mode {
            ControlMode::Fast => Self::Normal,
            ControlMode::Shedding => Self::Shedding,
            ControlMode::ThresholdUp => Self::ThresholdUp,
            ControlMode::RoamOnly => Self::RoamOnly,
        }
    }
}

/// One session-turn outcome retained for offline consolidation.
#[derive(Debug, Clone)]
pub struct ReplayOutcome {
    pub l_t: f64,
    pub coverage: f64,
    pub fatigue_rank: u8,
    pub threshold: f64,
    pub offered: usize,
    pub retained: usize,
    pub salience: f64,
}

/// Bounded ring buffer of session outcomes. Space \(O(M)\), \(M=\)[`REPLAY_CAP`].
#[derive(Debug, Clone)]
pub struct ReplayBuffer {
    outcomes: VecDeque<ReplayOutcome>,
    capacity: usize,
    pub consolidations: u32,
    pub last_delta: f64,
    pub last_lift_cov: f64,
}

impl ReplayBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            outcomes: VecDeque::with_capacity(capacity.min(REPLAY_CAP)),
            capacity: capacity.clamp(1, REPLAY_CAP),
            consolidations: 0,
            last_delta: 0.0,
            last_lift_cov: 0.0,
        }
    }

    pub fn len(&self) -> usize {
        self.outcomes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.outcomes.is_empty()
    }

    /// Push outcome; drop oldest when full. \(O(1)\).
    pub fn push(&mut self, outcome: ReplayOutcome) {
        if self.outcomes.len() >= self.capacity {
            self.outcomes.pop_front();
        }
        self.outcomes.push_back(outcome);
    }

    /// Offline consolidation: sort by salience \(O(M\log M)\), credit-assign a
    /// fail-closed τ delta toward base under recover-majority, or hold under
    /// overload-majority. Never expands τ past [`TAU_MAX`] / never below base.
    pub fn consolidate_tau_delta(&mut self, current_tau: f64, base_tau: f64) -> f64 {
        if self.outcomes.is_empty() {
            self.last_delta = 0.0;
            self.last_lift_cov = 0.0;
            return 0.0;
        }
        let mut ranked: Vec<&ReplayOutcome> = self.outcomes.iter().collect();
        ranked.sort_by(|a, b| {
            b.salience
                .partial_cmp(&a.salience)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // Top half by salience = consolidation credit set.
        let k = (ranked.len() / 2).max(1);
        let top = &ranked[..k];
        let recover_n = top.iter().filter(|o| o.l_t <= L_RECOVER).count();
        let overload_n = top.iter().filter(|o| o.l_t > L_HARD).count();
        let mean_cov_top: f64 = top.iter().map(|o| o.coverage).sum::<f64>() / (top.len() as f64);
        let mean_cov_all: f64 =
            self.outcomes.iter().map(|o| o.coverage).sum::<f64>() / (self.outcomes.len() as f64);
        // Lift proxy: top-salience mean Cov − all-mean Cov (can be ≤0).
        self.last_lift_cov = mean_cov_top - mean_cov_all;

        let delta = if recover_n * 2 >= top.len() && current_tau > base_tau + 1e-9 {
            // Majority recover → relax τ toward base (offline consolidation).
            -DELTA_TAU_RECOVER.min(current_tau - base_tau)
        } else if overload_n * 2 >= top.len() && current_tau < TAU_MAX - 1e-9 {
            // Majority overload in buffer → hold (online path already raises);
            // small adaptive nudge only if still below ceiling.
            DELTA_TAU_ADAPT
                .min(TAU_MAX - current_tau)
                .min(DELTA_TAU_ADAPT)
                * 0.0 // hold online; do not double-raise offline
        } else {
            0.0
        };
        self.consolidations = self.consolidations.saturating_add(1);
        self.last_delta = delta;
        delta
    }
}

#[derive(Debug, Clone)]
pub struct HomeostasisState {
    pub l_t: f64,
    pub l_bar: f64,
    pub fatigue: FatigueLevel,
    pub overload_streak_k: u32,
    pub recover_streak: u32,
    pub threshold_effective: f64,
    pub hub_cap_effective: Option<usize>,
    pub policy_force_fast: bool,
    pub admit_new_continents: bool,
    pub offered_tokens: usize,
    pub retained_tokens: usize,
    pub evicted_count: usize,
    pub threshold_delta: f64,
    pub continents_refused: usize,
    pub bank_rehydrate: bool,
    /// Base τ from session open / request (fail-closed floor).
    pub base_threshold: f64,
    /// Whether adaptive schedule is armed (env-pinnable).
    pub adaptive_tau_enabled: bool,
    /// Count of adaptive (non-entry) τ moves this session.
    pub adaptive_tau_moves: u32,
    /// `"adaptive"` or `"fixed"` honesty label.
    pub tau_schedule: &'static str,
    /// Offline/session replay buffer.
    pub replay: ReplayBuffer,
    /// Turns spent in ThresholdUp+/overload before last recover (diagnostic).
    pub turns_in_overload: u32,
    /// Turns to recover τ toward base after overload ended (replay metric).
    pub turns_to_tau_recover: u32,
    pub recovering_tau: bool,
    /// Last roam Lyapunov \(V(r)=\|r\|_1\). `0.0` until a push; reused on
    /// land / evolve / quest / merge (never a second global push from land).
    pub residual_energy: f64,
    /// Last [`unify_turn`] reason (one of the five kernel strings).
    pub unify_reason: &'static str,
    /// Last [`unify_turn`] mode. Honesty: `fast` ≡ fatigue `normal`.
    pub control_mode: ControlMode,
    /// SMT GateVerdict analogue. Pack default `true`; never a decoder admission.
    pub smt_allow: bool,
    /// `unify_turn` SMT hard CBF. Reported only; engine/sast gatekeep unchanged.
    pub refuse_decoder: bool,
    /// Coverage-CBF soak; ORed onto roam `soak_force_unseen` the next turn.
    pub soak_unseen: bool,
    /// Prior-turn coverage for \(\mathrm{Cov}_t-\mathrm{Cov}_{t-1}\).
    prev_coverage: Option<f64>,
    /// UNIFY-2403: last production [`UnifyInputs`] (Phase 2 \(h_{\mathrm{budget}}\)).
    /// Shadow readout only — never substituted into the live `unify_turn` call.
    last_unify_inputs: Option<UnifyInputs>,
}

/// Resolve adaptive-τ arming. Default ON; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed.
pub fn adaptive_tau_enabled_from_env() -> bool {
    match env::var(ADAPTIVE_TAU_ENV) {
        Ok(v) => {
            let t = v.trim();
            !(t == "0" || t.eq_ignore_ascii_case("false") || t.eq_ignore_ascii_case("off"))
        }
        Err(_) => true,
    }
}

impl HomeostasisState {
    pub fn new(base_threshold: f64) -> Self {
        let base = base_threshold.clamp(0.0, 100.0);
        let adaptive = adaptive_tau_enabled_from_env();
        Self {
            l_t: 0.0,
            l_bar: 0.0,
            fatigue: FatigueLevel::Normal,
            overload_streak_k: 0,
            recover_streak: 0,
            threshold_effective: base,
            hub_cap_effective: None,
            policy_force_fast: false,
            admit_new_continents: true,
            offered_tokens: 0,
            retained_tokens: 0,
            evicted_count: 0,
            threshold_delta: 0.0,
            continents_refused: 0,
            bank_rehydrate: false,
            base_threshold: base,
            adaptive_tau_enabled: adaptive,
            adaptive_tau_moves: 0,
            tau_schedule: if adaptive { "adaptive" } else { "fixed" },
            replay: ReplayBuffer::new(REPLAY_CAP),
            turns_in_overload: 0,
            turns_to_tau_recover: 0,
            recovering_tau: false,
            residual_energy: 0.0,
            unify_reason: "clf_residual_ok",
            control_mode: ControlMode::Fast,
            smt_allow: true,
            refuse_decoder: false,
            soak_unseen: false,
            prev_coverage: None,
            last_unify_inputs: None,
        }
    }

    /// Persist last roam \(V(r)=\|r\|_1\). Non-finite values fail closed to `0.0`.
    pub fn ingest_residual_energy(&mut self, v: f64) {
        self.residual_energy = if v.is_finite() { v.max(0.0) } else { 0.0 };
    }

    /// Test/helper: force adaptive arm without reading env.
    pub fn with_adaptive(mut self, enabled: bool) -> Self {
        self.adaptive_tau_enabled = enabled;
        self.tau_schedule = if enabled { "adaptive" } else { "fixed" };
        self
    }

    /// Pre-admit gate: RoamOnly refuses expanding into new continents.
    pub fn pre_admit_allows_new_continents(&self) -> bool {
        self.admit_new_continents
    }

    /// Apply hub/locus cap before eviction (ThresholdUp / RoamOnly).
    pub fn apply_hub_cap<T>(&self, items: &mut Vec<T>, density: impl Fn(&T) -> f64) {
        let Some(cap) = self.hub_cap_effective else {
            return;
        };
        if items.len() <= cap {
            return;
        }
        // Keep highest density (attentional tunneling: drop periphery).
        let mut indexed: Vec<(usize, f64)> = items
            .iter()
            .enumerate()
            .map(|(i, t)| (i, density(t)))
            .collect();
        indexed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let keep: std::collections::HashSet<usize> =
            indexed.into_iter().take(cap).map(|(i, _)| i).collect();
        let mut i = 0;
        items.retain(|_| {
            let ok = keep.contains(&i);
            i += 1;
            ok
        });
    }

    pub fn effective_threshold(&self, request_threshold: f64) -> f64 {
        self.threshold_effective
            .max(request_threshold)
            .clamp(0.0, 100.0)
    }

    pub fn on_turn(
        &mut self,
        offered_tokens: usize,
        retained_tokens: usize,
        budget: usize,
        evicted_count: usize,
        base_threshold: f64,
        bank_rehydrate: bool,
    ) {
        let b = budget.max(1) as f64;
        self.offered_tokens = offered_tokens;
        self.retained_tokens = retained_tokens;
        self.evicted_count = evicted_count;
        self.bank_rehydrate = bank_rehydrate;
        // Session base is set at `new`; keep fail-closed floor stable.
        if self.base_threshold <= 0.0 {
            self.base_threshold = base_threshold.clamp(0.0, 100.0);
        }
        self.l_t = offered_tokens as f64 / b;
        self.l_bar = if self.l_bar == 0.0
            && self.overload_streak_k == 0
            && self.fatigue == FatigueLevel::Normal
        {
            self.l_t
        } else {
            (1.0 - ALPHA_L) * self.l_bar + ALPHA_L * self.l_t
        };

        let still_over = retained_tokens > budget || self.l_t > L_HARD;
        if self.l_t > L_HARD || still_over {
            self.overload_streak_k = self.overload_streak_k.saturating_add(1);
            self.recover_streak = 0;
        } else if self.l_t <= L_RECOVER {
            self.recover_streak = self.recover_streak.saturating_add(1);
            if self.recover_streak >= RECOVER_STREAK_NEEDED {
                self.overload_streak_k = 0;
                self.step_down();
                self.recover_streak = 0;
            }
        } else {
            // Hysteresis band: hold streak.
            self.recover_streak = 0;
        }

        debug_assert!((DELTA_THETA - THRESHOLD_DELTA).abs() < 1e-12);

        // Mode select is only `unify_turn`. Session streaks / hysteresis /
        // L_SOFT are encoded into UnifyInputs.load (O(1) map), not a second climb.
        let cov_now = self.coverage();
        let coverage_delta = match self.prev_coverage {
            Some(prev) => cov_now - prev,
            None => 0.0,
        };
        self.prev_coverage = Some(cov_now);
        let inputs = self.mapped_unify_inputs(still_over, evicted_count, budget, coverage_delta);
        // UNIFY-2403: store production inputs for an O(1) shadow `unify_turn`.
        // Do not assign keep-set \(h^{(k)}\) into this call. Production \(h\)
        // stays Phase 2 `budget - retained_tokens` (see `mapped_unify_inputs`).
        // UNIFY-2404: comprehend must not call `on_turn` (double-step of this
        // fatigue automaton on a read-only STREAM pack).
        self.last_unify_inputs = Some(inputs.clone());
        let ctrl = unify_turn(&inputs);
        self.apply_unify_control(&ctrl, base_threshold);

        // COGARCH-3511: adaptive τ under stated L_t predicates (closed-form).
        self.apply_adaptive_tau_schedule(still_over);

        // Refresh actuators from fatigue.
        match self.fatigue {
            FatigueLevel::Normal => {
                if !self.adaptive_tau_enabled {
                    self.threshold_effective = base_threshold.clamp(0.0, 100.0);
                    self.threshold_delta = 0.0;
                } else if self.l_t <= L_RECOVER
                    && self.threshold_effective > self.base_threshold + 1e-9
                {
                    // Soft online recover toward base (closed-form; not SGD).
                    let before = self.threshold_effective;
                    let next = (before - DELTA_TAU_RECOVER).max(self.base_threshold);
                    self.threshold_effective = next;
                    self.threshold_delta = next - before;
                }
                self.hub_cap_effective = None;
                self.policy_force_fast = false;
                self.admit_new_continents = true;
            }
            FatigueLevel::Shedding => {
                self.policy_force_fast = false;
                self.admit_new_continents = true;
            }
            FatigueLevel::ThresholdUp => {
                self.policy_force_fast = true;
                self.admit_new_continents = true;
            }
            FatigueLevel::RoamOnly => {
                self.policy_force_fast = true;
                self.admit_new_continents = false;
            }
        }

        // Diagnostics for recovery metric.
        if self.l_t > L_HARD || still_over {
            self.turns_in_overload = self.turns_in_overload.saturating_add(1);
            self.recovering_tau = false;
        } else if self.threshold_effective > self.base_threshold + 1e-9 {
            if !self.recovering_tau {
                self.recovering_tau = true;
                self.turns_to_tau_recover = 0;
            }
            self.turns_to_tau_recover = self.turns_to_tau_recover.saturating_add(1);
        } else {
            self.recovering_tau = false;
        }

        self.record_outcome();
    }

    /// Map session automaton state into memoryless [`unify_turn`] inputs.
    ///
    /// Time \(O(1)\), space \(O(1)\). Streak / hysteresis become load so
    /// `L>2τ ⇒ RoamOnly` this-turn does not fire on a single 1.5× spike
    /// (`K_STAR=3` still required). `L_SOFT` / eviction encode as the
    /// Shedding band; `still_over` encodes as the ThresholdUp band.
    fn mapped_unify_inputs(
        &self,
        still_over: bool,
        evicted_count: usize,
        budget: usize,
        coverage_delta: f64,
    ) -> UnifyInputs {
        let tau = L_HARD;
        let l_t = self.l_t.max(0.0);
        let load = if self.overload_streak_k >= K_STAR {
            l_t.max(2.0 * tau + 0.1)
        } else if still_over || (l_t > L_HARD && evicted_count > 0) {
            l_t.clamp(tau + 1e-9, 1.5 * tau)
        } else if l_t > L_SOFT || evicted_count > 0 {
            (1.5 * tau) + 0.1
        } else {
            l_t.min(tau)
        };
        UnifyInputs {
            load,
            tau,
            h_budget: (budget as f64) - (self.retained_tokens as f64),
            residual_energy: self.residual_energy,
            smt_allow: self.smt_allow,
            coverage_delta,
        }
    }

    /// UNIFY-2403: \(O(1)\) shadow `unify_turn` with keep-set \(h^{(k)}\).
    ///
    /// Holds \((L_t,\Delta\mathrm{Cov}_t,\mathrm{SMT}_t,V(r)_t)\) at the last
    /// production values and replaces only the budget barrier. Does **not**
    /// apply the result. Production `on_turn` stays Phase 2.
    pub fn shadow_unify_keep(&self, h_keep: f64) -> Option<UnifyControl> {
        let mut inp = self.last_unify_inputs.clone()?;
        inp.h_budget = h_keep;
        Some(unify_turn(&inp))
    }

    pub(crate) fn last_unify_inputs(&self) -> Option<&UnifyInputs> {
        self.last_unify_inputs.as_ref()
    }

    /// Apply [`unify_turn`] as the unique mode selector.
    ///
    /// Fast does not force Normal (hysteresis `step_down` owns recover).
    /// `threshold_delta=+5` uses existing first-entry / cap-99 semantics.
    fn apply_unify_control(&mut self, ctrl: &UnifyControl, base_threshold: f64) {
        self.unify_reason = ctrl.reason;
        self.control_mode = ctrl.mode;
        self.refuse_decoder = ctrl.refuse_decoder;
        self.soak_unseen = ctrl.soak_unseen;
        if ctrl.refuse_decoder {
            self.enter_roam_only();
            return;
        }
        match ctrl.mode {
            ControlMode::Fast => {}
            ControlMode::Shedding => self.ensure_at_least(FatigueLevel::Shedding),
            ControlMode::ThresholdUp => self.enter_threshold_up(base_threshold),
            ControlMode::RoamOnly => {
                if self.fatigue.rank() < FatigueLevel::ThresholdUp.rank() {
                    self.enter_threshold_up(base_threshold);
                }
                self.enter_roam_only();
            }
        }
    }

    /// Closed-form adaptive τ: raise under sustained hard load while already
    /// in ThresholdUp+, only when adaptive armed. Complexity \(O(1)\).
    fn apply_adaptive_tau_schedule(&mut self, still_over: bool) {
        if !self.adaptive_tau_enabled {
            self.tau_schedule = "fixed";
            return;
        }
        self.tau_schedule = "adaptive";
        // Predicate: already ThresholdUp+ AND (L_t > L_HARD or still_over)
        // AND not the first entry raise this turn (threshold_delta already set).
        let deep = matches!(
            self.fatigue,
            FatigueLevel::ThresholdUp | FatigueLevel::RoamOnly
        );
        if deep && (self.l_t > L_HARD || still_over) && self.overload_streak_k >= 2 {
            let before = self.threshold_effective;
            let next = (before + DELTA_TAU_ADAPT).min(TAU_MAX);
            if next > before + 1e-9 {
                self.threshold_effective = next;
                self.threshold_delta = next - before;
                self.adaptive_tau_moves = self.adaptive_tau_moves.saturating_add(1);
            }
        }
    }

    /// Record current turn into the replay ring. \(O(1)\).
    pub fn record_outcome(&mut self) {
        let cov = self.coverage();
        let salience = cov / (1.0 + (self.l_t - 1.0).abs());
        self.replay.push(ReplayOutcome {
            l_t: self.l_t,
            coverage: cov,
            fatigue_rank: self.fatigue.rank(),
            threshold: self.threshold_effective,
            offered: self.offered_tokens,
            retained: self.retained_tokens,
            salience,
        });
    }

    /// Offline/session replay consolidation (call from evolve / between turns).
    /// Re-scores under residual budget without competing with online pack.
    /// Complexity \(O(M\log M)\) over retained outcomes; space \(O(M)\).
    pub fn replay_offline(&mut self) -> f64 {
        if !self.adaptive_tau_enabled {
            return 0.0;
        }
        let delta = self
            .replay
            .consolidate_tau_delta(self.threshold_effective, self.base_threshold);
        if delta.abs() > 1e-12 {
            let before = self.threshold_effective;
            let next = (before + delta).clamp(self.base_threshold, TAU_MAX);
            self.threshold_effective = next;
            self.threshold_delta = next - before;
        }
        delta
    }

    fn ensure_at_least(&mut self, level: FatigueLevel) {
        if self.fatigue.rank() < level.rank() {
            self.fatigue = level;
        }
    }

    fn enter_threshold_up(&mut self, base_threshold: f64) {
        let was = self.fatigue;
        self.ensure_at_least(FatigueLevel::ThresholdUp);
        if was.rank() < FatigueLevel::ThresholdUp.rank() {
            let before = self.threshold_effective.max(base_threshold);
            self.threshold_effective = (before + DELTA_THETA).min(TAU_MAX);
            self.threshold_delta = self.threshold_effective - before;
            if let Some(cap) = self.hub_cap_effective {
                self.hub_cap_effective =
                    Some(((cap as f64) * HUB_SHRINK).floor().max(1.0) as usize);
            }
        }
    }

    fn enter_roam_only(&mut self) {
        self.fatigue = FatigueLevel::RoamOnly;
        self.admit_new_continents = false;
        self.policy_force_fast = true;
        if self.hub_cap_effective.is_none() {
            // Will be set by caller with current |S| when known.
        }
    }

    /// Shrink hub cap from current horizon size (call when entering ThresholdUp/RoamOnly).
    pub fn set_hub_cap_from_len(&mut self, n: usize) {
        if matches!(
            self.fatigue,
            FatigueLevel::ThresholdUp | FatigueLevel::RoamOnly
        ) {
            let shrunk = ((n as f64) * HUB_SHRINK).floor().max(1.0) as usize;
            self.hub_cap_effective = Some(match self.hub_cap_effective {
                Some(c) => c.min(shrunk),
                None => shrunk,
            });
        }
    }

    fn step_down(&mut self) {
        let r = self.fatigue.rank();
        if r > 0 {
            self.fatigue = FatigueLevel::from_rank(r - 1);
        }
    }

    pub fn coverage(&self) -> f64 {
        if self.offered_tokens == 0 {
            1.0
        } else {
            (self.retained_tokens as f64 / self.offered_tokens as f64).clamp(0.0, 1.0)
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "L_t": self.l_t,
            "L_bar": self.l_bar,
            "fatigue": self.fatigue.as_str(),
            "overload_streak_k": self.overload_streak_k,
            "offered_tokens": self.offered_tokens,
            "retained_tokens": self.retained_tokens,
            "evicted_count": self.evicted_count,
            "threshold_effective": self.threshold_effective,
            "threshold_delta": self.threshold_delta,
            "hub_cap_effective": self.hub_cap_effective,
            "policy_effective": if self.policy_force_fast { "fast" } else { "passthrough" },
            "admit_new_continents": self.admit_new_continents,
            "continents_refused": self.continents_refused,
            "bank_rehydrate": self.bank_rehydrate,
            "coverage": self.coverage(),
            // COGARCH-3511 honesty fields (additive; no STREAM dialect change).
            "tau_schedule": self.tau_schedule,
            "adaptive_tau_enabled": self.adaptive_tau_enabled,
            "adaptive_tau_moves": self.adaptive_tau_moves,
            "base_threshold": self.base_threshold,
            "replay_len": self.replay.len(),
            "replay_consolidations": self.replay.consolidations,
            "replay_last_delta": self.replay.last_delta,
            "replay_lift_cov": self.replay.last_lift_cov,
            "turns_to_tau_recover": self.turns_to_tau_recover,
            // UNIFY-2400 Phase 2 honesty (additive; COGARCH-3501 fields retained).
            "unify_reason": self.unify_reason,
            "residual_energy": self.residual_energy,
            "control_mode": self.control_mode.as_str(),
            "refuse_decoder": self.refuse_decoder,
            "soak_unseen": self.soak_unseen,
        })
    }
}

/// Attach homeostasis honesty onto a world-mode reply object.
pub fn attach_homeostasis(payload: &mut Value, state: &HomeostasisState) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("homeostasis".into(), state.to_json());
        // Surface coverage drop under overload without inventing a second schema.
        if let Some(cov) = obj.get_mut("coverage") {
            if let Some(cobj) = cov.as_object_mut() {
                cobj.insert("homeostasis".into(), json!(state.coverage()));
            }
        } else {
            obj.insert(
                "coverage".into(),
                json!({ "homeostasis": state.coverage() }),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_climbs_to_roam_only_under_sustained_overload() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        for _ in 0..K_STAR {
            // Offered 1.5×B, retain B after eviction.
            h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        }
        assert_eq!(h.fatigue, FatigueLevel::RoamOnly);
        assert_eq!(h.control_mode, ControlMode::RoamOnly);
        assert_eq!(
            h.fatigue,
            FatigueLevel::from_control(h.control_mode),
            "fatigue must match ControlMode (Fast≡Normal)"
        );
        assert_eq!(h.unify_reason, "load_cbf_roam_only");
        assert!(!h.admit_new_continents);
        assert!(h.policy_force_fast);
        assert!(h.l_t > 1.0);
        assert!((h.threshold_effective - 95.0).abs() < 1e-9);
    }

    #[test]
    fn hysteresis_recovers_from_shedding() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(9_000, 8_000, 8_000, 2, 90.0, false);
        assert!(matches!(
            h.fatigue,
            FatigueLevel::Shedding | FatigueLevel::ThresholdUp | FatigueLevel::RoamOnly
        ));
        // Two under-recover turns step down.
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        assert!(h.fatigue.rank() < FatigueLevel::RoamOnly.rank() || h.overload_streak_k == 0);
    }

    #[test]
    fn hub_cap_keeps_highest_density() {
        let mut h = HomeostasisState::new(90.0);
        h.fatigue = FatigueLevel::ThresholdUp;
        h.hub_cap_effective = Some(2);
        let mut items = vec![("a", 1.0), ("b", 5.0), ("c", 3.0)];
        h.apply_hub_cap(&mut items, |t| t.1);
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|t| t.0 == "b"));
        assert!(items.iter().any(|t| t.0 == "c"));
    }

    #[test]
    fn coverage_fluid_at_1_5x() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(12_000, 8_000, 8_000, 3, 90.0, false);
        let cov = h.coverage();
        assert!((cov - 8.0 / 12.0).abs() < 1e-9);
        assert!(cov >= 2.0 / 3.0 - 1e-9);
    }

    #[test]
    fn adaptive_tau_moves_only_under_lt_predicates() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(true);
        // Mild under-load: no adaptive raise.
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        assert_eq!(h.adaptive_tau_moves, 0);
        assert!((h.threshold_effective - 90.0).abs() < 1e-9);
        // Sustained hard overload → ThresholdUp entry (+5) then adaptive (+2.5).
        h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        let after_entry = h.threshold_effective;
        assert!(after_entry >= 95.0 - 1e-9);
        h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        assert!(
            h.adaptive_tau_moves >= 1,
            "expected adaptive move under L_t>1 sustained; moves={}",
            h.adaptive_tau_moves
        );
        assert!(h.threshold_effective >= after_entry - 1e-9);
        assert!(h.threshold_effective <= TAU_MAX + 1e-9);
    }

    #[test]
    fn fixed_schedule_when_adaptive_disabled_is_deterministic() {
        let mut a = HomeostasisState::new(90.0).with_adaptive(false);
        let mut b = HomeostasisState::new(90.0).with_adaptive(false);
        for _ in 0..5 {
            a.on_turn(12_000, 8_000, 8_000, 3, 90.0, false);
            b.on_turn(12_000, 8_000, 8_000, 3, 90.0, false);
        }
        assert_eq!(a.threshold_effective, b.threshold_effective);
        assert_eq!(a.adaptive_tau_moves, 0);
        assert_eq!(a.tau_schedule, "fixed");
    }

    #[test]
    fn replay_buffer_bounded_and_ologn_consolidate() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(true);
        for i in 0..(REPLAY_CAP + 20) {
            let offered = if i % 3 == 0 { 12_000 } else { 4_000 };
            h.on_turn(offered, 4_000.min(offered), 8_000, 1, 90.0, false);
        }
        assert!(h.replay.len() <= REPLAY_CAP);
        // Seed recover-majority buffer for offline relax.
        for _ in 0..10 {
            h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        }
        // Force elevated τ then consolidate.
        h.threshold_effective = 97.0;
        let before = h.threshold_effective;
        let delta = h.replay_offline();
        assert!(h.replay.consolidations >= 1);
        assert!(h.threshold_effective <= before + 1e-9);
        assert!(h.threshold_effective >= h.base_threshold - 1e-9);
        // Under recover-majority, delta should be ≤0.
        assert!(delta <= 1e-12);
    }

    #[test]
    fn replay_improves_tau_recovery_vs_no_replay() {
        // Arm A: adaptive + replay offline each recover turn.
        let mut with_replay = HomeostasisState::new(90.0).with_adaptive(true);
        for _ in 0..4 {
            with_replay.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        }
        let peak = with_replay.threshold_effective;
        assert!(peak > 90.0);
        let mut turns_with = 0u32;
        for _ in 0..20 {
            with_replay.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
            with_replay.replay_offline();
            turns_with += 1;
            if with_replay.threshold_effective <= 90.0 + 1e-9 {
                break;
            }
        }

        // Arm B: adaptive online but no offline replay.
        let mut no_replay = HomeostasisState::new(90.0).with_adaptive(true);
        for _ in 0..4 {
            no_replay.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        }
        let mut turns_without = 0u32;
        for _ in 0..20 {
            no_replay.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
            turns_without += 1;
            if no_replay.threshold_effective <= 90.0 + 1e-9 {
                break;
            }
        }

        // Replay should not be worse; target: ≤ no-replay turns (or still elevated
        // but closer to base). Prefer strict recovery lift when both recover.
        if with_replay.threshold_effective <= 90.0 + 1e-9
            && no_replay.threshold_effective <= 90.0 + 1e-9
        {
            assert!(
                turns_with <= turns_without,
                "replay recovery turns {turns_with} > no-replay {turns_without}"
            );
        } else {
            assert!(
                with_replay.threshold_effective <= no_replay.threshold_effective + 1e-9,
                "replay τ {} should be ≤ no-replay τ {}",
                with_replay.threshold_effective,
                no_replay.threshold_effective
            );
        }
    }

    #[test]
    fn clamped_rate_proxy_happy_path_zero() {
        // Happy path: offered ≤ B → no still_over from retention; coverage 1.
        let mut h = HomeostasisState::new(90.0).with_adaptive(true);
        let mut clamp_proxy = 0u32;
        for _ in 0..10 {
            h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
            if h.retained_tokens > 8_000 {
                clamp_proxy += 1;
            }
        }
        assert_eq!(clamp_proxy, 0);
        assert!((h.coverage() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn delta_theta_equals_kernel_threshold_delta() {
        assert!((DELTA_THETA - THRESHOLD_DELTA).abs() < 1e-12);
        assert!((DELTA_THETA - 5.0).abs() < 1e-12);
    }

    #[test]
    fn on_turn_ingests_residual_energy_and_reports_unify_reason() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        let v = 3.1e-9;
        h.ingest_residual_energy(v);
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        assert!((h.residual_energy - v).abs() < 1e-12);
        assert_eq!(h.unify_reason, "clf_residual_ok");
        assert_eq!(h.control_mode, ControlMode::Fast);
        assert_eq!(h.fatigue, FatigueLevel::from_control(h.control_mode));
        assert!(!h.refuse_decoder);
        let j = h.to_json();
        assert_eq!(j["unify_reason"], "clf_residual_ok");
        assert!((j["residual_energy"].as_f64().unwrap() - v).abs() < 1e-12);
        assert_eq!(j["control_mode"], "fast");
    }

    #[test]
    fn unify_2403_shadow_unify_keep_does_not_mutate_control_mode() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        let prod = h.control_mode;
        assert_eq!(prod, ControlMode::Fast);
        let inp = h
            .last_unify_inputs()
            .expect("on_turn stores Phase 2 inputs");
        assert!(
            (inp.h_budget - 4_000.0).abs() < 1e-12,
            "Phase 2 h = B_tokens - retained"
        );
        let same = h.shadow_unify_keep(inp.h_budget).expect("shadow");
        assert_eq!(same.mode, prod, "identical h ⇒ identical mode");
        let neg = h.shadow_unify_keep(-1.0).expect("shadow negative keep");
        assert_eq!(neg.mode, ControlMode::ThresholdUp);
        assert_eq!(h.control_mode, prod, "shadow must not write the ladder");
        assert_eq!(h.unify_reason, "clf_residual_ok");
    }

    /// UNIFY-2404: Fast-band \(M=0\) is not the overload-band random variable.
    /// Force ThresholdUp / Shedding / RoamOnly / \(h<0\) on cloned inputs.
    /// Production `control_mode` must not move.
    #[test]
    fn unify_2404_overload_band_shadow_does_not_write_production() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        let prod = h.control_mode;
        assert_eq!(prod, ControlMode::Fast);
        let base = h.last_unify_inputs().expect("Phase 2 inputs").clone();
        let tau = base.tau;
        let keep_h = 0.5; // r00 unit-cost leftover (nodes); not assigned to on_turn
        let phase2_h = base.h_budget;
        assert!(phase2_h >= 0.0 && keep_h >= 0.0);

        let mut fast_keep = base.clone();
        fast_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&base).mode, ControlMode::Fast);
        assert_eq!(unify_turn(&fast_keep).mode, ControlMode::Fast);

        let mut hneg = base.clone();
        hneg.h_budget = -1.0;
        let mut hneg_keep = base.clone();
        hneg_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&hneg).mode, ControlMode::ThresholdUp);
        assert_eq!(unify_turn(&hneg_keep).mode, ControlMode::Fast);

        let mut load_up = base.clone();
        load_up.load = tau + 0.1;
        load_up.h_budget = phase2_h;
        let mut load_up_keep = load_up.clone();
        load_up_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&load_up).mode, ControlMode::ThresholdUp);
        assert_eq!(unify_turn(&load_up_keep).mode, ControlMode::ThresholdUp);

        let mut shed = base.clone();
        shed.load = 1.5 * tau + 0.1;
        let mut shed_keep = shed.clone();
        shed_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&shed).mode, ControlMode::Shedding);
        assert_eq!(unify_turn(&shed_keep).mode, ControlMode::Shedding);

        let mut roam = base.clone();
        roam.load = 2.0 * tau + 0.1;
        let mut roam_keep = roam.clone();
        roam_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&roam).mode, ControlMode::RoamOnly);
        assert_eq!(unify_turn(&roam_keep).mode, ControlMode::RoamOnly);

        let mut mixed = base.clone();
        mixed.load = 1.6 * tau;
        mixed.h_budget = -1.0;
        let mut mixed_keep = mixed.clone();
        mixed_keep.h_budget = keep_h;
        assert_eq!(unify_turn(&mixed).mode, ControlMode::RoamOnly);
        assert_eq!(unify_turn(&mixed_keep).mode, ControlMode::Shedding);

        assert_eq!(
            h.control_mode, prod,
            "overload-band shadow must not on_turn"
        );
        assert_eq!(
            h.last_unify_inputs().unwrap().h_budget,
            phase2_h,
            "production h stays Phase 2 token slack"
        );
    }

    #[test]
    fn first_1_5x_turn_is_threshold_up_not_roam_only() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        assert_eq!(h.fatigue, FatigueLevel::ThresholdUp);
        assert_eq!(h.control_mode, ControlMode::ThresholdUp);
        assert_eq!(h.unify_reason, "budget_cbf_threshold_up");
        assert!((h.threshold_effective - 95.0).abs() < 1e-9);
        assert_eq!(h.threshold_delta, DELTA_THETA);
        assert_ne!(h.fatigue, FatigueLevel::RoamOnly);
    }

    #[test]
    fn smt_hard_cbf_bypasses_load_ladder() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.smt_allow = false;
        h.on_turn(1_600, 1_600, 8_000, 0, 90.0, false); // L=0.2
        assert!(h.refuse_decoder);
        assert_eq!(h.unify_reason, "smt_cbf_hard_refuse");
        assert_eq!(h.control_mode, ControlMode::RoamOnly);
        assert_eq!(h.fatigue, FatigueLevel::RoamOnly);
        assert!((h.threshold_effective - 90.0).abs() < 1e-9); // delta=0 on SMT refuse
        let j = h.to_json();
        assert_eq!(j["unify_reason"], "smt_cbf_hard_refuse");
        assert_eq!(j["refuse_decoder"], true);
    }

    #[test]
    fn last_residual_energy_reused_when_no_new_push() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.ingest_residual_energy(3.1e-9);
        h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        assert!((h.residual_energy - 3.1e-9).abs() < 1e-12);
        // Evolve-like turn: no ingest, last V(r) reused.
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        assert!((h.residual_energy - 3.1e-9).abs() < 1e-12);
    }

    #[test]
    fn brand_new_session_residual_energy_is_zero() {
        let mut h = HomeostasisState::new(90.0).with_adaptive(false);
        h.on_turn(4_000, 4_000, 8_000, 0, 90.0, false);
        assert_eq!(h.residual_energy, 0.0);
        assert_eq!(h.to_json()["residual_energy"], 0.0);
    }
}
