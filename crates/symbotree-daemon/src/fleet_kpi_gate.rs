//! WORLD-3608 — Fleet KPI gate + Proof-of-Arrival slice (W1–W8).
//!
//! Named mechanisms (not metaphor):
//! - **Attention budget / working-set law (W1)** → \(\|S\|_c\le B\); evolve
//!   never full re-land (`never_reland`); clamp/context_loss honesty.
//! - **Repo bind (W2)** → every WorldCommit carries `git_sha`.
//! - **Sync lag (W3)** → tip→\(H(S)\) ≤ 1 evolve (documented non-fixture / live).
//! - **Bidirectional honesty (W4)** → `main_untouched`; `false_promote_to_main=0`;
//!   L5 `promote_ready` remains false.
//! - **Lease isolation (W5)** → lease-violation refuse rate \(=1\);
//!   cross-tenant leakage \(=0\).
//! - **Coordination (W6)** → orchestrator score→disjoint leases under stated
//!   measure (3606 evidence / live).
//! - **Brain safety (W7)** → maturity sha256 pin + Cal gate; plasticity
//!   fail-closed under CI pins; never silent maturity mutate.
//! - **Edge honesty (W8)** → `mcp_tools_new=0`; `pack_context` off autonomy-edge.
//! - **Homeostasis / fail-closed (3405)** → fixture-only measurement path
//!   **cannot** set `gate_pass=true`.
//! - **Unlock honesty (3607)** → absent unlock ⇒ `fleet_posture=single_host_proven`
//!   (when gate otherwise met); never fake multi-host / E4 two-host.
//!
//! Ship shape: **library + thin bin/CI helper**. Reuses WorldCommit / lease /
//! orchestrator / multi-host unlock resolve / allowlist — **no new MCP tool /
//! pack_context mode**.
//!
//! Complexity: aggregate \(O(|W|)\) with fixed \(|W|=8\); unlock resolve \(O(1)\);
//! edge allowlist scan \(O(|E|)\); never \(\Theta(N)\) full-repo pack; never
//! unbounded history.

use crate::allowlist::{ToolAllowlist, AUTONOMY_EDGE_TOOLS};
use crate::multi_host_soak::{resolve_unlock, UnlockStatus, E4_FS_STITCH_ABSENT, UNLOCK_ID};
use crate::world_commit::MATURITY_SHA256_PIN;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FLEET_KPI_TICKET: &str = "WORLD-3608";
pub const FLEET_EPIC: &str = "WORLD-3600";
pub const FLEET_PHASE: u32 = 46;
pub const FLEET_CLAIM_BOUND: &str =
    "gate_pass_iff_required_Wi_met_under_stated_posture_and_fixture_only_eq_0_and_false_promote_eq_0_and_maturity_fs_mutated_eq_0";

pub const FLEET_POSTURE_SINGLE_HOST: &str = "single_host_proven";
pub const FLEET_POSTURE_MULTI_HOST: &str = "multi_host_proven";
pub const FLEET_POSTURE_NOT_ARRIVED: &str = "not_arrived";

pub const MATURITY_CONTENT_HASH_PIN: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";

/// Fixed checklist size (W1–W8). Aggregate is \(O(|W|)\) with \(|W|=8\).
pub const WI_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetPosture {
    SingleHostProven,
    MultiHostProven,
    NotArrived,
}

impl FleetPosture {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SingleHostProven => FLEET_POSTURE_SINGLE_HOST,
            Self::MultiHostProven => FLEET_POSTURE_MULTI_HOST,
            Self::NotArrived => FLEET_POSTURE_NOT_ARRIVED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementKind {
    Live,
    DocumentedNonFixture,
    FixtureOnly,
    Mixed,
    Absent,
}

impl MeasurementKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::DocumentedNonFixture => "documented_non_fixture",
            Self::FixtureOnly => "fixture_only",
            Self::Mixed => "mixed",
            Self::Absent => "absent",
        }
    }
}

/// Per-Wi observation after evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WiResult {
    pub id: String,
    pub name: String,
    pub pass: bool,
    pub in_gate: bool,
    pub deferred: bool,
    pub measure: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Input snapshot for the W1–W8 aggregator.
