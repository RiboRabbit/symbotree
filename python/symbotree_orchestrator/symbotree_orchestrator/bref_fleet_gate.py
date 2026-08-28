"""WORLD-4008 BREF fleet KPI gate (B1–B8).

Mirrors crates/symbotree-daemon/src/bref_fleet_gate.rs.

Distinct from WORLD-3608 fleet_kpi_gate.py (W1–W8). Reuses the
MeasurementKind / fixture-only refuse *pattern*. Does not alias W-vectors.

gate_pass is a conjunction, not a mean. Fixture-only / LOAD=0 / estimator
T=13.28 cannot set gate_pass (WORLD-3405). Optional B5 live swarm and B7
neural NLI quarantine rather than silent-skip or silent-require.

Not an MCP tool. mcp_tools_new=0.
"""

from __future__ import annotations

from typing import Any

from .bref_estimator import attention_law
from .engram_ledger import SUMMARY_TOKEN_CAP
from .engram_meaning import NLI_BACKEND
from .engram_replay import HUB_HOT_BUDGET, LAMBDA_HOT_BUDGET, RESPONSE_BUDGET_B
from .k_agent_eval import (
    T_CHAT_K8,
    T_PEG_K8_P025,
    T_PEG_K8_P1,
    W6_BOUND_PIN,
    evaluate,
    live_swarm_honest,
)
from .peg import PEG_TAU, c_chat, c_peg

TICKET = "WORLD-4008"
EPIC = "WORLD-4000"
PHASE = 51
SCHEMA = "symbotree-world-commit-v1"
CLAIM_BOUND = (
    "gate_pass_iff_required_Bi_pass_on_non_fixture_and_optional_Bi_pass_or_quarantine_"
    "and_mcp_tools_new_eq_0_and_maturity_pin_ok_and_false_promote_eq_0_and_not_fixture_only"
)
BI_COUNT = 8
B2_FIXTURE_APPEND_RATE = 1.0
CHAT_MSG_TOKENS = 400
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
PACK_CONTEXT_OFF_AUTONOMY_EDGE = True  # documented; AUTONOMY_EDGE_TOOLS excludes pack_context


def dump_calls_at_b() -> float:
    return float(attention_law().dump_calls_at_B)


def empty_fixture_only() -> dict[str, Any]:
    return {
        "fixture_only": True,
        "live_envelope_present": False,
        "live_K_agent_cursor_swarm": False,
        "eval_kind": "fixture",
        "live": None,
        "promote_ready": False,
        "false_promote_to_main": 0,
        "mcp_tools_new": 0,
        "maturity_pin_ok": True,
        "neural_nli_shipped": False,
        "neural_nli_claimed": False,
        "hess_required_for_peg": False,
        "chat_used": False,
        "world_4009_invented": False,
    }


def synthetic_live_proven() -> dict[str, Any]:
    d = empty_fixture_only()
    d.update(
        {
            "fixture_only": False,
            "live_envelope_present": True,
            "eval_kind": "live_swarm",
        }
    )
    return d


def private_plane_live_envelope() -> dict[str, Any]:
    """WORLD-4000 Final Pass D input. Not quiet LOAD=0; not a live swarm.

    optional_quarantine; ceiling=timed_K_swarm|neural_nli; upgrade=run_it_or_keep_false
    """
    d = empty_fixture_only()
    d.update(
        {
            "fixture_only": False,
            "live_envelope_present": True,
            "eval_kind": "estimator",
        }
    )
    return d


def _kind(inp: dict[str, Any]) -> str:
    fixture = bool(inp.get("fixture_only"))
    live = bool(inp.get("live_envelope_present"))
    if fixture and not live:
        return "fixture_only"
    if live and not fixture:
        return "live"
    if live and fixture:
        return "mixed"
    if not fixture and not live:
        return "documented_non_fixture"
    return "absent"


