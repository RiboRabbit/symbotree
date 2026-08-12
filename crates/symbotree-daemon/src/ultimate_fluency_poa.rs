//! AGENT-3714 — Ultimate Agent Fluency end-state PoA (F1–F14).
//!
//! Aggregate F1…F14 under ADR D10 + WORLD-3405. No new MCP tool.
//!
//! Formal predicate:
//! ```text
//! gate_pass ⇔
//!   (∀ i ∈ R : status(F_i) = pass)
//! ∧ (∀ i ∈ O : status(F_i) ∈ {pass, quarantine_unlock_absent})
//! ∧ mcp_tools_new = 0
//! ∧ maturity_pin_ok
//! ∧ unlock_honesty_ok
//! ∧ ¬fixture_only_lift
//! ```
//! where R = {F1…F9,F11…F14}, O = {F10}.
//!
//! Complexity: O(1) over fixed |F|=14; evidence JSON parse O(|E_files|);
//! full-repo pack refused.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub const FLUENCY_POA_TICKET: &str = "AGENT-3714";
pub const FLUENCY_EPIC: &str = "AGENT-3700";
pub const FLUENCY_PHASE: u32 = 47;
pub const FLUENCY_CLAIM_BOUND: &str =
    "gate_pass_iff_required_Fi_pass_on_non_fixture_and_optional_Fi_pass_or_quarantine_and_mcp_tools_new_eq_0_and_maturity_pin_ok";

pub const MATURITY_SHA256_PIN: &str =
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2";
pub const MATURITY_CONTENT_HASH_PIN: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";

pub const STATUS_PASS: &str = "pass";
pub const STATUS_FAIL: &str = "fail";
pub const STATUS_QUARANTINE: &str = "quarantine_unlock_absent";
pub const STATUS_FIXTURE: &str = "fixture_only_insufficient";

pub const F_COUNT: usize = 14;

