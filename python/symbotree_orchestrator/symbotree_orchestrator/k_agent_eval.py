"""WORLD-4007 K-agent PEG vs chat vs solo eval harness (not an MCP tool).

Mirrors crates/symbotree-daemon/src/k_agent_eval.rs.

Closed form (frozen WORLD-4001 / 4004 constants; LOAD=0):

    E[C_PEG] = K p s e, p=0.25, s=4, e=80
    C_chat   = K(K-1)m, m=400
    T(K)     = 12 + C/500
    W6 bound = solo/(0.6K) = 10/0.6 ≈ 16.67  (work-unit model)

PEG K=8 p=0.25: T=13.28 ≤ 16.67 pass
Chat K=8:          T=56.8  fail
PEG K=8 p=1:       T=17.12 > 16.67 miss

Job A Γ=8.64 is a J-ratio (1900/220), not Amdahl T. Compared to
T_p1=17.12 as required; 8.64/(0.6*8)=1.8 is NOT the W6 bound.

live_K_agent_cursor_swarm is true iff a real multi-client Cursor swarm
was timed. Estimator / fixture / compile_team / LOAD=0 / single-process
loop cannot set it.
"""

from __future__ import annotations

from typing import Any

from .bref_estimator import JOB_A_GAMMA, c_chat, c_peg, wall_clock_with_comm
from .mission_compiler import compile_mission, compile_team
from .peg import PEG_TAU, refuse_chat_protocol

EVAL_TICKET = "WORLD-4007"
EVAL_EPIC = "WORLD-4000"
EVAL_CLAIM_BOUND = (
    "peg_vs_chat_vs_solo_w6_honest_eval_kind_live_swarm_not_from_estimator"
)
SOLO_JOB_A_GAMMA = JOB_A_GAMMA  # 8.64
SOLO_JOB_A_J = 220.0
SUPPORTED_K_3606 = (2, 4)
MCP_TOOLS_NEW = 0
T_PEG_K8_P025 = 13.28
T_CHAT_K8 = 56.8
T_PEG_K8_P1 = 17.12
W6_BOUND_PIN = 16.67
SCHEMA = "symbotree-world-commit-v1"


def live_swarm_honest(
    eval_kind: str,
    live: dict[str, Any] | None,
    k: int,
) -> bool:
    if eval_kind != "live_swarm":
        return False
    if not live:
        return False
    wid = str(live.get("world_id") or "").strip()
    sid = str(live.get("session_id") or "").strip()
    try:
        wall = float(live.get("wall_clock") or 0.0)
    except (TypeError, ValueError):
        return False
    return (
        not bool(live.get("single_process_loop"))
        and bool(wid)
        and bool(sid)
        and int(live.get("k_agents") or 0) == k
        and int(live.get("k_agents") or 0) >= 2
        and int(live.get("host_count") or 0) >= 2
        and wall > 0.0
    )


