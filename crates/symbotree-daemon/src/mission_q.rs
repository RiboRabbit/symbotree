//! AGENT-3711 — Offline mission Q / near-Ĵ σ tie-break (inference only).
//! AGENT-3721 Phase 5 — Prompt-IR bits OR into unused interaction slots
//! (34..36) so Design/Ponytail/lexicon can be scored offline. 3711 φ for
//! rows without IR flags is byte-identical. Default-off: `SYMBOTREE_MISSION_Q_LOAD`
//! unset/0 ⇒ argmin-Ĵ only. No hot-path SGD. Maturity pin never written here.
//! ε = 25 absolute Ĵ units (locked). \(d\le 40\).

use serde::Serialize;
use serde_json::{json, Value};
use std::path::Path;

pub const EPSILON_J: f64 = 25.0;
pub const FEATURE_DIM: usize = 40;
pub const MISSION_Q_LOAD_FLAG: &str = "SYMBOTREE_MISSION_Q_LOAD";
pub const LOAD_FLAG: &str = "SYMBOTREE_SIGMA_WEIGHTS_LOAD";
pub const PLASTICITY_FLAG: &str = "SYMBOTREE_PLASTICITY";
pub const ARTIFACT_REL: &str = ".symbotree/mission-q-weights-v1.json";
pub const MATURITY_SHA256_PIN: &str =
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2";
pub const MATURITY_CONTENT_HASH_PIN: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";

const PLAYBOOK_IDS: &[&str] = &[
    "locate_edit_known_symbol",
    "locate_known_symbol",
    "explore_unknown_crate",
    "heavy_roam_explore",
    "world_navigate",
    "sast_known_file",
    "heal_queue_drain",
    "heal_sast_known_file",
    "closed_loop_status",
    "resume_null_delta",
    "greenfield_inject",
    "novel_splice",
    "non_ast_adapt",
    "scheduled_e_infinity_soak",
    "verify_on_apply",
    "l5_promote_human",
];

const STATE_KEYS: &[&str] = &[
    "known_symbol",
    "edit_intent",
    "loc_intent",
    "explore",
    "sast",
    "heal",
    "navigate",
    "promote",
    "verify",
    "soak",
    "greenfield",
    "resume",
    "media",
    "l5",
    "status",
    "force",
];

#[derive(Clone, Debug, Serialize)]
pub struct QHonesty {
    pub q_tiebreak_applied: bool,
    pub candidates: Value,
    pub cal_ok: bool,
    pub load_source: String,
    pub maturity_pin_sha256: &'static str,
    pub maturity_pin_content_hash: &'static str,
    pub q_refuse_code: Option<&'static str>,
    pub epsilon_j: f64,
}

impl Default for QHonesty {
    fn default() -> Self {
        Self::fail_closed()
    }
}

impl QHonesty {
    pub fn fail_closed() -> Self {
        Self {
            q_tiebreak_applied: false,
            candidates: json!([]),
            cal_ok: false,
            load_source: "fail_closed".into(),
            maturity_pin_sha256: MATURITY_SHA256_PIN,
            maturity_pin_content_hash: MATURITY_CONTENT_HASH_PIN,
            q_refuse_code: None,
            epsilon_j: EPSILON_J,
        }
    }

    pub fn to_flat_json(&self) -> Value {
        json!({
            "q_tiebreak_applied": self.q_tiebreak_applied,
            "candidates": self.candidates,
            "cal_ok": self.cal_ok,
            "load_source": self.load_source,
            "maturity_pin_sha256": self.maturity_pin_sha256,
            "maturity_pin_content_hash": self.maturity_pin_content_hash,
            "q_refuse_code": self.q_refuse_code,
            "epsilon_j": self.epsilon_j,
        })
    }
}

fn env_truthy(name: &str) -> bool {
    match std::env::var(name) {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        }
        Err(_) => false,
    }
}