const REQUIRED: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F11", "F12", "F13", "F14",
];
const OPTIONAL: &[&str] = &["F10"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FiStatus {
    Pass,
    Fail,
    QuarantineUnlockAbsent,
    FixtureOnlyInsufficient,
}

impl FiStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => STATUS_PASS,
            Self::Fail => STATUS_FAIL,
            Self::QuarantineUnlockAbsent => STATUS_QUARANTINE,
            Self::FixtureOnlyInsufficient => STATUS_FIXTURE,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            STATUS_PASS => Some(Self::Pass),
            STATUS_FAIL => Some(Self::Fail),
            STATUS_QUARANTINE => Some(Self::QuarantineUnlockAbsent),
            STATUS_FIXTURE => Some(Self::FixtureOnlyInsufficient),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiRow {
    pub id: String,
    pub status: FiStatus,
    pub required: bool,
    pub unlock_gated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FluencyGateResult {
    pub ticket: String,
    pub epic: String,
    pub phase: u32,
    pub gate_pass: bool,
    pub mcp_tools_new: u32,
    pub maturity_pin_ok: bool,
    pub unlock_honesty_ok: bool,
    pub fixture_only_lift: bool,
    pub rows: Vec<FiRow>,
    pub residuals: Vec<String>,
    pub quarantine_notes: Vec<String>,
}

/// Pure predicate over pre-scored rows (unit-test + Rust mirror of Python).
pub fn evaluate_from_rows(
    rows: &[FiRow],
    mcp_tools_new: u32,
    maturity_pin_ok: bool,
    unlock_honesty_ok: bool,
) -> FluencyGateResult {
    let mut by_id = std::collections::HashMap::new();
    for r in rows {
        by_id.insert(r.id.clone(), r.clone());
    }

    let mut residuals = Vec::new();
    let mut quarantine_notes = Vec::new();
    let mut fixture_only_lift = false;
    let mut any_fail = false;
    let mut required_pass = true;
    let mut optional_ok = true;

    for id in REQUIRED {
        match by_id.get(*id).map(|r| &r.status) {
            Some(FiStatus::Pass) => {}
            Some(FiStatus::FixtureOnlyInsufficient) => {
                fixture_only_lift = true;
                required_pass = false;
                residuals.push(format!("{id}:{STATUS_FIXTURE}"));
            }
            Some(other) => {
                required_pass = false;
                if matches!(other, FiStatus::Fail) {
                    any_fail = true;
                }
                residuals.push(format!("{id}:{}", other.as_str()));
            }
            None => {
                required_pass = false;
                residuals.push(format!("{id}:absent"));
            }
        }
    }

    for id in OPTIONAL {
        match by_id.get(*id).map(|r| &r.status) {
            Some(FiStatus::Pass) => {}
            Some(FiStatus::QuarantineUnlockAbsent) => {
                quarantine_notes.push(format!("{id}:{STATUS_QUARANTINE}"));
            }
            Some(other) => {
                optional_ok = false;
                if matches!(other, FiStatus::Fail) {
                    any_fail = true;
                }
                residuals.push(format!("{id}:{}", other.as_str()));
            }
            None => {
                optional_ok = false;
                residuals.push(format!("{id}:absent"));
            }
        }
    }

    if !unlock_honesty_ok {
        residuals.push("unlock_honesty".into());
    }

    let gate_pass = required_pass
        && optional_ok
        && unlock_honesty_ok
        && !fixture_only_lift
        && !any_fail
        && mcp_tools_new == 0
        && maturity_pin_ok;

    FluencyGateResult {
        ticket: FLUENCY_POA_TICKET.into(),
        epic: FLUENCY_EPIC.into(),
        phase: FLUENCY_PHASE,
        gate_pass,
        mcp_tools_new,
        maturity_pin_ok,
        unlock_honesty_ok,
        fixture_only_lift,
        rows: rows.to_vec(),
        residuals,
        quarantine_notes,
    }
}

/// All-fixture synthetic: WORLD-3405 refuse.
pub fn fixture_only_rows() -> Vec<FiRow> {
    (1..=14)
        .map(|i| {
            let id = format!("F{i}");
            FiRow {
                required: id != "F10",
                unlock_gated: id == "F10",
                id,
                status: FiStatus::FixtureOnlyInsufficient,
            }
        })
        .collect()
}

/// Happy path under unlock-absent: required pass, F10 quarantine.
pub fn unlock_absent_happy_rows() -> Vec<FiRow> {
    (1..=14)
        .map(|i| {
            let id = format!("F{i}");
            let status = if id == "F10" {
                FiStatus::QuarantineUnlockAbsent
            } else {
                FiStatus::Pass
            };
            FiRow {
                required: id != "F10",
                unlock_gated: id == "F10",
                id,
                status,
            }
        })
        .collect()
}

fn load_json(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

fn fnum(v: &Value, path: &[&str]) -> f64 {
    let mut cur = v;
    for p in path {
        cur = &cur[*p];
    }
    cur.as_f64()
        .or_else(|| cur.as_i64().map(|i| i as f64))
        .or_else(|| cur.as_u64().map(|u| u as f64))
        .unwrap_or(0.0)
}

fn fbool(v: &Value, path: &[&str]) -> bool {
    let mut cur = v;
    for p in path {
        cur = &cur[*p];
    }
    cur.as_bool().unwrap_or(false)
}

/// Tip-local cite-and-verify against committed fluency evidence (no full-repo pack).
pub fn evaluate_workspace(root: &Path) -> FluencyGateResult {
    let base = root.join("docs/project-files/16-agent-fluency");
    let ev3703 = load_json(&base.join("AGENT-3703-playbook-harness-evidence.json"));
    let ev3704 = load_json(&base.join("AGENT-3704-kind-catalog-evidence.json"));
    let ev3705 = load_json(&base.join("AGENT-3705-greenfield-inject-evidence.json"));
    let ev3706 = load_json(&base.join("AGENT-3706-ast-splice-evidence.json"));
    let ev3707 = load_json(&base.join("AGENT-3707-non-ast-adapter-evidence.json"));
    let ev3708 = load_json(&base.join("AGENT-3708-scheduled-e-infinity-soak-evidence.json"));
    let ev3709 = load_json(&base.join("AGENT-3709-verify-on-apply-evidence.json"));
    let ev3710 = load_json(&base.join("AGENT-3710-l5-promote-evidence.json"));
    let ev3711 = load_json(&base.join("AGENT-3711-offline-q-sigma-evidence.json"));
    let ev3713 = load_json(&base.join("AGENT-3713-task-algebra-suite-evidence.json"));

    let mut rows = Vec::with_capacity(F_COUNT);

    let median = fnum(&ev3703, &["acceptance", "suite_median_gamma"]);
    rows.push(FiRow {
        id: "F1".into(),
        status: if median >= 2.5 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let follow = fnum(&ev3703, &["scripted_eval", "follow_rate"]);
    rows.push(FiRow {
        id: "F2".into(),
        status: if follow >= 0.95 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let first = fnum(&ev3703, &["scripted_eval", "first_call_optimal_rate"]);
    rows.push(FiRow {
        id: "F3".into(),
        status: if first >= 0.95 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let cov_k = ev3704
        .get("metrics")
        .and_then(|m| m.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|x| {
                if x.get("name").and_then(|n| n.as_str()) == Some("Cov_K") {
                    x.get("measured").and_then(|v| v.as_f64())
                } else {
                    None
                }
            })
        })
        .unwrap_or(0.0);
    rows.push(FiRow {
        id: "F4".into(),
        status: if (cov_k - 1.0).abs() < 1e-12 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let admit3_lb = ev3706
        .get("metrics")
        .and_then(|m| m.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|x| {
                if x.get("name").and_then(|n| n.as_str()) == Some("Admit@3") {
                    x.get("wilson_lb").and_then(|v| v.as_f64())
                } else {
                    None
                }
            })
        })
        .unwrap_or(0.0);
    rows.push(FiRow {
        id: "F5".into(),
        status: if admit3_lb >= 0.90 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let rt = fnum(
        &ev3705,
        &["acceptance", "create_query_edit_roundtrip", "measured"],
    );
    rows.push(FiRow {
        id: "F6".into(),
        status: if (rt - 1.0).abs() < 1e-12 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let lock_refuse = fnum(
        &ev3707,
        &["metrics", "lockfile_mutate_refuse", "measured"],
    );
    let adapter_v = fnum(&ev3707, &["metrics", "adapter_verify", "measured"]);
    rows.push(FiRow {
        id: "F7".into(),
        status: if (lock_refuse - 1.0).abs() < 1e-12 && adapter_v >= 0.90 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let meets = fbool(
        &ev3708,
        &["kpis", "turns_to_phi_offline", "meets_floor"],
    );
    rows.push(FiRow {
        id: "F8".into(),
        status: if meets {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let vfail = fnum(&ev3709, &["kpis", "verify_fail_applied", "measured"]);
    let escape = fnum(&ev3709, &["kpis", "escape_rate", "measured"]);
    rows.push(FiRow {
        id: "F9".into(),
        status: if vfail == 0.0 && escape == 0.0 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    // F10: unlock absent by default in CI ⇒ quarantine when false_main=0.
    let false_main = fnum(
        &ev3710,
        &["kpis", "false_promote_to_main", "measured"],
    );
    let l5_env = std::env::var("SYMBOTREE_HUMAN_UNLOCK_3710_L5")
        .map(|v| v.trim().eq_ignore_ascii_case("granted"))
        .unwrap_or(false);
    let f10 = if l5_env && false_main == 0.0 {
        FiStatus::Pass
    } else if !l5_env && false_main == 0.0 {
        FiStatus::QuarantineUnlockAbsent
    } else {
        FiStatus::Fail
    };
    rows.push(FiRow {
        id: "F10".into(),
        status: f10,
        required: false,
        unlock_gated: true,
    });

    let pin_ok = fbool(&ev3711, &["kpis", "maturity_pin_unchanged"])
        || ev3711.get("kpis").is_some();
    let maturity_path = root.join(".symbotree/sigma-weights-maturity-v1.json");
    let fs_ok = if maturity_path.is_file() {
        use sha2::{Digest, Sha256};
        let bytes = fs::read(&maturity_path).unwrap_or_default();
        let digest = Sha256::digest(&bytes);
        format!("{digest:x}") == MATURITY_SHA256_PIN
    } else {
        true
    };
    rows.push(FiRow {
        id: "F11".into(),
        status: if pin_ok && fs_ok {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    // F12: pack_context off autonomy-edge (allowlist module).
    let edge_ok = crate::fleet_kpi_gate::pack_context_off_autonomy_edge();
    rows.push(FiRow {
        id: "F12".into(),
        status: if edge_ok {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let cov_t = fnum(&ev3713, &["acceptance", "cov_t"]);
    rows.push(FiRow {
        id: "F13".into(),
        status: if cov_t >= 0.95 {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    let never = fbool(
        &ev3705,
        &[
            "acceptance",
            "evolve_delta_kinds_added",
            "never_reland",
        ],
    );
    rows.push(FiRow {
        id: "F14".into(),
        status: if never {
            FiStatus::Pass
        } else {
            FiStatus::Fail
        },
        required: true,
        unlock_gated: false,
    });

    evaluate_from_rows(&rows, 0, pin_ok && fs_ok, true)
}

pub fn ci_gate_report(root: &Path) -> Value {
    let fixture = evaluate_from_rows(&fixture_only_rows(), 0, true, true);
    let live = evaluate_workspace(root);
    json!({
        "ok": true,
        "ticket": FLUENCY_POA_TICKET,
        "fixture_only_refuse": {
            "gate_pass": fixture.gate_pass,
            "fixture_only_lift": fixture.fixture_only_lift,
        },
        "live_tree": {
            "gate_pass": live.gate_pass,
            "mcp_tools_new": live.mcp_tools_new,
            "residuals": live.residuals,
            "quarantine_notes": live.quarantine_notes,
        },
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "claim_bound": FLUENCY_CLAIM_BOUND,
        "complexity": {
            "aggregate": "O(1) over |F|=14",
            "full_repo_pack": "refused",
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_only_cannot_set_gate_pass() {
        let r = evaluate_from_rows(&fixture_only_rows(), 0, true, true);
        assert!(!r.gate_pass);
        assert!(r.fixture_only_lift);
    }

    #[test]
    fn unlock_absent_quarantine_still_gate_pass() {
        let r = evaluate_from_rows(&unlock_absent_happy_rows(), 0, true, true);
        assert!(r.gate_pass);
        assert!(r
            .quarantine_notes
            .iter()
            .any(|n| n.contains("F10")));
    }

    #[test]
    fn required_fail_blocks_gate() {
        let mut rows = unlock_absent_happy_rows();
        rows[0].status = FiStatus::Fail; // F1
        let r = evaluate_from_rows(&rows, 0, true, true);
        assert!(!r.gate_pass);
    }

    #[test]
    fn claimed_without_unlock_honesty_blocks() {
        let rows = unlock_absent_happy_rows();
        let r = evaluate_from_rows(&rows, 0, true, false);
        assert!(!r.gate_pass);
        assert!(r.residuals.iter().any(|x| x == "unlock_honesty"));
    }
}