def evaluate(
    *,
    arm: str,
    k: int,
    p: float = 0.25,
    eval_kind: str = "estimator",
    live: dict[str, Any] | None = None,
    compile_tapes: bool = False,
    claimed_live: bool = False,
) -> dict[str, Any]:
    """One arm. claimed_live is ignored unless live_swarm_honest holds."""
    del claimed_live  # honesty law, not caller flag
    live_flag = live_swarm_honest(eval_kind, live, k)
    kind = "live_swarm" if live_flag else (
        "estimator" if eval_kind == "live_swarm" else eval_kind
    )
    compiler_k8 = k == 8 and not live_flag
    protocol_refused = None
    land_emitted = False
    j_locate: float | None = None

    if arm == "peg":
        comm = c_peg(k, p)
        wc = wall_clock_with_comm(k, comm)
        wall, bound, w6_pass = wc["wall_clock"], wc["bound_0_6K"], wc["meets_0_6K"]
        if live_flag and live is not None:
            wall = float(live["wall_clock"])
            w6_pass = wall <= bound + 1e-9
    elif arm == "chat":
        refuse_chat_protocol()
        comm = float(c_chat(k))
        wc = wall_clock_with_comm(k, comm)
        wall, bound, w6_pass = wc["wall_clock"], wc["bound_0_6K"], wc["meets_0_6K"]
        protocol_refused = "chat_protocol_forbidden"
    elif arm == "solo_job_a":
        comm = 0.0
        wc = wall_clock_with_comm(8, 0.0)
        bound = wc["bound_0_6K"]
        wall = SOLO_JOB_A_GAMMA
        w6_pass = wall <= bound + 1e-9
        p = 0.25
        if compile_tapes:
            reply = compile_mission("edit allowlist.rs::from_names")
            land_emitted = bool(reply.get("land_emitted"))
            j_locate = reply.get("j_estimate")
        else:
            j_locate = SOLO_JOB_A_J
    else:
        raise ValueError(f"unknown arm {arm}")

    t_p1 = wall_clock_with_comm(8, c_peg(8, 1.0))["wall_clock"]
    tapes = 0
    plan_ok = None
    refuse_code = None
    if compile_tapes and arm != "solo_job_a":
        if k in SUPPORTED_K_3606:
            from .task_orchestrator import plan_fixture

            plan = plan_fixture(k)
            plan_ok = bool(plan.get("ok"))
            team = compile_team(plan, world_id="world-4007-eval")
            tapes = len(team.get("playbooks") or [])
            if not team.get("ok"):
                refuse_code = team.get("refuse_code")
        elif k == 8 and not live_flag:
            assignments = [
                {
                    "agent_id": f"world-4007-eval-{i+1}",
                    "scope": "continent",
                    "target": name,
                    "score": 1.0 - i * 0.01,
                    "work_units": 1.0,
                    "playbook_job": "explore_unknown_crate",
                }
                for i, name in enumerate(
                    [
                        "symbotree-daemon",
                        "symbotree-decoder",
                        "symbotree-engine",
                        "symbotree-cache",
                        "symbotree-stream",
                        "symbotree-core",
                        "symbotree-parser",
                        "symbotree-instrument",
                    ]
                )
            ]
            plan = {"ok": True, "assignments": assignments}
            team = compile_team(
                plan, allow_compiler_k8=True, world_id="world-4007-eval"
            )
            plan_ok = True
            tapes = len(team.get("playbooks") or [])
            if not team.get("ok"):
                refuse_code = team.get("refuse_code")
    elif compile_tapes and arm == "solo_job_a":
        tapes = 1
        plan_ok = True

    return {
        "ok": refuse_code is None,
        "ticket": EVAL_TICKET,
        "epic": EVAL_EPIC,
        "arm": arm,
        "k": k,
        "wall_clock": wall,
        "w6_bound": bound,
        "w6_pass": bool(w6_pass),
        "live_K_agent_cursor_swarm": live_flag,
        "eval_kind": kind,
        "mcp_tools_new": MCP_TOOLS_NEW,
        "chat_used": False,
        "comm_tokens": comm,
        "p": p,
        "solo_job_a_gamma": SOLO_JOB_A_GAMMA,
        "land_emitted": land_emitted,
        "j_locate_edit": j_locate,
        "compiler_k8_not_3606_w6": compiler_k8,
        "supported_k_3606": list(SUPPORTED_K_3606),
        "refuse_code": refuse_code,
        "protocol_refused": protocol_refused,
        "solo_beats_p1_peg_k8": SOLO_JOB_A_GAMMA < t_p1,
        "p1_w6_miss": t_p1 > W6_BOUND_PIN - 0.01,
        "switches_to_chat": False,
        "schema": SCHEMA,
        "claim_bound": EVAL_CLAIM_BOUND,
        "plan_ok": plan_ok,
        "tapes_compiled": tapes,
        "peg_tau": PEG_TAU,
        "pack_context_mode_invented": False,
        "chat_bus_shipped": False,
    }


def load0_suite() -> list[dict[str, Any]]:
    return [
        evaluate(arm="peg", k=4, p=0.25, eval_kind="fixture"),
        evaluate(arm="peg", k=8, p=0.25, eval_kind="estimator"),
        evaluate(arm="chat", k=8, eval_kind="estimator"),
        evaluate(arm="solo_job_a", k=1, eval_kind="fixture", compile_tapes=True),
        evaluate(arm="peg", k=8, p=1.0, eval_kind="estimator"),
    ]


def attach_eval(payload: dict[str, Any], report: dict[str, Any]) -> dict[str, Any]:
    out = dict(payload)
    out["eval_kind"] = report.get("eval_kind", "fixture")
    out["w6_pass"] = report.get("w6_pass")
    out["live_K_agent_cursor_swarm"] = bool(report.get("live_K_agent_cursor_swarm"))
    out["mcp_tools_new"] = 0
    out["chat_used"] = False
    return out


def attach_eval_quiet(payload: dict[str, Any]) -> dict[str, Any]:
    out = dict(payload)
    out.setdefault("eval_kind", "fixture")
    out["live_K_agent_cursor_swarm"] = False
    out.setdefault("mcp_tools_new", 0)
    out.setdefault("chat_used", False)
    return out