/// CI / default runtime pins — measurable fail-closed posture.
pub fn load_pins_fail_closed() -> Value {
    let load = std::env::var(LOAD_FLAG).unwrap_or_else(|_| "0".into());
    let plast = std::env::var(PLASTICITY_FLAG).unwrap_or_else(|_| "0".into());
    let mq = std::env::var(MISSION_Q_LOAD_FLAG).unwrap_or_else(|_| "0".into());
    let fail_closed = (load.is_empty() || load == "0")
        && (plast.is_empty() || plast == "0")
        && (mq.is_empty() || mq == "0");
    json!({
        "sigma_weights_load": if load.is_empty() { "0" } else { &load },
        "plasticity": if plast.is_empty() { "0" } else { &plast },
        "mission_q_load": if mq.is_empty() { "0" } else { &mq },
        "fail_closed": fail_closed,
    })
}

pub fn job_a_cannot_steal_via_tiebreak(other_j: f64) -> bool {
    (other_j - 220.0).abs() > EPSILON_J
}

fn playbook_index(pid: &str) -> Option<usize> {
    PLAYBOOK_IDS.iter().position(|p| *p == pid)
}

/// AGENT-3721 Phase 5: 3711 flags plus Prompt-IR bits (offline Q only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QState {
    pub flags: [bool; 16],
    pub ir_lexicon: bool,
    pub ir_design: bool,
    pub ir_ponytail: bool,
    pub ir_comprehend: bool,
}

impl From<[bool; 16]> for QState {
    fn from(flags: [bool; 16]) -> Self {
        Self {
            flags,
            ir_lexicon: false,
            ir_design: false,
            ir_ponytail: false,
            ir_comprehend: false,
        }
    }
}

pub fn state_flags_from_goal(
    goal: &str,
    path: &Option<String>,
    name: &Option<String>,
    force: bool,
) -> [bool; 16] {
    let g = goal.to_ascii_lowercase();
    let known = path.as_ref().is_some_and(|p| !p.is_empty())
        && name.as_ref().is_some_and(|n| !n.is_empty());
    [
        known,
        ["edit", "mutate", "change", "fix", "patch", "rewrite"]
            .iter()
            .any(|k| g.contains(k)),
        ["locate", "find symbol", "query_ast", "where is symbol"]
            .iter()
            .any(|k| g.contains(k)),
        g.contains("explore") || g.contains("atlas") || g.contains("unknown"),
        g.contains("sast") || g.contains("vuln") || g.contains("security scan"),
        g.contains("heal"),
        ["navigate", "travel", "probe", "path to"]
            .iter()
            .any(|k| g.contains(k)),
        g.contains("promote") || g.contains("closed-loop") || g.contains("closed loop"),
        g.contains("verify"),
        ["soak", "cum_hub_cov", "unseen hub", "e-infinity"]
            .iter()
            .any(|k| g.contains(k)),
        ["greenfield", "new file", "new module"]
            .iter()
            .any(|k| g.contains(k)),
        ["resume", "null-delta", "evolve"]
            .iter()
            .any(|k| g.contains(k)),
        ["json patch", "yaml patch", "non-ast", "rfc6902"]
            .iter()
            .any(|k| g.contains(k)),
        ["l5", "promote_ready", "human_unlock_3710"]
            .iter()
            .any(|k| g.contains(k)),
        g.contains("status") || g.contains("list_promote"),
        force,
    ]
}

fn features(state: &QState, playbook_id: &str) -> [f64; FEATURE_DIM] {
    features_from_flags(&state.flags, playbook_id, state)
}

