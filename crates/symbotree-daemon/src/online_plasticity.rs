//! COGARCH-3515: Guarded online plasticity (Cal gate; LOAD=0 pin; no edge mutators).
//!
//! Guarded update (linearized residual form):
//! \[
//!   \tilde{w}_{t+1}
//!   = \Pi_{\mathcal{C}}\big(w_t - \eta_t(r_t s_t + \lambda(w_t - w_0))\big)
//! \]
//! with box projection \(\Pi_{\mathcal{C}}\) keeping \(\|w-w_0\|_\infty\le\varepsilon\).
//!
//! Biological borrow (mechanistic):
//! - synaptic scaling / homeostatic plasticity → clip onto compact \(\mathcal{C}\)
//! - gated consolidation → Cal(σ) + env pins admit the write
//! Explicitly **not** continuous STDP.
//!
//! ML borrow: offline-prior SGD + clip (catastrophic-forgetting control without
//! a full continual-learning stack).
//!
//! Hard laws:
//! - `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` ⇒ no-op (eval determinism pin)
//! - `SYMBOTREE_PLASTICITY` default off (fail-closed CI)
//! - Cal gate requires calibrated maturity hash `ee35f1f…`
//! - never silently mutate the maturity artifact on disk
//! - never exposed on `autonomy-edge` (envelope only; no new MCP tool/mode)