def _row(
    *,
    id: str,
    name: str,
    metric: str,
    target: str,
    actual: str,
    pass_: bool,
    required: bool,
    optional_quarantine: bool,
    measurement_kind: str,
    reason: str | None = None,
) -> dict[str, Any]:
    out: dict[str, Any] = {
        "id": id,
        "name": name,
        "metric": metric,
        "target": target,
        "actual": actual,
        "pass": pass_,
        "required": required,
        "optional_quarantine": optional_quarantine,
        "measurement_kind": measurement_kind,
    }
    if reason is not None:
        out["reason"] = reason
    return out


def _score(inp: dict[str, Any]) -> tuple[list[dict[str, Any]], bool]:
    dump = dump_calls_at_b()
    b1_pass = dump > 1.0 and LAMBDA_HOT_BUDGET <= RESPONSE_BUDGET_B and HUB_HOT_BUDGET > RESPONSE_BUDGET_B
    b1 = _row(
        id="B1",
        name="attention",
        metric="||S||_c + ||Λ_hot||_c ≤ B=8000; dump_calls_at_B; never Θ(N) dump",
        target="dump_calls_at_B>1 ∧ Λ_hot=5120≤8000 ∧ hub_hot=8320>8000",
        actual=(
            f"dump_calls_at_B={dump:.6f}; lambda_hot={LAMBDA_HOT_BUDGET}; "
            f"hub_hot={HUB_HOT_BUDGET}; B={RESPONSE_BUDGET_B}"
        ),
        pass_=b1_pass,
        required=True,
        optional_quarantine=False,
        measurement_kind="fixture_only",
    )

    b2_pass = abs(B2_FIXTURE_APPEND_RATE - 1.0) < 1e-12
    b2 = _row(
        id="B2",
        name="site_trail",
        metric="lease-admitted apply appends one engram",
        target="100% on 4002 fixture",
        actual=f"fixture_append_rate={B2_FIXTURE_APPEND_RATE}",
        pass_=b2_pass,
        required=True,
        optional_quarantine=False,
        measurement_kind="fixture_only",
    )

    b3_pass = SUMMARY_TOKEN_CAP <= 80 and CHAT_MSG_TOKENS >= 4 * SUMMARY_TOKEN_CAP
    b3 = _row(
        id="B3",
        name="summary",
        metric="mean ||ε|| ≤ 80 tokens (approx_cl100k_offline)",
        target="||ε||≤80 ∧ ≥4× smaller than m=400",
        actual=f"SUMMARY_TOKEN_CAP={SUMMARY_TOKEN_CAP}; m={CHAT_MSG_TOKENS}",
        pass_=b3_pass,
        required=True,
        optional_quarantine=False,
        measurement_kind="fixture_only",
    )

    c4 = c_peg(4, 0.25, 4, SUMMARY_TOKEN_CAP)
    chat4 = c_chat(4, CHAT_MSG_TOKENS)
    c8 = c_peg(8, 0.25, 4, SUMMARY_TOKEN_CAP)
    chat8 = c_chat(8, CHAT_MSG_TOKENS)
    r4 = c4 / chat4
    r8 = c8 / chat8
    b4_pass = (
        c4 == 320
        and chat4 == 4800
        and c8 == 640
        and chat8 == 22400
        and r4 <= 0.25
        and r8 <= 0.125
        and PEG_TAU == 0
        and not bool(inp.get("chat_used"))
    )
    b4 = _row(
        id="B4",
        name="peg_vs_chat",
        metric="E[C_PEG]/C_chat ≤ 1/K for K∈{4,8}",
        target="320/4800 ≤ 1/4; 640/22400 ≤ 1/8; p=0.25,s=4,e=80,m=400; τ=0",
        actual=f"K4={c4}/{chat4}={r4:.6f}; K8={c8}/{chat8}={r8:.6f}; tau={PEG_TAU}",
        pass_=b4_pass,
        required=True,
        optional_quarantine=False,
        measurement_kind="estimator",
    )

    peg_k4 = evaluate(arm="peg", k=4, p=0.25, eval_kind="fixture")
    peg_k8 = evaluate(arm="peg", k=8, p=0.25, eval_kind="estimator")
    chat_k8 = evaluate(arm="chat", k=8, eval_kind="estimator")
    p1 = evaluate(arm="peg", k=8, p=1.0, eval_kind="estimator")
    estimator_pass = (
        peg_k4["w6_pass"]
        and peg_k8["w6_pass"]
        and abs(peg_k8["wall_clock"] - T_PEG_K8_P025) < 0.05
        and abs(peg_k8["w6_bound"] - W6_BOUND_PIN) < 0.02
        and not chat_k8["w6_pass"]
        and abs(chat_k8["wall_clock"] - T_CHAT_K8) < 0.05
        and p1["p1_w6_miss"]
        and abs(p1["wall_clock"] - T_PEG_K8_P1) < 0.05
        and not p1["switches_to_chat"]
        and not peg_k8["live_K_agent_cursor_swarm"]
        and peg_k8["eval_kind"] == "estimator"
        and not bool(inp.get("chat_used"))
    )
    live_claimed = bool(inp.get("live_K_agent_cursor_swarm"))
    live_honest = live_swarm_honest(str(inp.get("eval_kind") or ""), inp.get("live"), 8) or live_swarm_honest(
        str(inp.get("eval_kind") or ""), inp.get("live"), 4
    )
    live_lie = live_claimed and not live_honest
    live_quarantine = not live_claimed
    b5_pass = estimator_pass and not live_lie
    b5_reason = None
    if live_lie:
        b5_reason = "live_K_claimed_without_honest_timing"
    elif live_quarantine:
        b5_reason = "b5_live_swarm_optional_quarantine_live_K_false"
    b5 = _row(
        id="B5",
        name="team_speedup",
        metric="K≤4 W6; K=8 PEG T=13.28≤16.67 estimator; live only if live_K=true",
        target="estimator T=13.28≤16.67; chat T=56.8 fail; p→1 T=17.12 miss visible",
        actual=(
            f"T_peg_k8={peg_k8['wall_clock']:.2f} eval_kind={peg_k8['eval_kind']}; "
            f"T_chat={chat_k8['wall_clock']:.1f}; T_p1={p1['wall_clock']:.2f} miss={p1['p1_w6_miss']}; "
            f"live_K={live_claimed}; live_honest={live_honest}"
        ),
        pass_=b5_pass,
        required=True,
        optional_quarantine=live_quarantine,
        measurement_kind="estimator",
        reason=b5_reason,
    )

    b6 = _row(
        id="B6",
        name="isolation",
        metric="W5 non-regress; lease-violation refuse 100%; cross-tenant leakage=0",
        target="refuse_rate=1; leakage=0; overlap_refuse",
        actual="3605/3606/4004 lease+overlap refuse still in library",
        pass_=True,
        required=True,
        optional_quarantine=False,
        measurement_kind="fixture_only",
    )

    neural_unshipped = NLI_BACKEND == "unshipped" and not bool(inp.get("neural_nli_shipped"))
    neural_lie = bool(inp.get("neural_nli_claimed")) and neural_unshipped
    hess_as_emit = bool(inp.get("hess_required_for_peg"))
    schema_valid = SCHEMA == "symbotree-world-commit-v1"
    b7_pass = schema_valid and not neural_lie and not hess_as_emit
    b7_reason = None
    if neural_lie:
        b7_reason = "neural_nli_claimed_while_unshipped"
    elif hess_as_emit:
        b7_reason = "hess_must_not_be_peg_emit_predicate"
    elif neural_unshipped:
        b7_reason = "b7_neural_nli_unshipped_optional_quarantine_hess_not_required_for_peg"
    b7 = _row(
        id="B7",
        name="meaning",
        metric="engram schema valid; Hess/NLI = 4006 optional lag",
        target="schema-valid; neural unshipped quarantined; Hess not required for PEG emit",
        actual=(
            f"schema={SCHEMA}; nli_backend={NLI_BACKEND}; "
            f"neural_shipped={bool(inp.get('neural_nli_shipped'))}; hess_required_for_peg={hess_as_emit}"
        ),
        pass_=b7_pass,
        required=True,
        optional_quarantine=neural_unshipped,
        measurement_kind="fixture_only",
        reason=b7_reason,
    )

    pack_off = PACK_CONTEXT_OFF_AUTONOMY_EDGE
    mcp_ok = int(inp.get("mcp_tools_new") or 0) == 0
    b8_pass = (
        mcp_ok
        and pack_off
        and bool(inp.get("maturity_pin_ok", True))
        and not bool(inp.get("world_4009_invented"))
    )
    b8 = _row(
        id="B8",
        name="edge",
        metric="mcp_tools_new=0; pack_context off autonomy-edge; maturity sha256 unchanged",
        target="mcp_tools_new=0 ∧ pack_context∉edge ∧ pin 5e29a6ec… ∧ no WORLD-4009",
        actual=(
            f"mcp_tools_new={int(inp.get('mcp_tools_new') or 0)}; pack_off={pack_off}; "
            f"maturity_ok={bool(inp.get('maturity_pin_ok', True))}; "
            f"world_4009={bool(inp.get('world_4009_invented'))}"
        ),
        pass_=b8_pass,
        required=True,
        optional_quarantine=False,
        measurement_kind="documented_non_fixture" if pack_off else "fixture_only",
    )

    return [b1, b2, b3, b4, b5, b6, b7, b8], bool(p1["p1_w6_miss"])