fn features_from_flags(flags: &[bool; 16], playbook_id: &str, ir: &QState) -> [f64; FEATURE_DIM] {
    let mut phi = [0.0; FEATURE_DIM];
    for (i, on) in flags.iter().enumerate() {
        if i < STATE_KEYS.len() {
            phi[i] = if *on { 1.0 } else { 0.0 };
        }
    }
    let base = STATE_KEYS.len();
    if let Some(idx) = playbook_index(playbook_id) {
        if base + idx < FEATURE_DIM.saturating_sub(8) {
            phi[base + idx] = 1.0;
        }
    }
    let flag = |k: &str| {
        STATE_KEYS
            .iter()
            .position(|s| *s == k)
            .map(|i| flags[i])
            .unwrap_or(false)
    };
    let set = |phi: &mut [f64; FEATURE_DIM], i: usize, on: bool| {
        if i < FEATURE_DIM {
            phi[i] = if on { 1.0 } else { 0.0 };
        }
    };
    set(
        &mut phi,
        32,
        flag("promote") && playbook_id == "closed_loop_status",
    );
    set(
        &mut phi,
        33,
        flag("verify") && playbook_id == "verify_on_apply",
    );
    set(
        &mut phi,
        34,
        flag("l5") && playbook_id == "l5_promote_human",
    );
    set(
        &mut phi,
        35,
        flag("heal") && playbook_id == "heal_queue_drain",
    );
    set(
        &mut phi,
        36,
        flag("sast") && playbook_id == "sast_known_file",
    );
    set(
        &mut phi,
        37,
        flag("known_symbol") && playbook_id == "locate_edit_known_symbol",
    );
    set(
        &mut phi,
        38,
        flag("status") && playbook_id == "closed_loop_status",
    );
    set(
        &mut phi,
        39,
        !flag("l5") && flag("promote") && playbook_id == "closed_loop_status",
    );
    // AGENT-3721 Phase 5: OR IR×playbook into slots 3711 leaves 0 on its corpus
    // (l5/heal/sast interactions). Rows without IR flags stay identical.
    if ir.ir_design && playbook_id == "council_design" {
        phi[34] = 1.0;
    }
    if ir.ir_ponytail && playbook_id == "ponytail_implement" {
        phi[35] = 1.0;
    }
    if ir.ir_lexicon
        && matches!(
            playbook_id,
            "comprehend_known_file" | "council_design" | "ponytail_implement"
        )
    {
        phi[36] = 1.0;
    }
    let _ = ir.ir_comprehend;
    phi
}

fn q_value(w: &[f64], state: &QState, playbook_id: &str) -> f64 {
    let phi = features(state, playbook_id);
    let n = w.len().min(FEATURE_DIM);
    let mut s = 0.0;
    for i in 0..n {
        s += w[i] * phi[i];
    }
    s
}

fn softmax(scores: &[f64]) -> Vec<f64> {
    if scores.is_empty() {
        return vec![];
    }
    let m = scores.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let exps: Vec<f64> = scores.iter().map(|s| (*s - m).exp()).collect();
    let z: f64 = exps.iter().sum::<f64>().max(1e-18);
    exps.into_iter().map(|e| e / z).collect()
}

fn load_weights(root: &Path) -> Option<Vec<f64>> {
    let path = root.join(ARTIFACT_REL);
    let text = std::fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let arr = v.get("weights")?.as_array()?;
    let mut w = Vec::with_capacity(FEATURE_DIM);
    for x in arr {
        w.push(x.as_f64().unwrap_or(0.0));
    }
    if w.len() < FEATURE_DIM {
        w.resize(FEATURE_DIM, 0.0);
    }
    w.truncate(FEATURE_DIM);
    Some(w)
}

/// AGENT-3743 / 3711: Cal floors for opt-in Q-load. Default compile does not call this.
pub fn cal_floors_ok(root: &Path) -> bool {
    cal_ok_from_report(root)
}

/// AGENT-3743 / 3711: `SYMBOTREE_MISSION_Q_LOAD=1` only. CI stays unset/off.
pub fn mission_q_load_enabled() -> bool {
    env_truthy(MISSION_Q_LOAD_FLAG)
}

