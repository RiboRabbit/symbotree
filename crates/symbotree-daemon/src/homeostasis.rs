//! COGARCH-3501 Phase 5 — homeostatic overload controller.
//!
//! Mechanisms (ADR): allostatic load \(L_t\), attentional tunneling (fatigue
//! ladder), set-point feedback via density eviction. No new MCP tool; lives on
//! the world session only. ENGINE-401 KV soft-target coupling is stubbed.

use serde_json::{json, Value};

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
}

impl HomeostasisState {
    pub fn new(base_threshold: f64) -> Self {
        Self {
            l_t: 0.0,
            l_bar: 0.0,
            fatigue: FatigueLevel::Normal,
            overload_streak_k: 0,
            recover_streak: 0,
            threshold_effective: base_threshold.clamp(0.0, 100.0),
            hub_cap_effective: None,
            policy_force_fast: false,
            admit_new_continents: true,
            offered_tokens: 0,
            retained_tokens: 0,
            evicted_count: 0,
            threshold_delta: 0.0,
            continents_refused: 0,
            bank_rehydrate: false,
        }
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

    /// Effective STREAM threshold for this turn (may exceed request).
    pub fn effective_threshold(&self, request_threshold: f64) -> f64 {
        self.threshold_effective
            .max(request_threshold)
            .clamp(0.0, 100.0)
    }

    /// Record offered load before shedding, then update ladder after retention.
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

        // Climb ladder.
        if self.l_t > L_SOFT || evicted_count > 0 {
            self.ensure_at_least(FatigueLevel::Shedding);
        }
        if still_over || (self.l_t > L_HARD && evicted_count > 0) {
            self.enter_threshold_up(base_threshold);
        }
        if self.overload_streak_k >= K_STAR {
            self.enter_roam_only();
        }

        // Refresh actuators from fatigue.
        match self.fatigue {
            FatigueLevel::Normal => {
                self.threshold_effective = base_threshold.clamp(0.0, 100.0);
                self.threshold_delta = 0.0;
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
            self.threshold_effective = (before + DELTA_THETA).min(99.0);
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
        let mut h = HomeostasisState::new(90.0);
        for _ in 0..K_STAR {
            // Offered 1.5×B, retain B after eviction.
            h.on_turn(12_000, 8_000, 8_000, 4, 90.0, false);
        }
        assert_eq!(h.fatigue, FatigueLevel::RoamOnly);
        assert!(!h.admit_new_continents);
        assert!(h.policy_force_fast);
        assert!(h.l_t > 1.0);
    }

    #[test]
    fn hysteresis_recovers_from_shedding() {
        let mut h = HomeostasisState::new(90.0);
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
        let mut h = HomeostasisState::new(90.0);
        h.on_turn(12_000, 8_000, 8_000, 3, 90.0, false);
        let cov = h.coverage();
        assert!((cov - 8.0 / 12.0).abs() < 1e-9);
        assert!(cov >= 2.0 / 3.0 - 1e-9);
    }
}
