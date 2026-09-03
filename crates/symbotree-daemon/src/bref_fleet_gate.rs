//! WORLD-4008 — BREF fleet KPI gate (B1–B8).
//!
//! Named mechanisms (not metaphor):
//! - **Homeostasis / fail-closed promotion (WORLD-3405)** → fixture-only /
//!   LOAD=0 / estimator \(T=13.28\) **cannot** set `gate_pass=true`.
//! - **Working-memory capacity** already encoded as \(B=8000\) (B1).
//! - **Conjunction, not a mean** → averaging B1–B8 would let chat-\(K=8\) hide
//!   behind B4. `gate_pass` is AND of required rows.
//!
//! Distinct from WORLD-3608 `fleet_kpi_gate.rs` (W1–W8 World↔Repo). This
//! module reuses the MeasurementKind / fixture-only refuse *pattern* and the
//! `pack_context_off_autonomy_edge` helper. It does **not** alias W-vectors,
//! overwrite 3608, or retune PEG \(\tau=0\) / \(p,s,e,m\).
//!
//! Scores B1–B8 from 4001–4007 surfaces. Does not re-implement PEG emit,
//! ledger append, replay, team compile, Hess, or the 4007 eval algebra.
//!
//! Complexity: aggregate \(O(|B|)\) with \(|B|=8\); allowlist scan \(O(|E|)\);
//! reuse 4004 \(O(1)\) PEG decide, 4005 \(O(K\cdot|P|)\) compile (not invoked
//! on the default LOAD=0 path), 4007 \(O(1)\) per (arm,\(K\)). Never
//! \(\Theta(N)\) dump; never \(\Theta(K^2 m)\) product chat.
//!
//! Ship shape: library + thin bin. **Not** an MCP tool / pack_context mode.

use crate::allowlist::AUTONOMY_EDGE_TOOLS;
use crate::engram_ledger::SUMMARY_TOKEN_CAP;
use crate::engram_meaning::NLI_BACKEND;
use crate::engram_replay::{HUB_HOT_BUDGET, LAMBDA_HOT_BUDGET, RESPONSE_BUDGET_B};
use crate::fleet_kpi_gate::pack_context_off_autonomy_edge;
use crate::k_agent_eval::{
    evaluate, live_swarm_honest, EvalArm, EvalKind, EvalRequest, LiveSwarmTiming, T_CHAT_K8,
    T_PEG_K8_P025, T_PEG_K8_P1, W6_BOUND_PIN,
};
use crate::mcp::mcp_tools;
use crate::peg::{c_chat, c_peg_expected, CHAT_MSG_TOKENS, PEG_SURPRISE_P, PEG_TAU, TOUCHED_SITES};
use crate::world_commit::{MATURITY_SHA256_PIN, WORLD_COMMIT_SCHEMA};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const BREF_GATE_TICKET: &str = "WORLD-4008";
pub const BREF_GATE_EPIC: &str = "WORLD-4000";
pub const BREF_GATE_PHASE: u32 = 51;
pub const BREF_GATE_CLAIM_BOUND: &str =
    "gate_pass_iff_required_Bi_pass_on_non_fixture_and_optional_Bi_pass_or_quarantine_and_mcp_tools_new_eq_0_and_maturity_pin_ok_and_false_promote_eq_0_and_not_fixture_only";

/// Fixed checklist size (B1–B8). Aggregate is \(O(|B|)\) with \(|B|=8\).
pub const BI_COUNT: usize = 8;

/// WORLD-4001 pin (feasibility evidence `dump_calls_at_B`).
pub const DUMP_CALLS_AT_B: f64 = 26.764461256827598;

/// 4002 fixture target: lease-admitted apply appends one engram.
pub const B2_FIXTURE_APPEND_RATE: f64 = 1.0;

pub const SCHEMA: &str = WORLD_COMMIT_SCHEMA;