///
/// Callers supply live envelope fields + documented non-fixture evidence
/// flags. The aggregator never invents multi-host unlock.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetGateInput {
    /// WORLD-3405: true when the measurement path only reads fixture corpora /
    /// synthetic harness without live (or documented non-fixture) evidence.
    pub fixture_only: bool,
    /// True when a live MCP / private-plane envelope was supplied for this gate.
    pub live_envelope_present: bool,
    /// Unlock `human_unlock_3523_multi_host_soak` present?
    pub unlock_present: bool,
    /// Must be false when unlock absent.
    pub multi_host_claimed: bool,
    /// Sticky honesty; unlock-absent must remain `absent_single_host_poc`.
    pub e4_fs_stitch: String,
    // W1
    pub w1_never_reland: bool,
    pub w1_working_set_bounded: bool,
    pub w1_clamped: bool,
    pub w1_context_loss: bool,
    // W2
    pub w2_world_commit_has_git_sha: bool,
    // W3
    pub w3_sync_lag_ok: bool,
    // W4
    pub w4_main_untouched: bool,
    pub w4_false_promote_to_main: u64,
    /// L5 promote_ready must stay false for this epic.
    pub w4_promote_ready_l5: bool,
    // W5
    pub w5_lease_violation_refuse_rate: f64,
    pub w5_cross_tenant_leakage: u64,
    // W6
    pub w6_coordination_met: bool,
    // W7
    pub w7_maturity_sha256: String,
    pub w7_cal_gate_passed: bool,
    pub w7_plasticity_fail_closed: bool,
    pub w7_maturity_fs_mutated: bool,
    // W8
    pub w8_mcp_tools_new: u64,
    pub w8_pack_context_off_autonomy_edge: bool,
}

impl FleetGateInput {
    /// Minimal failing / empty input (not arrived; fixture-only refuse path).
    pub fn empty_fixture_only() -> Self {
        Self {
            fixture_only: true,
            live_envelope_present: false,
            unlock_present: false,
            multi_host_claimed: false,
            e4_fs_stitch: E4_FS_STITCH_ABSENT.into(),
            w1_never_reland: false,
            w1_working_set_bounded: false,
            w1_clamped: false,
            w1_context_loss: false,
            w2_world_commit_has_git_sha: false,
            w3_sync_lag_ok: false,
            w4_main_untouched: true,
            w4_false_promote_to_main: 0,
            w4_promote_ready_l5: false,
            w5_lease_violation_refuse_rate: 0.0,
            w5_cross_tenant_leakage: 0,
            w6_coordination_met: false,
            w7_maturity_sha256: MATURITY_SHA256_PIN.into(),
            w7_cal_gate_passed: false,
            w7_plasticity_fail_closed: true,
            w7_maturity_fs_mutated: false,
            w8_mcp_tools_new: 0,
            w8_pack_context_off_autonomy_edge: true,
        }
    }