use crate::ontology::{
    current_weight_source, sigma_weights_load_enabled, weight_source_honesty, QuestContext,
    WeightSource, FEATURE_DIM, SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::sync::{Mutex, OnceLock};

/// Catalog ticket id.
pub const TICKET: &str = "COGARCH-3515";
/// Honesty epoch label (envelope field, not a new pack_context mode).
pub const EPOCH: &str = "E_plasticity";
/// Fail-closed enable pin (CI default: unset/0 ⇒ disabled).
pub const ENV_PLASTICITY: &str = "SYMBOTREE_PLASTICITY";

pub const DEFAULT_ETA: f64 = 0.01;
pub const DEFAULT_LAMBDA: f64 = 0.1;
/// Box half-width \(\varepsilon\) around prior \(w_0\) (synaptic-scaling analogue).
pub const DEFAULT_CLIP_EPS: f64 = 0.25;
/// Refuse unbounded spike history: max credit samples admitted per turn.
pub const MAX_CREDIT_BUFFER: usize = 64;
/// Context count (explore/security/heal/latency).
pub const NUM_CONTEXTS: usize = 4;
/// Flattened dim \(d = 4 \times 10\).
pub const FLAT_DIM: usize = NUM_CONTEXTS * FEATURE_DIM;

type FlatWeights = [f64; FLAT_DIM];

/// One credit-assignment sample from existing hub/clinic residual signals.
#[derive(Debug, Clone)]
pub struct PlasticCreditSample {
    pub residual: f64,
    pub features: [f64; FEATURE_DIM],
    pub context: QuestContext,
}

/// Result of one guarded update attempt (always auditable).
#[derive(Debug, Clone)]
pub struct GuardedUpdateResult {
    pub applied: bool,
    pub reason: &'static str,
    pub delta_l2: f64,
    pub max_abs_delta: f64,
    pub clip_eps: f64,
    pub eta: f64,
    pub lambda: f64,
    pub samples_used: usize,
    pub cal_passed: bool,
    pub weight_source: String,
    pub load0_pin: bool,
    pub plasticity_enabled: bool,
    pub prior_hash: String,
}

impl GuardedUpdateResult {
    fn refused(
        reason: &'static str,
        weight_source: String,
        load0_pin: bool,
        plasticity_enabled: bool,
        cal_passed: bool,
    ) -> Self {
        Self {
            applied: false,
            reason,
            delta_l2: 0.0,
            max_abs_delta: 0.0,
            clip_eps: DEFAULT_CLIP_EPS,
            eta: DEFAULT_ETA,
            lambda: DEFAULT_LAMBDA,
            samples_used: 0,
            cal_passed,
            weight_source,
            load0_pin,
            plasticity_enabled,
            prior_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
        }
    }
}

#[derive(Debug, Clone)]
struct PlasticState {
    /// Session-local plastic weights (flattened 4×10); never written to maturity FS.
    weights: FlatWeights,
    prior: FlatWeights,
    updates_applied: u64,
}

fn plastic_registry() -> &'static Mutex<HashMap<String, PlasticState>> {
    static REG: OnceLock<Mutex<HashMap<String, PlasticState>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Default ON would break CI determinism — plasticity is fail-closed unless explicitly armed.
pub fn plasticity_enabled() -> bool {
    match env::var(ENV_PLASTICITY) {
        Ok(raw) => {
            let t = raw.trim().to_ascii_lowercase();
            matches!(t.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

fn ctx_index(ctx: QuestContext) -> usize {
    match ctx {
        QuestContext::Explore => 0,
        QuestContext::Security => 1,
        QuestContext::Heal => 2,
        QuestContext::Latency => 3,
    }
}

fn flat_index(ctx: QuestContext, feat: usize) -> usize {
    ctx_index(ctx) * FEATURE_DIM + feat
}

/// Offline prior \(w_0\): fixed 3304 path-prior table (same numeric seed as maturity `w0`).
fn offline_prior_flat() -> FlatWeights {
    // Mirrors QuestContext::fixed_weights / maturity w0 — synaptic prior pull target.
    let explore: [f64; FEATURE_DIM] = [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15];
    let security: [f64; FEATURE_DIM] = [-0.5, 1.4, 0.3, -0.2, 0.1, -0.9, 0.7, 0.2, -0.3, 0.05];
    let heal: [f64; FEATURE_DIM] = [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1];
    let latency: [f64; FEATURE_DIM] = [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, 0.25];
    let mut out = [0.0_f64; FLAT_DIM];
    for (i, v) in explore.iter().enumerate() {
        out[flat_index(QuestContext::Explore, i)] = *v;
    }
    for (i, v) in security.iter().enumerate() {
        out[flat_index(QuestContext::Security, i)] = *v;
    }
    for (i, v) in heal.iter().enumerate() {
        out[flat_index(QuestContext::Heal, i)] = *v;
    }
    for (i, v) in latency.iter().enumerate() {
        out[flat_index(QuestContext::Latency, i)] = *v;
    }
    out
}

/// Cal(σ) gate: only calibrated maturity hash may consolidate plastic writes.
pub fn cal_gate_passes(source: &WeightSource) -> bool {
    matches!(
        source,
        WeightSource::Calibrated { content_hash }
            if content_hash == SIGMA_WEIGHTS_MATURITY_CONTENT_HASH
    )
}

/// Box projection \(\Pi_{\mathcal{C}}\): componentwise clip around prior.
pub fn project_box(w: &mut FlatWeights, prior: &FlatWeights, eps: f64) {
    for i in 0..FLAT_DIM {
        let lo = prior[i] - eps;
        let hi = prior[i] + eps;
        if w[i] < lo {
            w[i] = lo;
        } else if w[i] > hi {
            w[i] = hi;
        }
    }
}

fn l2_delta(a: &FlatWeights, b: &FlatWeights) -> f64 {
    let mut s = 0.0;
    for i in 0..FLAT_DIM {
        let d = a[i] - b[i];
        s += d * d;
    }
    s.sqrt()
}

fn max_abs_delta(a: &FlatWeights, b: &FlatWeights) -> f64 {
    let mut m = 0.0_f64;
    for i in 0..FLAT_DIM {
        m = m.max((a[i] - b[i]).abs());
    }
    m
}

/// Pure guarded SGD step (no env I/O). Complexity \(O(d)\) with \(d=\)[`FLAT_DIM`].
pub fn guarded_sgd_step(
    w: &mut FlatWeights,
    prior: &FlatWeights,
    samples: &[PlasticCreditSample],
    eta: f64,
    lambda: f64,
    clip_eps: f64,
) -> (f64, f64, usize) {
    let before = *w;
    let n = samples.len().min(MAX_CREDIT_BUFFER);
    if n == 0 {
        return (0.0, 0.0, 0);
    }
    // Mini-batch mean gradient over capped buffer.
    let inv_n = 1.0 / n as f64;
    let mut grad = [0.0_f64; FLAT_DIM];
    for sample in samples.iter().take(n) {
        let base = ctx_index(sample.context) * FEATURE_DIM;
        for j in 0..FEATURE_DIM {
            grad[base + j] += sample.residual * sample.features[j] * inv_n;
        }
    }
    for i in 0..FLAT_DIM {
        let prior_pull = lambda * (w[i] - prior[i]);
        w[i] -= eta * (grad[i] + prior_pull);
    }
    project_box(w, prior, clip_eps);
    (
        l2_delta(w, &before),
        max_abs_delta(w, prior),
        n,
    )
}

fn bootstrap_state() -> PlasticState {
    let prior = offline_prior_flat();
    // Start plastic weights at prior; calibrated runtime table remains ontology's job.
    PlasticState {
        weights: prior,
        prior,
        updates_applied: 0,
    }
}

/// Attempt a guarded plastic update for `world_id`. Fail-closed on any gate miss.
pub fn attempt_guarded_update(
    world_id: &str,
    samples: &[PlasticCreditSample],
) -> GuardedUpdateResult {
    let load_enabled = sigma_weights_load_enabled();
    let load0_pin = !load_enabled;
    let plast_on = plasticity_enabled();
    let source = current_weight_source();
    let honesty = weight_source_honesty();
    let cal_ok = cal_gate_passes(&source);

    if load0_pin {
        return GuardedUpdateResult::refused(
            "load0_pin",
            honesty,
            true,
            plast_on,
            cal_ok,
        );
    }
    if !plast_on {
        return GuardedUpdateResult::refused(
            "plasticity_disabled",
            honesty,
            false,
            false,
            cal_ok,
        );
    }
    if !cal_ok {
        return GuardedUpdateResult::refused(
            "cal_gate_failed",
            honesty,
            false,
            true,
            false,
        );
    }
    if samples.is_empty() {
        return GuardedUpdateResult::refused(
            "no_credit_signal",
            honesty,
            false,
            true,
            true,
        );
    }

    let mut guard = plastic_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let state = guard
        .entry(world_id.to_string())
        .or_insert_with(bootstrap_state);
    let (delta_l2, max_abs, used) = guarded_sgd_step(
        &mut state.weights,
        &state.prior,
        samples,
        DEFAULT_ETA,
        DEFAULT_LAMBDA,
        DEFAULT_CLIP_EPS,
    );
    // Invariant: clip must hold after every admitted update.
    debug_assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    if max_abs > DEFAULT_CLIP_EPS + 1e-9 {
        // Fail closed rather than accept explosion (should be unreachable).
        return GuardedUpdateResult::refused(
            "clip_invariant_broken",
            honesty,
            false,
            true,
            true,
        );
    }
    state.updates_applied = state.updates_applied.saturating_add(1);
    GuardedUpdateResult {
        applied: true,
        reason: "applied",
        delta_l2,
        max_abs_delta: max_abs,
        clip_eps: DEFAULT_CLIP_EPS,
        eta: DEFAULT_ETA,
        lambda: DEFAULT_LAMBDA,
        samples_used: used,
        cal_passed: true,
        weight_source: honesty,
        load0_pin: false,
        plasticity_enabled: true,
        prior_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
    }
}

/// Build credit samples from retained hub score residuals (existing σ stack).
/// residual = score - confidence when both present; else empty (fail-closed).
pub fn credit_samples_from_hubs(hubs: &[Value]) -> Vec<PlasticCreditSample> {
    let mut out = Vec::new();
    for hub in hubs.iter().take(MAX_CREDIT_BUFFER) {
        let score = hub.get("score").and_then(|v| v.as_f64());
        let confidence = hub.get("confidence").and_then(|v| v.as_f64());
        let (Some(s), Some(c)) = (score, confidence) else {
            continue;
        };
        let residual = s - c;
        if residual.abs() < 1e-12 {
            continue;
        }
        // Path priors as a cheap feature stand-in when full locus features absent.
        let mut features = [0.0_f64; FEATURE_DIM];
        if let Some(props) = hub.get("properties") {
            if let Some(priors) = props.get("path_priors") {
                features[0] = priors.get("hot_path").and_then(|v| v.as_f64()).unwrap_or(0.0);
                features[1] = priors.get("security").and_then(|v| v.as_f64()).unwrap_or(0.0);
                features[2] = priors.get("heal").and_then(|v| v.as_f64()).unwrap_or(0.0);
            }
        }
        features[3] = s;
        features[4] = c;
        let ctx = match hub.get("context").and_then(|v| v.as_str()) {
            Some(s) => QuestContext::parse(Some(s)).unwrap_or(QuestContext::Explore),
            None => QuestContext::Explore,
        };
        out.push(PlasticCreditSample {
            residual,
            features,
            context: ctx,
        });
        if out.len() >= MAX_CREDIT_BUFFER {
            break;
        }
    }
    out
}

fn result_to_envelope(result: &GuardedUpdateResult, mode: &str) -> Value {
    json!({
        "ticket": TICKET,
        "epoch": EPOCH,
        "applied": result.applied,
        "reason": result.reason,
        "mode": mode,
        "load0_pin": result.load0_pin,
        "plasticity_enabled": result.plasticity_enabled,
        "cal_gate": {
            "passed": result.cal_passed,
            "weight_source": result.weight_source,
            "expected_hash": SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
        },
        "clip": {
            "kind": "box",
            "epsilon": result.clip_eps,
            "max_abs_delta": result.max_abs_delta,
            "within_c": result.max_abs_delta <= result.clip_eps + 1e-12,
        },
        "eta": result.eta,
        "lambda": result.lambda,
        "delta_l2": result.delta_l2,
        "samples_used": result.samples_used,
        "prior_hash": result.prior_hash,
        "maturity_fs_mutated": false,
        "edge_mutator": false,
        "mcp_tools_new": 0,
        "claim_bound": "guarded_session_overlay_not_silent_maturity_drift",
        "complexity": {
            "update": "O(d)",
            "d": FLAT_DIM,
            "history": "refused_unbounded",
            "max_credit_buffer": MAX_CREDIT_BUFFER,
        },
    })
}

/// Record plasticity honesty for a world turn (always emits; apply only if gated).
pub fn record_plasticity_turn(
    world_id: &str,
    mode: &str,
    hubs: &[Value],
) -> Value {
    let samples = credit_samples_from_hubs(hubs);
    let result = attempt_guarded_update(world_id, &samples);
    result_to_envelope(&result, mode)
}

/// Test helper: clear session overlays.
#[cfg(test)]
pub fn clear_plastic_registry_for_tests() {
    if let Ok(mut g) = plastic_registry().lock() {
        g.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    #[test]
    fn load0_pin_refuses_update() {
        let _g = test_lock();
        clear_plastic_registry_for_tests();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::set_var(ENV_PLASTICITY, "1");
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("test-load0", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "load0_pin");
        std::env::remove_var(ENV_PLASTICITY);
        std::env::remove_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn plasticity_disabled_by_default() {
        let _g = test_lock();
        clear_plastic_registry_for_tests();
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        crate::ontology::reset_weight_resolution_cache();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("test-off", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "plasticity_disabled");
        std::env::remove_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn clip_projection_bounds_weights() {
        let prior = offline_prior_flat();
        let mut w = prior;
        w[0] = prior[0] + 10.0;
        w[1] = prior[1] - 10.0;
        project_box(&mut w, &prior, DEFAULT_CLIP_EPS);
        assert!((w[0] - (prior[0] + DEFAULT_CLIP_EPS)).abs() < 1e-12);
        assert!((w[1] - (prior[1] - DEFAULT_CLIP_EPS)).abs() < 1e-12);
        assert!(max_abs_delta(&w, &prior) <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn guarded_step_stays_within_clip() {
        let prior = offline_prior_flat();
        let mut w = prior;
        let samples: Vec<PlasticCreditSample> = (0..8)
            .map(|i| PlasticCreditSample {
                residual: 2.0 + i as f64,
                features: [1.0; FEATURE_DIM],
                context: QuestContext::Explore,
            })
            .collect();
        let (_dl2, max_abs, used) =
            guarded_sgd_step(&mut w, &prior, &samples, 1.0, 0.0, DEFAULT_CLIP_EPS);
        assert_eq!(used, 8);
        assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn credit_buffer_caps_at_max() {
        let prior = offline_prior_flat();
        let mut w = prior;
        let samples: Vec<_> = (0..MAX_CREDIT_BUFFER + 40)
            .map(|_| PlasticCreditSample {
                residual: 0.2,
                features: [0.05; FEATURE_DIM],
                context: QuestContext::Heal,
            })
            .collect();
        let (_dl2, max_abs, used) =
            guarded_sgd_step(&mut w, &prior, &samples, DEFAULT_ETA, DEFAULT_LAMBDA, DEFAULT_CLIP_EPS);
        assert_eq!(used, MAX_CREDIT_BUFFER);
        assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn cal_gate_rejects_fixed_source() {
        assert!(!cal_gate_passes(&WeightSource::Fixed));
        assert!(cal_gate_passes(&WeightSource::Calibrated {
            content_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
        }));
        assert!(!cal_gate_passes(&WeightSource::Calibrated {
            content_hash: "deadbeef".into(),
        }));
    }

    #[test]
    fn envelope_marks_maturity_fs_not_mutated() {
        let _g = test_lock();
        clear_plastic_registry_for_tests();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::remove_var(ENV_PLASTICITY);
        crate::ontology::reset_weight_resolution_cache();
        let env = record_plasticity_turn("env-test", "land", &[]);
        assert_eq!(env["ticket"], TICKET);
        assert_eq!(env["applied"], false);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(env["edge_mutator"], false);
        assert_eq!(env["mcp_tools_new"], 0);
        assert_eq!(env["reason"], "load0_pin");
        std::env::remove_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD");
        crate::ontology::reset_weight_resolution_cache();
    }
}