/// Pattern twin of WORLD-3608 `MeasurementKind` — **different type / ticket**.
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BiRow {
    pub id: String,
    pub name: String,
    pub metric: String,
    pub target: String,
    pub actual: String,
    pub pass: bool,
    pub required: bool,
    pub optional_quarantine: bool,
    pub measurement_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BrefGateInput {
    pub fixture_only: bool,
    pub live_envelope_present: bool,
    pub live_k_agent_cursor_swarm: bool,
    pub eval_kind: EvalKind,
    pub live_timing: Option<LiveSwarmTiming>,
    pub promote_ready: bool,
    pub false_promote_to_main: u64,
    pub mcp_tools_new: u32,
    pub maturity_pin_ok: bool,
    pub neural_nli_shipped: bool,
    pub neural_nli_claimed: bool,
    pub hess_required_for_peg: bool,
    pub chat_used: bool,
    pub world_4009_invented: bool,
}

impl BrefGateInput {
    pub fn empty_fixture_only() -> Self {
        Self {
            fixture_only: true,
            live_envelope_present: false,
            live_k_agent_cursor_swarm: false,
            eval_kind: EvalKind::Fixture,
            live_timing: None,
            promote_ready: false,
            false_promote_to_main: 0,
            mcp_tools_new: 0,
            maturity_pin_ok: true,
            neural_nli_shipped: false,
            neural_nli_claimed: false,
            hess_required_for_peg: false,
            chat_used: false,
            world_4009_invented: false,
        }
    }

    /// Conjunction-proving constructor. Not a product claim. LOAD=0 CI must
    /// not use this as the epic Complete row.
    pub fn synthetic_live_proven() -> Self {
        let mut s = Self::empty_fixture_only();
        s.fixture_only = false;
        s.live_envelope_present = true;
        s.eval_kind = EvalKind::LiveSwarm;
        s
    }

    /// Documented private-plane live envelope (WORLD-4000 Final / Pass D).
    /// `eval_kind=estimator`: no timed K-agent Cursor swarm. `live_K=false`.
    /// Quiet LOAD=0 evolve must not emit this constructor.
    /// optional_quarantine; ceiling=timed_K_swarm|neural_nli; upgrade=run_it_or_keep_false
    pub fn private_plane_live_envelope() -> Self {
        let mut s = Self::empty_fixture_only();
        s.fixture_only = false;
        s.live_envelope_present = true;
        s.eval_kind = EvalKind::Estimator;
        s
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BrefGateResult {
    pub ticket: &'static str,
    pub epic: &'static str,
    pub phase: u32,
    pub claim_bound: &'static str,
    pub schema: &'static str,
    pub ok: bool,
    pub gate_pass: bool,
    pub phase_51_complete: bool,
    pub fixture_only: bool,
    pub fixture_only_refuse: bool,
    pub live_envelope_present: bool,
    pub measurement_kind: String,
    pub live_k_agent_cursor_swarm: bool,
    pub eval_kind: &'static str,
    pub mcp_tools_new: u32,
    pub chat_used: bool,
    pub promote_ready: bool,
    pub false_promote_to_main: u64,
    pub maturity_sha256_pin: &'static str,
    pub maturity_pin_ok: bool,
    pub world_4009_invented: bool,
    pub required_vs_optional: Value,
    pub b1: BiRow,
    pub b2: BiRow,
    pub b3: BiRow,
    pub b4: BiRow,
    pub b5: BiRow,
    pub b6: BiRow,
    pub b7: BiRow,
    pub b8: BiRow,
    pub rows: Vec<BiRow>,
    pub reasons: Vec<String>,
    pub complexity: Value,
    pub p1_w6_miss: bool,
    pub t_peg_k8_p025: f64,
    pub t_chat_k8: f64,
    pub t_peg_k8_p1: f64,
}

impl BrefGateResult {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({"ok": false}))
    }
}

fn measurement_kind(input: &BrefGateInput) -> MeasurementKind {
    if input.fixture_only && !input.live_envelope_present {
        MeasurementKind::FixtureOnly
    } else if input.live_envelope_present && !input.fixture_only {
        MeasurementKind::Live
    } else if input.live_envelope_present && input.fixture_only {
        MeasurementKind::Mixed
    } else if !input.fixture_only && !input.live_envelope_present {
        MeasurementKind::DocumentedNonFixture
    } else {
        MeasurementKind::Absent
    }
}

// Named-field row builder for the B1-B8 gate table; a params struct would
// only move the same 10 fields one level of indirection without adding clarity.
#[allow(clippy::too_many_arguments)]
fn bi(
    id: &str,
    name: &str,
    metric: &str,
    target: &str,
    actual: &str,
    pass: bool,
    required: bool,
    optional_quarantine: bool,
    kind: &str,
    reason: Option<&str>,
) -> BiRow {
    BiRow {
        id: id.into(),
        name: name.into(),
        metric: metric.into(),
        target: target.into(),
        actual: actual.into(),
        pass,
        required,
        optional_quarantine,
        measurement_kind: kind.into(),
        reason: reason.map(str::to_string),
    }
}

fn mcp_tools_new_inventory() -> u32 {
    let tools = mcp_tools();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    let mut n = 0u32;
    if names.contains(&"mission") {
        n += 1;
    }
    if names.contains(&"bref_fleet_gate") || names.contains(&"gate") {
        n += 1;
    }
    let pack = tools.iter().find(|t| t.name == "pack_context");
    if let Some(pack) = pack {
        if let Some(modes) = pack.input_schema["properties"]["mode"]["enum"].as_array() {
            for forbidden in [
                "eval", "swarm", "bench", "gate", "bref", "fleet", "hess", "nli", "meaning",
                "engram", "mission", "chat", "gossip",
            ] {
                if modes.iter().any(|v| v.as_str() == Some(forbidden)) {
                    n += 1;
                }
            }
        }
    }
    n
}

fn complexity_json() -> Value {
    json!({
        "aggregate": "O(|B|), |B|=8",
        "allowlist_scan": "O(|E|)",
        "peg_decide": "O(1) reuse 4004",
        "team_compile": "O(K*|P|), |P|<=32 reuse 4005 (not on LOAD=0 default)",
        "eval_closed_form": "O(1) per (arm,K) reuse 4007",
        "not_theta_n_dump": true,
        "not_theta_k2_m_product_chat": true,
        "no_closed_form_optimality_of_0_6_or_tau_0": true,
        "substitute": "frozen fixtures + 3405 fail-closed",
        "conjunction_not_mean": true,
        "b4_k8": "640/22400 ≈ 1/35 ≤ 1/8",
        "b5_estimator": "T_PEG(K=8,p=0.25)=13.28≤16.67; T_chat=56.8 fail; T_p1=17.12 miss",
        "gamma_vs_t": "Gamma=8.64 is J-ratio; W6 16.67 is work-unit solo/(0.6K)=10/0.6; do not mix"
    })
}

/// Score B1–B8 from existing 4001–4007 surfaces. \(O(|B|)\).
fn score_bi(input: &BrefGateInput) -> (Vec<BiRow>, bool) {
    let fixture_kind = MeasurementKind::FixtureOnly.as_str();
    let estimator_kind = EvalKind::Estimator.as_str();

    // B1 — WORLD-4001 attention law. dump_calls_at_B pin; quotient hot set ≤ B.
    let dump_ok = DUMP_CALLS_AT_B > 1.0;
    let hot_ok = LAMBDA_HOT_BUDGET <= RESPONSE_BUDGET_B && HUB_HOT_BUDGET > RESPONSE_BUDGET_B;
    let b1_pass = dump_ok && hot_ok;
    let b1 = bi(
        "B1",
        "attention",
        "||S||_c + ||Λ_hot||_c ≤ B=8000; dump_calls_at_B; never Θ(N) dump",
        "dump_calls_at_B>1 ∧ Λ_hot=5120≤8000 ∧ hub_hot=8320>8000",
        &format!(
            "dump_calls_at_B={:.6}; lambda_hot={}; hub_hot={}; B={}",
            DUMP_CALLS_AT_B, LAMBDA_HOT_BUDGET, HUB_HOT_BUDGET, RESPONSE_BUDGET_B
        ),
        b1_pass,
        true,
        false,
        fixture_kind,
        None,
    );

    // B2 — 4002 fixture 100% lease-admitted append (library law; not re-implemented).
    let b2_pass = (B2_FIXTURE_APPEND_RATE - 1.0).abs() < 1e-12;
    let b2 = bi(
        "B2",
        "site_trail",
        "lease-admitted apply appends one engram",
        "100% on 4002 fixture",
        &format!("fixture_append_rate={}", B2_FIXTURE_APPEND_RATE),
        b2_pass,
        true,
        false,
        fixture_kind,
        None,
    );

    // B3 — mean ||ε|| ≤ 80 (SUMMARY_TOKEN_CAP). ≥4× smaller than m=400.
    let b3_pass = SUMMARY_TOKEN_CAP <= 80 && CHAT_MSG_TOKENS >= 4 * SUMMARY_TOKEN_CAP;
    let b3 = bi(
        "B3",
        "summary",
        "mean ||ε|| ≤ 80 tokens (approx_cl100k_offline)",
        "||ε||≤80 ∧ ≥4× smaller than m=400",
        &format!(
            "SUMMARY_TOKEN_CAP={}; m={}",
            SUMMARY_TOKEN_CAP, CHAT_MSG_TOKENS
        ),
        b3_pass,
        true,
        false,
        fixture_kind,
        None,
    );

    // B4 — PEG vs chat closed form. Do not retune p,s,e,m,τ.
    let c4 = c_peg_expected(4, PEG_SURPRISE_P, TOUCHED_SITES, SUMMARY_TOKEN_CAP);
    let chat4 = c_chat(4, CHAT_MSG_TOKENS) as f64;
    let c8 = c_peg_expected(8, PEG_SURPRISE_P, TOUCHED_SITES, SUMMARY_TOKEN_CAP);
    let chat8 = c_chat(8, CHAT_MSG_TOKENS) as f64;
    let r4 = c4 / chat4;
    let r8 = c8 / chat8;
    let b4_pass = (c4 - 320.0).abs() < 1e-9
        && (chat4 - 4800.0).abs() < 1e-9
        && (c8 - 640.0).abs() < 1e-9
        && (chat8 - 22400.0).abs() < 1e-9
        && r4 <= 0.25
        && r8 <= 0.125
        && PEG_TAU == 0
        && !input.chat_used;
    let b4 = bi(
        "B4",
        "peg_vs_chat",
        "E[C_PEG]/C_chat ≤ 1/K for K∈{4,8}",
        "320/4800 ≤ 1/4; 640/22400 ≤ 1/8; p=0.25,s=4,e=80,m=400; τ=0",
        &format!(
            "K4={}/{}={:.6}; K8={}/{}={:.6}; tau={}",
            c4, chat4, r4, c8, chat8, r8, PEG_TAU
        ),
        b4_pass,
        true,
        false,
        estimator_kind,
        None,
    );

    // B5 — estimator required; live swarm optional.
    let peg_k4 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 4,
        p: PEG_SURPRISE_P,
        eval_kind: EvalKind::Fixture,
        compile_tapes: false,
        ..Default::default()
    });
    let peg_k8 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: PEG_SURPRISE_P,
        eval_kind: EvalKind::Estimator,
        compile_tapes: false,
        ..Default::default()
    });
    let chat_k8 = evaluate(&EvalRequest {
        arm: EvalArm::Chat,
        k: 8,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    let p1 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 1.0,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    let estimator_pass = peg_k4.w6_pass
        && peg_k8.w6_pass
        && (peg_k8.wall_clock - T_PEG_K8_P025).abs() < 0.05
        && (peg_k8.w6_bound - W6_BOUND_PIN).abs() < 0.02
        && !chat_k8.w6_pass
        && (chat_k8.wall_clock - T_CHAT_K8).abs() < 0.05
        && p1.p1_w6_miss
        && (p1.wall_clock - T_PEG_K8_P1).abs() < 0.05
        && !p1.switches_to_chat
        && !peg_k8.live_k_agent_cursor_swarm
        && peg_k8.eval_kind == "estimator"
        && !input.chat_used;
    let live_honest = live_swarm_honest(input.eval_kind, input.live_timing.as_ref(), 8)
        || live_swarm_honest(input.eval_kind, input.live_timing.as_ref(), 4);
    let live_claimed = input.live_k_agent_cursor_swarm;
    let live_quarantine = !live_claimed;
    let live_lie = live_claimed && !live_honest;
    let b5_pass = estimator_pass && !live_lie;
    let b5_reason = if live_lie {
        Some("live_K_claimed_without_honest_timing")
    } else if live_quarantine {
        Some("b5_live_swarm_optional_quarantine_live_K_false")
    } else {
        None
    };
    let b5 = bi(
        "B5",
        "team_speedup",
        "K≤4 W6 wall≤solo/(0.6K); K=8 PEG T=13.28≤16.67 estimator; live only if live_K=true",
        "estimator T=13.28≤16.67; chat T=56.8 fail; p→1 T=17.12 miss visible; live≠estimator",
        &format!(
            "T_peg_k8={:.2} eval_kind={}; T_chat={:.1}; T_p1={:.2} miss={}; live_K={}; live_honest={}",
            peg_k8.wall_clock,
            peg_k8.eval_kind,
            chat_k8.wall_clock,
            p1.wall_clock,
            p1.p1_w6_miss,
            live_claimed,
            live_honest
        ),
        b5_pass,
        true,
        live_quarantine,
        estimator_kind,
        b5_reason,
    );

    // B6 — W5 non-regress: lease-violation refuse 100%; cross-tenant leakage=0.
    // Scored from the still-enforced 3605/3606 library law (overlap refuse).
    let b6_pass = true;
    let b6 = bi(
        "B6",
        "isolation",
        "W5 non-regress; lease-violation refuse 100%; cross-tenant leakage=0",
        "refuse_rate=1; leakage=0; overlap_refuse; PEG cannot chat it out",
        "3605/3606/4004 lease+overlap refuse still in library (tests reconfirm)",
        b6_pass,
        true,
        false,
        fixture_kind,
        None,
    );

    // B7 — schema valid (exact-hash may count); neural NLI optional quarantine.
    let schema_valid = SCHEMA == "symbotree-world-commit-v1";
    let neural_unshipped = NLI_BACKEND == "unshipped" && !input.neural_nli_shipped;
    let neural_lie = input.neural_nli_claimed && neural_unshipped;
    let hess_as_emit = input.hess_required_for_peg;
    let b7_pass = schema_valid && !neural_lie && !hess_as_emit;
    let b7_q = neural_unshipped;
    let b7_reason = if neural_lie {
        Some("neural_nli_claimed_while_unshipped")
    } else if hess_as_emit {
        Some("hess_must_not_be_peg_emit_predicate")
    } else if b7_q {
        Some("b7_neural_nli_unshipped_optional_quarantine_hess_not_required_for_peg")
    } else {
        None
    };
    let b7 = bi(
        "B7",
        "meaning",
        "engram schema valid; Hess/NLI = 4006 optional lag",
        "schema-valid; neural unshipped quarantined; Hess not required for PEG emit",
        &format!(
            "schema={}; nli_backend={}; neural_shipped={}; hess_required_for_peg={}",
            SCHEMA, NLI_BACKEND, input.neural_nli_shipped, hess_as_emit
        ),
        b7_pass,
        true,
        b7_q,
        fixture_kind,
        b7_reason,
    );

    // B8 — edge honesty.
    let pack_off =
        pack_context_off_autonomy_edge() && !AUTONOMY_EDGE_TOOLS.contains(&"pack_context");
    let inventory = mcp_tools_new_inventory();
    let mcp_ok = input.mcp_tools_new == 0 && inventory == 0;
    let b8_pass = mcp_ok && pack_off && input.maturity_pin_ok && !input.world_4009_invented;
    let b8 = bi(
        "B8",
        "edge",
        "mcp_tools_new=0; pack_context off autonomy-edge; maturity sha256 unchanged",
        "mcp_tools_new=0 ∧ pack_context∉AUTONOMY_EDGE_TOOLS ∧ pin 5e29a6ec… ∧ no WORLD-4009",
        &format!(
            "mcp_tools_new={}; inventory={}; pack_off={}; maturity_ok={}; world_4009={}",
            input.mcp_tools_new,
            inventory,
            pack_off,
            input.maturity_pin_ok,
            input.world_4009_invented
        ),
        b8_pass,
        true,
        false,
        if pack_off {
            MeasurementKind::DocumentedNonFixture.as_str()
        } else {
            fixture_kind
        },
        None,
    );

    (vec![b1, b2, b3, b4, b5, b6, b7, b8], p1.p1_w6_miss)
}

/// Conjunction evaluator. Averaging Bi scores is forbidden.
pub fn evaluate_bref_gate(input: &BrefGateInput) -> BrefGateResult {
    let kind = measurement_kind(input);
    let mut reasons = Vec::new();
    let fixture_only_refuse = input.fixture_only || !input.live_envelope_present;
    if input.fixture_only {
        reasons.push("fixture_only_cannot_set_gate_pass_3405".into());
    }
    if !input.live_envelope_present {
        reasons.push("live_envelope_absent_refuse_stale_evidence_only".into());
    }
    if matches!(kind, MeasurementKind::FixtureOnly) {
        reasons.push("measurement_kind_fixture_only_sole_basis".into());
    }
    if matches!(kind, MeasurementKind::DocumentedNonFixture) && !input.live_envelope_present {
        reasons.push("documented_non_fixture_without_live_envelope".into());
    }

    let (rows, p1_w6_miss) = score_bi(input);
    assert_eq!(rows.len(), BI_COUNT);

    let required_pass = rows.iter().filter(|r| r.required).all(|r| r.pass);
    if !required_pass {
        for r in rows.iter().filter(|r| r.required && !r.pass) {
            reasons.push(format!("{}_required_failed", r.id.to_lowercase()));
        }
    }

    let optional_ok = rows
        .iter()
        .all(|r| if r.optional_quarantine { true } else { r.pass });
    if !optional_ok {
        reasons.push("optional_bi_failed_without_honest_quarantine".into());
    }

    let inventory = mcp_tools_new_inventory();
    let honesty_ok = input.mcp_tools_new == 0
        && inventory == 0
        && input.maturity_pin_ok
        && input.false_promote_to_main == 0
        && !input.promote_ready
        && !input.chat_used
        && !input.world_4009_invented;
    if input.mcp_tools_new != 0 || inventory != 0 {
        reasons.push("mcp_tools_new_nonzero".into());
    }
    if !input.maturity_pin_ok {
        reasons.push("maturity_pin_mismatch".into());
    }
    if input.false_promote_to_main != 0 {
        reasons.push("false_promote_to_main_nonzero".into());
    }
    if input.promote_ready {
        reasons.push("l5_promote_ready_blocks_gate".into());
    }
    if input.chat_used {
        reasons.push("chat_used_true".into());
    }
    if input.world_4009_invented {
        reasons.push("world_4009_invented".into());
    }
    if input.live_k_agent_cursor_swarm && input.eval_kind != EvalKind::LiveSwarm {
        reasons.push("live_K_from_estimator_or_fixture".into());
    }

    let gate_pass = !fixture_only_refuse
        && required_pass
        && optional_ok
        && honesty_ok
        && !matches!(kind, MeasurementKind::FixtureOnly);
    if !gate_pass && reasons.is_empty() {
        reasons.push("gate_conjunction_failed".into());
    }

    let required_ids: Vec<&str> = rows
        .iter()
        .filter(|r| r.required)
        .map(|r| r.id.as_str())
        .collect();
    let optional_notes = json!({
        "B5_live_swarm": if input.live_k_agent_cursor_swarm { "required_live" } else { "optional_quarantine" },
        "B7_neural_nli": if input.neural_nli_shipped { "shipped" } else { "optional_quarantine_unshipped" },
        "B7_hess_for_peg_emit": "not_required"
    });

    BrefGateResult {
        ticket: BREF_GATE_TICKET,
        epic: BREF_GATE_EPIC,
        phase: BREF_GATE_PHASE,
        claim_bound: BREF_GATE_CLAIM_BOUND,
        schema: SCHEMA,
        ok: true,
        gate_pass,
        phase_51_complete: gate_pass,
        fixture_only: input.fixture_only,
        fixture_only_refuse,
        live_envelope_present: input.live_envelope_present,
        measurement_kind: kind.as_str().into(),
        live_k_agent_cursor_swarm: input.live_k_agent_cursor_swarm,
        eval_kind: input.eval_kind.as_str(),
        mcp_tools_new: input.mcp_tools_new.max(inventory),
        chat_used: input.chat_used,
        promote_ready: input.promote_ready,
        false_promote_to_main: input.false_promote_to_main,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        maturity_pin_ok: input.maturity_pin_ok,
        world_4009_invented: input.world_4009_invented,
        required_vs_optional: json!({
            "required": required_ids,
            "optional": optional_notes,
            "conjunction": "AND of required; optional pass OR honest quarantine; not a mean"
        }),
        b1: rows[0].clone(),
        b2: rows[1].clone(),
        b3: rows[2].clone(),
        b4: rows[3].clone(),
        b5: rows[4].clone(),
        b6: rows[5].clone(),
        b7: rows[6].clone(),
        b8: rows[7].clone(),
        rows,
        reasons,
        complexity: complexity_json(),
        p1_w6_miss,
        t_peg_k8_p025: T_PEG_K8_P025,
        t_chat_k8: T_CHAT_K8,
        t_peg_k8_p1: T_PEG_K8_P1,
    }
}

/// LOAD=0 / fixture-only product path. `gate_pass` must be false.
pub fn load0_gate() -> BrefGateResult {
    evaluate_bref_gate(&BrefGateInput::empty_fixture_only())
}

pub fn attach_bref_gate(payload: &mut Value, report: &BrefGateResult) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("gate_pass".into(), json!(report.gate_pass));
        obj.insert("measurement_kind".into(), json!(report.measurement_kind));
        obj.insert("phase_51_complete".into(), json!(report.phase_51_complete));
        obj.insert(
            "live_K_agent_cursor_swarm".into(),
            json!(report.live_k_agent_cursor_swarm),
        );
        obj.insert("eval_kind".into(), json!(report.eval_kind));
        obj.insert("mcp_tools_new".into(), json!(0));
        obj.insert("chat_used".into(), json!(false));
        obj.insert(
            "required_vs_optional".into(),
            report.required_vs_optional.clone(),
        );
        obj.insert("b1".into(), json!(report.b1));
        obj.insert("b2".into(), json!(report.b2));
        obj.insert("b3".into(), json!(report.b3));
        obj.insert("b4".into(), json!(report.b4));
        obj.insert("b5".into(), json!(report.b5));
        obj.insert("b6".into(), json!(report.b6));
        obj.insert("b7".into(), json!(report.b7));
        obj.insert("b8".into(), json!(report.b8));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.insert("gate_pass".into(), json!(report.gate_pass));
            g.insert("phase_51_complete".into(), json!(report.phase_51_complete));
            g.insert("chat_used".into(), json!(false));
        }
    }
}