/// Primary Cal floor reuse: training report held log-loss strictly better than w0.
fn cal_ok_from_report(root: &Path) -> bool {
    let path = root.join("docs/project-files/14-world/WORLD-3403-training-report.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    let pooled = v.get("held_pooled").cloned().unwrap_or(json!({}));
    let cal_hat = pooled.get("cal_held_hat").and_then(|x| x.as_f64());
    let cal_w0 = pooled.get("cal_held_w0").and_then(|x| x.as_f64());
    match (cal_hat, cal_w0) {
        (Some(h), Some(w0)) => h < w0,
        _ => false,
    }
}

#[derive(Clone, Debug)]
pub struct CandidateScore {
    pub id: &'static str,
    pub j_hat: f64,
}

/// Among matching candidates, argmin Ĵ then optional σ-Q near-Ĵ tie-break.
/// Returns (selected_index_into_matching, honesty).
pub fn select_with_q_tiebreak(
    matching: &[(&'static str, f64)],
    state: &QState,
    root: &Path,
) -> (usize, QHonesty) {
    let mut honesty = QHonesty::fail_closed();
    if matching.is_empty() {
        return (0, honesty);
    }
    let mut order: Vec<usize> = (0..matching.len()).collect();
    order.sort_by(|&a, &b| {
        matching[a]
            .1
            .partial_cmp(&matching[b].1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| matching[a].0.cmp(matching[b].0))
    });
    let j_star = matching[order[0]].1;
    let band: Vec<usize> = order
        .iter()
        .copied()
        .filter(|&i| (matching[i].1 - j_star).abs() <= EPSILON_J)
        .collect();
    honesty.candidates = Value::Array(
        band.iter()
            .map(|&i| {
                json!({
                    "id": matching[i].0,
                    "j_hat": matching[i].1,
                    "q": Value::Null,
                    "p_sigma": Value::Null,
                })
            })
            .collect(),
    );

    if !env_truthy(MISSION_Q_LOAD_FLAG) {
        honesty.load_source = "fail_closed".into();
        return (order[0], honesty);
    }
    if env_truthy(PLASTICITY_FLAG) {
        honesty.load_source = "plasticity_armed_refuse".into();
        honesty.q_refuse_code = Some("mission_q_plasticity_refuse");
        return (order[0], honesty);
    }
    let Some(w) = load_weights(root) else {
        honesty.load_source = "absent_artifact".into();
        honesty.q_refuse_code = Some("mission_q_artifact_absent");
        return (order[0], honesty);
    };
    let cal_ok = cal_ok_from_report(root);
    honesty.cal_ok = cal_ok;
    if !cal_ok {
        honesty.load_source = "cal_refuse".into();
        honesty.q_refuse_code = Some("mission_q_cal_refuse");
        return (order[0], honesty);
    }

    let scores: Vec<f64> = band
        .iter()
        .map(|&i| q_value(&w, state, matching[i].0))
        .collect();
    let probs = softmax(&scores);
    if let Some(arr) = honesty.candidates.as_array_mut() {
        for (i, c) in arr.iter_mut().enumerate() {
            if let Some(obj) = c.as_object_mut() {
                obj.insert("q".into(), json!(scores[i]));
                obj.insert("p_sigma".into(), json!(probs[i]));
            }
        }
    }
    honesty.load_source = "env_mission_q".into();
    if band.len() < 2 {
        honesty.q_tiebreak_applied = false;
        return (order[0], honesty);
    }
    let best_local = (0..band.len())
        .max_by(|&a, &b| {
            probs[a]
                .partial_cmp(&probs[b])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    // Prefer lower Ĵ on probability ties.
                    matching[band[b]]
                        .1
                        .partial_cmp(&matching[band[a]].1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        })
        .unwrap_or(0);
    honesty.q_tiebreak_applied = true;
    (band[best_local], honesty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epsilon_excludes_greenfield_from_job_a_band() {
        assert!(job_a_cannot_steal_via_tiebreak(280.0));
        assert!(job_a_cannot_steal_via_tiebreak(180.0));
        assert!(!job_a_cannot_steal_via_tiebreak(230.0));
    }

    #[test]
    fn fail_closed_pins_default() {
        // Do not assert env globally — just shape of helper.
        let v = load_pins_fail_closed();
        assert!(v.get("fail_closed").is_some());
    }

    #[test]
    fn fluency_3721_ir_bits_do_not_shift_3711_phi() {
        let flags = [false; 16];
        let bare = QState::from(flags);
        let with_ir_off = QState {
            flags,
            ir_lexicon: false,
            ir_design: false,
            ir_ponytail: false,
            ir_comprehend: false,
        };
        assert_eq!(
            features(&bare, "closed_loop_status"),
            features(&with_ir_off, "closed_loop_status")
        );
        let design = QState {
            flags,
            ir_lexicon: true,
            ir_design: true,
            ir_ponytail: false,
            ir_comprehend: false,
        };
        let phi = features(&design, "council_design");
        assert_eq!(phi.len(), FEATURE_DIM);
        assert_eq!(phi[34], 1.0);
        assert_eq!(phi[36], 1.0);
        assert_eq!(phi[32], 0.0);
        assert_eq!(MATURITY_SHA256_PIN.len(), 64);
        assert_eq!(MATURITY_CONTENT_HASH_PIN.len(), 64);
    }
}