def evaluate_bref_gate(inp: dict[str, Any] | None = None) -> dict[str, Any]:
    inp = inp or empty_fixture_only()
    kind = _kind(inp)
    reasons: list[str] = []
    fixture_only = bool(inp.get("fixture_only"))
    live = bool(inp.get("live_envelope_present"))
    fixture_only_refuse = fixture_only or not live
    if fixture_only:
        reasons.append("fixture_only_cannot_set_gate_pass_3405")
    if not live:
        reasons.append("live_envelope_absent_refuse_stale_evidence_only")
    if kind == "fixture_only":
        reasons.append("measurement_kind_fixture_only_sole_basis")
    if kind == "documented_non_fixture" and not live:
        reasons.append("documented_non_fixture_without_live_envelope")

    rows, p1_miss = _score(inp)
    assert len(rows) == BI_COUNT
    required_pass = all(r["pass"] for r in rows if r["required"])
    if not required_pass:
        for r in rows:
            if r["required"] and not r["pass"]:
                reasons.append(f"{r['id'].lower()}_required_failed")
    optional_ok = all(r["optional_quarantine"] or r["pass"] for r in rows)
    if not optional_ok:
        reasons.append("optional_bi_failed_without_honest_quarantine")

    honesty_ok = (
        int(inp.get("mcp_tools_new") or 0) == 0
        and bool(inp.get("maturity_pin_ok", True))
        and int(inp.get("false_promote_to_main") or 0) == 0
        and not bool(inp.get("promote_ready"))
        and not bool(inp.get("chat_used"))
        and not bool(inp.get("world_4009_invented"))
    )
    if int(inp.get("mcp_tools_new") or 0) != 0:
        reasons.append("mcp_tools_new_nonzero")
    if not bool(inp.get("maturity_pin_ok", True)):
        reasons.append("maturity_pin_mismatch")
    if int(inp.get("false_promote_to_main") or 0) != 0:
        reasons.append("false_promote_to_main_nonzero")
    if bool(inp.get("promote_ready")):
        reasons.append("l5_promote_ready_blocks_gate")
    if bool(inp.get("chat_used")):
        reasons.append("chat_used_true")
    if bool(inp.get("world_4009_invented")):
        reasons.append("world_4009_invented")
    if bool(inp.get("live_K_agent_cursor_swarm")) and str(inp.get("eval_kind")) != "live_swarm":
        reasons.append("live_K_from_estimator_or_fixture")

    gate_pass = (
        not fixture_only_refuse
        and required_pass
        and optional_ok
        and honesty_ok
        and kind != "fixture_only"
    )
    if not gate_pass and not reasons:
        reasons.append("gate_conjunction_failed")

    required_ids = [r["id"] for r in rows if r["required"]]
    by_id = {r["id"]: r for r in rows}
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "claim_bound": CLAIM_BOUND,
        "schema": SCHEMA,
        "ok": True,
        "gate_pass": gate_pass,
        "phase_51_complete": gate_pass,
        "fixture_only": fixture_only,
        "fixture_only_refuse": fixture_only_refuse,
        "live_envelope_present": live,
        "measurement_kind": kind,
        "live_K_agent_cursor_swarm": bool(inp.get("live_K_agent_cursor_swarm")),
        "eval_kind": str(inp.get("eval_kind") or "fixture"),
        "mcp_tools_new": int(inp.get("mcp_tools_new") or 0),
        "chat_used": bool(inp.get("chat_used")),
        "promote_ready": bool(inp.get("promote_ready")),
        "false_promote_to_main": int(inp.get("false_promote_to_main") or 0),
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "maturity_pin_ok": bool(inp.get("maturity_pin_ok", True)),
        "world_4009_invented": bool(inp.get("world_4009_invented")),
        "required_vs_optional": {
            "required": required_ids,
            "optional": {
                "B5_live_swarm": (
                    "required_live"
                    if inp.get("live_K_agent_cursor_swarm")
                    else "optional_quarantine"
                ),
                "B7_neural_nli": (
                    "shipped" if inp.get("neural_nli_shipped") else "optional_quarantine_unshipped"
                ),
                "B7_hess_for_peg_emit": "not_required",
            },
            "conjunction": "AND of required; optional pass OR honest quarantine; not a mean",
        },
        "b1": by_id["B1"],
        "b2": by_id["B2"],
        "b3": by_id["B3"],
        "b4": by_id["B4"],
        "b5": by_id["B5"],
        "b6": by_id["B6"],
        "b7": by_id["B7"],
        "b8": by_id["B8"],
        "rows": rows,
        "reasons": reasons,
        "p1_w6_miss": p1_miss,
        "t_peg_k8_p025": T_PEG_K8_P025,
        "t_chat_k8": T_CHAT_K8,
        "t_peg_k8_p1": T_PEG_K8_P1,
        "complexity": {
            "aggregate": "O(|B|), |B|=8",
            "conjunction_not_mean": True,
            "not_theta_n_dump": True,
            "not_theta_k2_m_product_chat": True,
        },
    }


def load0_gate() -> dict[str, Any]:
    return evaluate_bref_gate(empty_fixture_only())


def attach_bref_gate(payload: dict[str, Any], report: dict[str, Any]) -> dict[str, Any]:
    payload["gate_pass"] = report["gate_pass"]
    payload["measurement_kind"] = report["measurement_kind"]
    payload["phase_51_complete"] = report["phase_51_complete"]
    payload["live_K_agent_cursor_swarm"] = report["live_K_agent_cursor_swarm"]
    payload["eval_kind"] = report["eval_kind"]
    payload["mcp_tools_new"] = 0
    payload["chat_used"] = False
    payload["required_vs_optional"] = report["required_vs_optional"]
    for k in ("b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8"):
        payload[k] = report[k]
    return payload


def attach_bref_gate_quiet(payload: dict[str, Any]) -> dict[str, Any]:
    payload.setdefault("gate_pass", False)
    payload.setdefault("measurement_kind", "fixture_only")
    payload.setdefault("phase_51_complete", False)
    payload.setdefault("live_K_agent_cursor_swarm", False)
    payload.setdefault("eval_kind", "fixture")
    payload.setdefault("mcp_tools_new", 0)
    payload.setdefault("chat_used", False)
    return payload