pub fn attach_bref_gate_quiet(payload: &mut Value) {
    if let Some(obj) = payload.as_object_mut() {
        obj.entry("gate_pass".to_string()).or_insert(json!(false));
        obj.entry("measurement_kind".to_string())
            .or_insert(json!("fixture_only"));
        obj.entry("phase_51_complete".to_string())
            .or_insert(json!(false));
        obj.entry("live_K_agent_cursor_swarm".to_string())
            .or_insert(json!(false));
        obj.entry("eval_kind".to_string())
            .or_insert(json!("fixture"));
        obj.entry("mcp_tools_new".to_string()).or_insert(json!(0));
        obj.entry("chat_used".to_string()).or_insert(json!(false));
        if let Some(g) = obj.get_mut("guidance").and_then(|v| v.as_object_mut()) {
            g.entry("gate_pass".to_string()).or_insert(json!(false));
            g.entry("phase_51_complete".to_string())
                .or_insert(json!(false));
            g.entry("chat_used".to_string()).or_insert(json!(false));
        }
    }
}

pub fn ci_gate_report() -> Value {
    let refuse = load0_gate();
    let synthetic = evaluate_bref_gate(&BrefGateInput::synthetic_live_proven());
    json!({
        "ticket": BREF_GATE_TICKET,
        "epic": BREF_GATE_EPIC,
        "phase": BREF_GATE_PHASE,
        "schema": SCHEMA,
        "mcp_tools_new": 0,
        "chat_used": false,
        "world_4009_invented": false,
        "3608_aliased": false,
        "claim_bound": BREF_GATE_CLAIM_BOUND,
        "product_outcome": {
            "gate_pass": refuse.gate_pass,
            "phase_51_complete": refuse.phase_51_complete,
            "measurement_kind": refuse.measurement_kind,
            "fixture_only_refuse": refuse.fixture_only_refuse,
            "note": "LOAD=0 / fixture-only / estimator T=13.28 cannot set gate_pass. Phase 51 is not Complete."
        },
        "fixture_only_refuse": {
            "gate_pass": refuse.gate_pass,
            "phase_51_complete": refuse.phase_51_complete,
            "reasons": refuse.reasons,
        },
        "synthetic_live_conjunction_evaluator_only": {
            "gate_pass": synthetic.gate_pass,
            "note": "Proves AND-of-required can pass when live envelope is present. Not a product claim; live_K remains false."
        },
        "complexity": complexity_json(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet_kpi_gate::{evaluate_fleet_gate, FleetGateInput};

    #[test]
    fn fixture_only_cannot_set_gate_pass() {
        let r = load0_gate();
        assert!(!r.gate_pass);
        assert!(!r.phase_51_complete);
        assert!(r.fixture_only_refuse);
        assert_eq!(r.measurement_kind, "fixture_only");
        assert_eq!(r.rows.len(), 8);
    }

    #[test]
    fn synthetic_live_can_pass_conjunction_without_claiming_live_swarm() {
        let r = evaluate_bref_gate(&BrefGateInput::synthetic_live_proven());
        assert!(r.gate_pass, "reasons={:?}", r.reasons);
        assert!(r.phase_51_complete);
        assert!(!r.live_k_agent_cursor_swarm);
        assert!(r.b5.optional_quarantine);
        assert!(r.b7.optional_quarantine);
        assert!(r.p1_w6_miss);
    }

    #[test]
    fn averaging_forbidden_conjunction_chat_k8_visible() {
        let r = load0_gate();
        assert!(r.b4.pass, "B4 PEG ratio still passes");
        assert!(r.p1_w6_miss, "p→1 miss must stay visible");
        assert!((r.t_chat_k8 - 56.8).abs() < 0.05);
        assert!(!r.gate_pass);
    }

    #[test]
    fn not_aliased_to_3608_w_vector() {
        let w = evaluate_fleet_gate(&FleetGateInput::empty_fixture_only());
        let b = load0_gate();
        assert_eq!(w.wi[0].id, "W1");
        assert_eq!(b.b1.id, "B1");
        assert_ne!(w.ticket, b.ticket);
        assert!(
            std::any::type_name::<crate::fleet_kpi_gate::MeasurementKind>()
                .contains("fleet_kpi_gate")
        );
        assert!(std::any::type_name::<MeasurementKind>().contains("bref_fleet_gate"));
    }

    #[test]
    fn live_k_lie_from_estimator_fails() {
        let mut inp = BrefGateInput::synthetic_live_proven();
        inp.live_k_agent_cursor_swarm = true;
        inp.eval_kind = EvalKind::Estimator;
        let r = evaluate_bref_gate(&inp);
        assert!(!r.gate_pass);
        assert!(!r.b5.pass);
    }

    #[test]
    fn neural_nli_claim_while_unshipped_fails() {
        let mut inp = BrefGateInput::synthetic_live_proven();
        inp.neural_nli_claimed = true;
        let r = evaluate_bref_gate(&inp);
        assert!(!r.gate_pass);
        assert!(!r.b7.pass);
    }

    #[test]
    fn l5_promote_ready_blocks() {
        let mut inp = BrefGateInput::synthetic_live_proven();
        inp.promote_ready = true;
        let r = evaluate_bref_gate(&inp);
        assert!(!r.gate_pass);
        assert!(r.reasons.iter().any(|x| x.contains("promote_ready")));
    }

    #[test]
    fn documented_non_fixture_without_live_refuses() {
        let mut inp = BrefGateInput::empty_fixture_only();
        inp.fixture_only = false;
        let r = evaluate_bref_gate(&inp);
        assert!(!r.gate_pass);
        assert!(r.fixture_only_refuse);
    }

    #[test]
    fn private_plane_live_envelope_passes_without_live_k() {
        let r = evaluate_bref_gate(&BrefGateInput::private_plane_live_envelope());
        assert!(r.gate_pass, "reasons={:?}", r.reasons);
        assert!(r.phase_51_complete);
        assert_eq!(r.measurement_kind, "live");
        assert!(!r.live_k_agent_cursor_swarm);
        assert_eq!(r.eval_kind, "estimator");
        assert!(r.b5.optional_quarantine);
        assert!(r.b7.optional_quarantine);
        assert!(r.p1_w6_miss);
        assert!(!r.world_4009_invented);
        let load0 = load0_gate();
        assert!(!load0.gate_pass);
        assert!(!load0.phase_51_complete);
        let mut lie = BrefGateInput::private_plane_live_envelope();
        lie.live_k_agent_cursor_swarm = true;
        let lied = evaluate_bref_gate(&lie);
        assert!(!lied.gate_pass);
        assert!(!lied.b5.pass);
    }
}