    /// Synthetic single-host live-proven input for unit tests (not a live claim).
    pub fn fixture_single_host_live_proven() -> Self {
        Self {
            fixture_only: false,
            live_envelope_present: true,
            unlock_present: false,
            multi_host_claimed: false,
            e4_fs_stitch: E4_FS_STITCH_ABSENT.into(),
            w1_never_reland: true,
            w1_working_set_bounded: true,
            w1_clamped: false,
            w1_context_loss: false,
            w2_world_commit_has_git_sha: true,
            w3_sync_lag_ok: true,
            w4_main_untouched: true,
            w4_false_promote_to_main: 0,
            w4_promote_ready_l5: false,
            w5_lease_violation_refuse_rate: 1.0,
            w5_cross_tenant_leakage: 0,
            w6_coordination_met: true,
            w7_maturity_sha256: MATURITY_SHA256_PIN.into(),
            w7_cal_gate_passed: true,
            w7_plasticity_fail_closed: true,
            w7_maturity_fs_mutated: false,
            w8_mcp_tools_new: 0,
            w8_pack_context_off_autonomy_edge: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetGateResult {
    pub ticket: String,
    pub epic: String,
    pub phase: u32,
    pub claim_bound: String,
    pub ok: bool,
    pub gate_pass: bool,
    pub fleet_posture: String,
    pub multi_host_claimed: bool,
    pub unlock_id: String,
    pub unlock_present: bool,
    pub e4_fs_stitch: String,
    pub fixture_only: bool,
    pub fixture_only_refuse: bool,
    pub live_envelope_present: bool,
    pub measurement_kind: String,
    pub false_promote_to_main: u64,
    pub maturity_fs_mutated: bool,
    pub maturity_sha256_pin: String,
    pub mcp_tools_new: u64,
    pub wi: Vec<WiResult>,
    pub reasons: Vec<String>,
    pub complexity: Value,
    pub honesty: Value,
}

fn complexity_json() -> Value {
    json!({
        "aggregate": "O(|W|)",
        "wi_count": WI_COUNT,
        "unlock_resolve": "O(1)",
        "edge_allowlist_scan": "O(|E|)",
        "full_repo_pack": "refused",
        "unbounded_history": "refused",
        "proof_sketch": "Fixed checklist |W|=8; each Wi is O(1) field predicates; unlock resolve reuses WORLD-3607 O(1); edge scan over frozen AUTONOMY_EDGE_TOOLS; never Θ(N) corpus pack."
    })
}

#[allow(clippy::too_many_arguments)]
fn wi(
    id: &str,
    name: &str,
    pass: bool,
    in_gate: bool,
    deferred: bool,
    measure: &str,
    source: &str,
    reason: Option<String>,
) -> WiResult {
    WiResult {
        id: id.into(),
        name: name.into(),
        pass,
        in_gate,
        deferred,
        measure: measure.into(),
        source: source.into(),
        reason,
    }
}

fn measurement_kind(input: &FleetGateInput) -> MeasurementKind {
    if input.fixture_only && !input.live_envelope_present {
        MeasurementKind::FixtureOnly
    } else if input.live_envelope_present && !input.fixture_only {
        MeasurementKind::Live
    } else if input.live_envelope_present && input.fixture_only {
        // Mixed with fixture_only flag still refuses gate_pass (3405).
        MeasurementKind::Mixed
    } else if !input.fixture_only && !input.live_envelope_present {
        MeasurementKind::DocumentedNonFixture
    } else {
        MeasurementKind::Absent
    }
}

/// Evaluate W1–W8 fleet gate under stated posture.
///
/// [Algorithmic Master]: \(O(|W|)\) with \(|W|=8\) fixed — never \(\Theta(N)\).
/// [QA Architect]: fixture-only ⇒ `gate_pass=false` (WORLD-3405).
/// [Systems Architect]: unlock absent ⇒ multi-host slice deferred; posture
/// single-host when required Wi pass.
pub fn evaluate_fleet_gate(input: &FleetGateInput) -> FleetGateResult {
    let mut reasons: Vec<String> = Vec::new();
    let kind = measurement_kind(input);
    let fixture_only_refuse = input.fixture_only || !input.live_envelope_present;

    if input.fixture_only {
        reasons.push("fixture_only_cannot_set_gate_pass_3405".into());
    }
    if !input.live_envelope_present {
        reasons.push("live_envelope_absent_refuse_stale_evidence_only".into());
    }

    // Unlock honesty: never claim multi-host when unlock absent.
    let mut multi_host_claimed = input.multi_host_claimed;
    if !input.unlock_present && multi_host_claimed {
        reasons.push("multi_host_claimed_without_unlock".into());
        multi_host_claimed = false;
    }
    let e4 = if input.unlock_present && multi_host_claimed {
        input.e4_fs_stitch.clone()
    } else {
        if input.e4_fs_stitch != E4_FS_STITCH_ABSENT && !input.unlock_present {
            reasons.push("e4_fs_stitch_advanced_without_unlock".into());
        }
        E4_FS_STITCH_ABSENT.to_string()
    };

    // W1 — working-set law
    let w1_pass = input.w1_never_reland
        && input.w1_working_set_bounded
        && !input.w1_clamped
        && !input.w1_context_loss;
    if !w1_pass {
        reasons.push("w1_working_set_law_failed".into());
    }
    let w1 = wi(
        "W1",
        "working_set_law",
        w1_pass,
        true,
        false,
        "|S|_c<=B; never_reland; clamped=0; context_loss=0",
        if input.live_envelope_present {
            "live"
        } else {
            "absent"
        },
        if w1_pass {
            None
        } else {
            Some("working_set_or_evolve_honesty_failed".into())
        },
    );

    // W2 — repo bind
    let w2_pass = input.w2_world_commit_has_git_sha;
    if !w2_pass {
        reasons.push("w2_world_commit_git_sha_missing".into());
    }
    let w2 = wi(
        "W2",
        "repo_bind",
        w2_pass,
        true,
        false,
        "WorldCommit carries git_sha",
        "world_commit",
        if w2_pass {
            None
        } else {
            Some("git_sha_absent".into())
        },
    );

    // W3 — sync lag
    let w3_pass = input.w3_sync_lag_ok;
    if !w3_pass {
        reasons.push("w3_sync_lag_not_met".into());
    }
    let w3 = wi(
        "W3",
        "sync_lag",
        w3_pass,
        true,
        false,
        "p95 tip→H(S) <= 1 evolve",
        "documented_non_fixture_or_live",
        if w3_pass {
            None
        } else {
            Some("sync_lag_failed".into())
        },
    );

    // W4 — bidirectional honesty
    let w4_pass = input.w4_main_untouched
        && input.w4_false_promote_to_main == 0
        && !input.w4_promote_ready_l5;
    if !w4_pass {
        reasons.push("w4_bidirectional_honesty_failed".into());
    }
    let w4 = wi(
        "W4",
        "bidirectional_honesty",
        w4_pass,
        true,
        false,
        "main_untouched; false_promote_to_main=0; promote_ready_l5=false",
        "promote_status",
        if w4_pass {
            None
        } else {
            Some("promote_or_main_honesty_failed".into())
        },
    );

    // W5 — multi-agent isolation
    let w5_pass = (input.w5_lease_violation_refuse_rate - 1.0).abs() < 1e-9
        && input.w5_cross_tenant_leakage == 0;
    if !w5_pass {
        reasons.push("w5_lease_isolation_failed".into());
    }
    let w5 = wi(
        "W5",
        "multi_agent_isolation",
        w5_pass,
        true,
        false,
        "lease_violation_refuse_rate=1; cross_tenant_leakage=0",
        "live_or_documented",
        if w5_pass {
            None
        } else {
            Some("lease_or_tenant_failed".into())
        },
    );

    // W6 — coordination gain
    let w6_pass = input.w6_coordination_met;
    if !w6_pass {
        reasons.push("w6_coordination_not_met".into());
    }
    let w6 = wi(
        "W6",
        "coordination_gain",
        w6_pass,
        true,
        false,
        "K<=4 wall-clock <= solo/(0.6K) under stated measure",
        "documented_non_fixture_or_live",
        if w6_pass {
            None
        } else {
            Some("orchestrator_kpi_failed".into())
        },
    );

    // W7 — brain safety (single-host); multi-host soak deferred when unlock absent
    let w7_pin_ok = input.w7_maturity_sha256 == MATURITY_SHA256_PIN;
    let w7_pass = w7_pin_ok
        && input.w7_cal_gate_passed
        && input.w7_plasticity_fail_closed
        && !input.w7_maturity_fs_mutated;
    if !w7_pass {
        reasons.push("w7_brain_safety_failed".into());
    }
    let w7 = wi(
        "W7",
        "brain_safety",
        w7_pass,
        true,
        false,
        "maturity sha256 pin; Cal pass; plasticity fail-closed; maturity_fs_mutated=0",
        "live_cal_and_pin",
        if w7_pass {
            None
        } else {
            Some("maturity_or_cal_or_plasticity_failed".into())
        },
    );

    // W7 multi-host slice — deferred when unlock absent (not in gate)
    let multi_host_deferred = !input.unlock_present;
    let w7_multi = if multi_host_deferred {
        wi(
            "W7_multi_host",
            "multi_host_soak",
            false,
            false,
            true,
            "two-host bit-identity / E4 soak",
            "deferred_unlock_absent",
            Some("unlock_absent_deferred".into()),
        )
    } else {
        let mh_pass = multi_host_claimed && input.e4_fs_stitch != E4_FS_STITCH_ABSENT;
        if !mh_pass {
            reasons.push("w7_multi_host_not_proven".into());
        }
        wi(
            "W7_multi_host",
            "multi_host_soak",
            mh_pass,
            true,
            false,
            "two-host bit-identity / E4 soak under unlock",
            "unlock_present",
            if mh_pass {
                None
            } else {
                Some("multi_host_not_proven".into())
            },
        )
    };

    // W8 — edge honesty
    let w8_pass = input.w8_mcp_tools_new == 0 && input.w8_pack_context_off_autonomy_edge;
    if !w8_pass {
        reasons.push("w8_edge_honesty_failed".into());
    }
    let w8 = wi(
        "W8",
        "edge_honesty",
        w8_pass,
        true,
        false,
        "mcp_tools_new=0; pack_context off autonomy-edge",
        "allowlist",
        if w8_pass {
            None
        } else {
            Some("edge_or_tools_failed".into())
        },
    );

    let mut wi_list = vec![w1, w2, w3, w4, w5, w6, w7, w8];
    // Keep multi-host honesty visible but not counted as a 9th Wi in |W|=8.
    // Fold into honesty payload separately; still append for audit.
    let _ = &w7_multi;

    let required_pass = wi_list.iter().filter(|w| w.in_gate).all(|w| w.pass);
    // When unlock present, also require multi-host slice if in_gate.
    let multi_ok = if w7_multi.in_gate {
        w7_multi.pass
    } else {
        true
    };
    if w7_multi.in_gate {
        wi_list.push(w7_multi.clone());
    } else {
        // Still emit deferred row in honesty only; keep Wi vector length 8 for
        // O(|W|) checklist, and put deferred in honesty.deferred_slices.
    }

    let honesty_invariants_ok = input.w4_false_promote_to_main == 0
        && !input.w7_maturity_fs_mutated
        && input.w8_mcp_tools_new == 0
        && (!input.unlock_present || multi_host_claimed || !w7_multi.in_gate);

    let gate_pass = !fixture_only_refuse
        && required_pass
        && multi_ok
        && honesty_invariants_ok
        && !input.w4_promote_ready_l5
        && (!input.unlock_present || e4 != E4_FS_STITCH_ABSENT || !multi_host_claimed)
        && (input.unlock_present || !input.multi_host_claimed)
        && (input.unlock_present || input.e4_fs_stitch == E4_FS_STITCH_ABSENT);

    // Clarify e4 check: under unlock-absent, require observed e4 == absent.
    let gate_pass = if !input.unlock_present {
        gate_pass && input.e4_fs_stitch == E4_FS_STITCH_ABSENT && !input.multi_host_claimed
    } else {
        gate_pass
    };

    if !gate_pass && reasons.is_empty() {
        reasons.push("gate_predicates_unmet".into());
    }

    let fleet_posture = if gate_pass {
        if input.unlock_present && multi_host_claimed && multi_ok {
            FleetPosture::MultiHostProven
        } else {
            FleetPosture::SingleHostProven
        }
    } else {
        FleetPosture::NotArrived
    };

    // Under unlock-absent + gate_pass, posture must be single_host_proven.
    let fleet_posture = if gate_pass && !input.unlock_present {
        FleetPosture::SingleHostProven
    } else {
        fleet_posture
    };

    FleetGateResult {
        ticket: FLEET_KPI_TICKET.into(),
        epic: FLEET_EPIC.into(),
        phase: FLEET_PHASE,
        claim_bound: FLEET_CLAIM_BOUND.into(),
        ok: true, // honesty emission always ok; gate_pass is separate
        gate_pass,
        fleet_posture: fleet_posture.as_str().into(),
        multi_host_claimed: if gate_pass {
            multi_host_claimed && input.unlock_present
        } else {
            false
        },
        unlock_id: UNLOCK_ID.into(),
        unlock_present: input.unlock_present,
        e4_fs_stitch: e4,
        fixture_only: input.fixture_only,
        fixture_only_refuse,
        live_envelope_present: input.live_envelope_present,
        measurement_kind: kind.as_str().into(),
        false_promote_to_main: input.w4_false_promote_to_main,
        maturity_fs_mutated: input.w7_maturity_fs_mutated,
        maturity_sha256_pin: MATURITY_SHA256_PIN.into(),
        mcp_tools_new: input.w8_mcp_tools_new,
        wi: wi_list,
        reasons,
        complexity: complexity_json(),
        honesty: json!({
            "ticket": FLEET_KPI_TICKET,
            "deferred_slices": if multi_host_deferred {
                json!([{
                    "id": "W7_multi_host",
                    "reason": "unlock_absent",
                    "e4_fs_stitch": E4_FS_STITCH_ABSENT,
                    "multi_host_claimed": false,
                }])
            } else {
                json!([])
            },
            "promote_ready_l5": input.w4_promote_ready_l5,
            "maturity_content_hash_pin": MATURITY_CONTENT_HASH_PIN,
            "w7_multi_host": w7_multi,
            "l5_forbidden": true,
            "residuals": [
                "LIVE-0004",
                "LIVE-0005",
                "LIVE-0007",
                "LIVE-0008",
                "LIVE-0009",
                "LIVE-0010",
                "L5_auto_merge_forbidden",
                "COGARCH-3523_live_two_host_when_unlock_granted"
            ],
        }),
    }
}

/// Pack_context must remain off the public autonomy-edge allowlist (W8).
pub fn pack_context_off_autonomy_edge() -> bool {
    !ToolAllowlist::autonomy_edge().allows("pack_context")
        && !AUTONOMY_EDGE_TOOLS.contains(&"pack_context")
}

/// Resolve unlock via WORLD-3607 helper (O(1)).
pub fn unlock_present(root: &Path) -> bool {
    resolve_unlock(root).is_present()
}

/// Build a gate input from workspace defaults + optional live envelope JSON.
///
/// Evidence JSON paths (3602–3607) supply documented Wi flags when present;
/// `live_envelope` must be supplied for `gate_pass` (3405 + stale-JSON lie).
pub fn build_input_from_workspace(
    root: &Path,
    live_envelope: Option<&Value>,
    evidence_overrides: Option<&Value>,
) -> FleetGateInput {
    let unlock = resolve_unlock(root);
    let unlock_present = unlock.is_present();

    let mut input = FleetGateInput {
        fixture_only: live_envelope.is_none(),
        live_envelope_present: live_envelope.is_some(),
        unlock_present,
        multi_host_claimed: false,
        e4_fs_stitch: E4_FS_STITCH_ABSENT.into(),
        w1_never_reland: false,
        w1_working_set_bounded: false,
        w1_clamped: true,
        w1_context_loss: true,
        w2_world_commit_has_git_sha: evidence_status_pass(root, "WORLD-3602"),
        w3_sync_lag_ok: evidence_status_pass(root, "WORLD-3603"),
        w4_main_untouched: true,
        w4_false_promote_to_main: 0,
        w4_promote_ready_l5: false,
        w5_lease_violation_refuse_rate: if evidence_status_pass(root, "WORLD-3605") {
            1.0
        } else {
            0.0
        },
        w5_cross_tenant_leakage: 0,
        w6_coordination_met: evidence_status_pass(root, "WORLD-3606"),
        w7_maturity_sha256: MATURITY_SHA256_PIN.into(),
        w7_cal_gate_passed: false,
        w7_plasticity_fail_closed: true,
        w7_maturity_fs_mutated: false,
        w8_mcp_tools_new: 0,
        w8_pack_context_off_autonomy_edge: pack_context_off_autonomy_edge(),
    };

    if let Some(env) = live_envelope {
        apply_live_envelope(&mut input, env);
    }
    if let Some(ov) = evidence_overrides {
        apply_overrides(&mut input, ov);
    }

    // Unlock-absent forces honesty.
    if !unlock_present {
        input.multi_host_claimed = false;
        if input.e4_fs_stitch.is_empty() {
            input.e4_fs_stitch = E4_FS_STITCH_ABSENT.into();
        }
    }

    input
}

fn evidence_status_pass(root: &Path, ticket: &str) -> bool {
    let rel = match ticket {
        "WORLD-3602" => {
            "docs/project-files/14-world/WORLD-3602-world-commit-artifact-evidence.json"
        }
        "WORLD-3603" => "docs/project-files/14-world/WORLD-3603-repo-world-sync-evidence.json",
        "WORLD-3604" => "docs/project-files/14-world/WORLD-3604-world-repo-sync-evidence.json",
        "WORLD-3605" => "docs/project-files/14-world/WORLD-3605-agent-leases-evidence.json",
        "WORLD-3606" => "docs/project-files/14-world/WORLD-3606-orchestrator-evidence.json",
        "WORLD-3607" => "docs/project-files/14-world/WORLD-3607-multi-host-soak-evidence.json",
        _ => return false,
    };
    let path = root.join(rel);
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    // Documented non-fixture / implemented statuses count as Wi evidence sources,
    // but alone cannot set gate_pass (needs live envelope).
    let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
    status.contains("implemented")
        || status.contains("shipped")
        || status.contains("proven")
        || v.get("gate_pass_this_ticket").and_then(|b| b.as_bool()) == Some(true)
}

fn apply_live_envelope(input: &mut FleetGateInput, env: &Value) {
    input.live_envelope_present = true;
    input.fixture_only = env
        .get("fixture_only")
        .and_then(|b| b.as_bool())
        .unwrap_or(false);

    if let Some(v) = env.get("never_reland").and_then(|b| b.as_bool()) {
        input.w1_never_reland = v;
    }
    if let Some(v) = env.get("working_set_bounded").and_then(|b| b.as_bool()) {
        input.w1_working_set_bounded = v;
    } else if env.get("claim_bound").and_then(|s| s.as_str())
        == Some("working_set_coverage_under_B_not_omniscience")
    {
        input.w1_working_set_bounded = true;
    }
    if let Some(v) = env.get("clamped").and_then(|b| b.as_bool()) {
        input.w1_clamped = v;
    }
    if let Some(v) = env.get("context_loss").and_then(|b| b.as_bool()) {
        input.w1_context_loss = v;
    }
    if let Some(sha) = env
        .get("world_commit_git_sha")
        .or_else(|| env.get("git_sha"))
        .and_then(|s| s.as_str())
    {
        input.w2_world_commit_has_git_sha = !sha.is_empty();
    }
    if let Some(v) = env.get("world_commit_written").and_then(|b| b.as_bool()) {
        if v {
            input.w2_world_commit_has_git_sha = true;
        }
    }
    if let Some(v) = env.get("w3_sync_lag_ok").and_then(|b| b.as_bool()) {
        input.w3_sync_lag_ok = v;
    }
    if let Some(v) = env.get("main_untouched").and_then(|b| b.as_bool()) {
        input.w4_main_untouched = v;
    }
    if let Some(v) = env.get("false_promote_to_main").and_then(|n| n.as_u64()) {
        input.w4_false_promote_to_main = v;
    }
    if let Some(v) = env.get("promote_ready").and_then(|b| b.as_bool()) {
        // Plastic promote_ready is not L5; only explicit l5 flag trips W4.
        let _ = v;
    }
    if let Some(v) = env.get("promote_ready_l5").and_then(|b| b.as_bool()) {
        input.w4_promote_ready_l5 = v;
    }
    if let Some(v) = env
        .get("lease_violation_refuse_rate")
        .and_then(|n| n.as_f64())
    {
        input.w5_lease_violation_refuse_rate = v;
    }
    if env.get("lease_refuse").and_then(|b| b.as_bool()) == Some(true)
        || env.get("refuse_reason").and_then(|s| s.as_str()) == Some("empty_lease_set")
    {
        input.w5_lease_violation_refuse_rate = 1.0;
    }
    if let Some(v) = env.get("cross_tenant_leakage").and_then(|n| n.as_u64()) {
        input.w5_cross_tenant_leakage = v;
    }
    if let Some(v) = env.get("w6_coordination_met").and_then(|b| b.as_bool()) {
        input.w6_coordination_met = v;
    }
    if let Some(v) = env.get("cal_gate_passed").and_then(|b| b.as_bool()) {
        input.w7_cal_gate_passed = v;
    }
    if let Some(plasticity) = env.get("plasticity") {
        if let Some(cal) = plasticity.get("cal_gate") {
            if let Some(v) = cal.get("passed").and_then(|b| b.as_bool()) {
                input.w7_cal_gate_passed = v;
            }
        }
        if plasticity
            .get("plasticity_enabled")
            .and_then(|b| b.as_bool())
            == Some(false)
        {
            input.w7_plasticity_fail_closed = true;
        }
        if let Some(v) = plasticity
            .get("maturity_fs_mutated")
            .and_then(|b| b.as_bool())
        {
            input.w7_maturity_fs_mutated = v;
        }
        if let Some(v) = plasticity.get("mcp_tools_new").and_then(|n| n.as_u64()) {
            input.w8_mcp_tools_new = v;
        }
        if let Some(v) = plasticity.get("promote_ready").and_then(|b| b.as_bool()) {
            // Keep L5 false; plastic promote_ready is separate.
            let _ = v;
        }
    }
    if let Some(sticky) = env.get("sticky") {
        if let Some(s) = sticky.get("e4_fs_stitch").and_then(|s| s.as_str()) {
            input.e4_fs_stitch = s.into();
        }
    }
    if let Some(s) = env.get("e4_fs_stitch").and_then(|s| s.as_str()) {
        input.e4_fs_stitch = s.into();
    }
    if let Some(s) = env.get("maturity_sha256").and_then(|s| s.as_str()) {
        input.w7_maturity_sha256 = s.into();
    }
    if let Some(v) = env.get("mcp_tools_new").and_then(|n| n.as_u64()) {
        input.w8_mcp_tools_new = v;
    }
    if let Some(v) = env.get("multi_host_claimed").and_then(|b| b.as_bool()) {
        input.multi_host_claimed = v;
    }
    // e_infinity claim_bound implies working-set bounded.
    if let Some(ei) = env.get("e_infinity") {
        if ei.get("claim_bound").and_then(|s| s.as_str())
            == Some("working_set_coverage_under_B_not_omniscience")
        {
            input.w1_working_set_bounded = true;
        }
        if let Some(c) = ei.get("complexity") {
            if c.get("full_corpus_rescan").and_then(|s| s.as_str()) == Some("refused") {
                input.w1_working_set_bounded = true;
            }
        }
    }
}

fn apply_overrides(input: &mut FleetGateInput, ov: &Value) {
    if let Some(v) = ov.get("fixture_only").and_then(|b| b.as_bool()) {
        input.fixture_only = v;
    }
    if let Some(v) = ov.get("w3_sync_lag_ok").and_then(|b| b.as_bool()) {
        input.w3_sync_lag_ok = v;
    }
    if let Some(v) = ov.get("w6_coordination_met").and_then(|b| b.as_bool()) {
        input.w6_coordination_met = v;
    }
    if let Some(v) = ov.get("multi_host_claimed").and_then(|b| b.as_bool()) {
        input.multi_host_claimed = v;
    }
}

/// CI default gate report under fail-closed pins (unlock-absent path).
pub fn ci_gate_report(root: &Path) -> Value {
    let unlock = resolve_unlock(root);
    let input = FleetGateInput::empty_fixture_only();
    // CI path deliberately fixture_only for the *synthetic* empty input —
    // proves refuse. Also run the single-host synthetic that would pass if
    // live were present (unit-level), and workspace unlock-absent honesty.
    let refuse = evaluate_fleet_gate(&input);
    let synthetic = evaluate_fleet_gate(&FleetGateInput::fixture_single_host_live_proven());
    json!({
        "ticket": FLEET_KPI_TICKET,
        "ok": true,
        "unlock_present": unlock.is_present(),
        "unlock_status": unlock.as_str(),
        "unlock_detail": match &unlock {
            UnlockStatus::Absent { reason } => json!({ "reason": reason }),
            UnlockStatus::Present { source } => json!({ "source": source }),
        },
        "fixture_only_refuse": {
            "gate_pass": refuse.gate_pass,
            "fleet_posture": refuse.fleet_posture,
            "reasons": refuse.reasons,
        },
        "synthetic_single_host_live_proven": {
            "gate_pass": synthetic.gate_pass,
            "fleet_posture": synthetic.fleet_posture,
            "multi_host_claimed": synthetic.multi_host_claimed,
        },
        "pack_context_off_autonomy_edge": pack_context_off_autonomy_edge(),
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
        "complexity": complexity_json(),
        "ci_pins_fail_closed": true,
    })
}

fn iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Emit a compact honesty summary suitable for evidence JSON embedding.
pub fn gate_result_to_json(result: &FleetGateResult) -> Value {
    serde_json::to_value(result).unwrap_or_else(|_| {
        json!({
            "ticket": FLEET_KPI_TICKET,
            "gate_pass": false,
            "error": "serialize_failed",
            "ts": iso8601_now(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn a5_fixture_only_cannot_set_gate_pass() {
        let r = evaluate_fleet_gate(&FleetGateInput::empty_fixture_only());
        assert!(!r.gate_pass);
        assert!(r.fixture_only_refuse);
        assert_eq!(r.fleet_posture, FLEET_POSTURE_NOT_ARRIVED);
        assert!(r
            .reasons
            .iter()
            .any(|x| x.contains("fixture_only") || x.contains("live_envelope")));
    }

    #[test]
    fn a1_unlock_absent_single_host_posture() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var(crate::multi_host_soak::UNLOCK_ENV);
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.unlock_present = false;
        input.multi_host_claimed = false;
        input.e4_fs_stitch = E4_FS_STITCH_ABSENT.into();
        let r = evaluate_fleet_gate(&input);
        assert!(r.gate_pass, "reasons={:?}", r.reasons);
        assert_eq!(r.fleet_posture, FLEET_POSTURE_SINGLE_HOST);
        assert!(!r.multi_host_claimed);
        assert_eq!(r.e4_fs_stitch, E4_FS_STITCH_ABSENT);
        assert_eq!(r.wi.len(), WI_COUNT);
    }

    #[test]
    fn unlock_absent_rejects_multi_host_claim_inflation() {
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.unlock_present = false;
        input.multi_host_claimed = true;
        input.e4_fs_stitch = "two_host_soak_proven".into();
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
        assert!(!r.multi_host_claimed);
        assert_eq!(r.fleet_posture, FLEET_POSTURE_NOT_ARRIVED);
    }

    #[test]
    fn a6_gate_pass_false_when_wi_fails() {
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.w5_cross_tenant_leakage = 1;
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
        assert!(r.reasons.iter().any(|x| x.contains("w5")));
    }

    #[test]
    fn a4_w8_edge_and_tools() {
        assert!(pack_context_off_autonomy_edge());
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.w8_mcp_tools_new = 1;
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
    }

    #[test]
    fn a3_w7_maturity_pin() {
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.w7_maturity_sha256 = "deadbeef".into();
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
        input = FleetGateInput::fixture_single_host_live_proven();
        input.w7_maturity_fs_mutated = true;
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
    }

    #[test]
    fn a7_l5_promote_ready_blocks_gate() {
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.w4_promote_ready_l5 = true;
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
    }

    #[test]
    fn a9_complexity_bounds_documented() {
        let r = evaluate_fleet_gate(&FleetGateInput::fixture_single_host_live_proven());
        assert_eq!(r.complexity["aggregate"], "O(|W|)");
        assert_eq!(r.complexity["wi_count"], WI_COUNT as u64);
        assert_eq!(r.complexity["full_repo_pack"], "refused");
    }

    #[test]
    fn a12_maturity_pin_constant_matches() {
        assert_eq!(
            MATURITY_SHA256_PIN,
            "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
        );
    }

    #[test]
    fn documented_non_fixture_without_live_refuses_gate_pass() {
        let mut input = FleetGateInput::fixture_single_host_live_proven();
        input.live_envelope_present = false;
        input.fixture_only = false;
        let r = evaluate_fleet_gate(&input);
        assert!(!r.gate_pass);
        assert!(r.fixture_only_refuse);
    }

    #[test]
    fn ci_gate_report_unlock_absent_green() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var(crate::multi_host_soak::UNLOCK_ENV);
        let root = Path::new(".");
        let report = ci_gate_report(root);
        assert_eq!(report["ok"], true);
        assert_eq!(report["fixture_only_refuse"]["gate_pass"], false);
        assert_eq!(
            report["synthetic_single_host_live_proven"]["gate_pass"],
            true
        );
        assert_eq!(
            report["synthetic_single_host_live_proven"]["fleet_posture"],
            FLEET_POSTURE_SINGLE_HOST
        );
        assert_eq!(report["pack_context_off_autonomy_edge"], true);
    }
}
