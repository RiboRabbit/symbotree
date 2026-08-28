"""WORLD-4007 Python eval harness (LOAD=0)."""

from __future__ import annotations

import os

import pytest

from symbotree_orchestrator.engram_ledger import SUMMARY_TOKEN_CAP, summarize_surgery
from symbotree_orchestrator.engram_meaning import check_engram_meaning, evidence_content_hash
from symbotree_orchestrator.k_agent_eval import (
    EVAL_TICKET,
    SOLO_JOB_A_GAMMA,
    T_CHAT_K8,
    T_PEG_K8_P025,
    T_PEG_K8_P1,
    W6_BOUND_PIN,
    attach_eval,
    attach_eval_quiet,
    evaluate,
    live_swarm_honest,
    load0_suite,
)
from symbotree_orchestrator.mission_compiler import compile_mission, compile_team
from symbotree_orchestrator.peg import PEG_TAU, p1_w6_honesty, predict_all, refuse_chat_protocol


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


def test_peg_k4_k8_w6_closed_form():
    k4 = evaluate(arm="peg", k=4, p=0.25, eval_kind="fixture")
    assert k4["arm"] == "peg"
    assert k4["k"] == 4
    assert k4["chat_used"] is False
    assert k4["live_K_agent_cursor_swarm"] is False
    assert k4["eval_kind"] == "fixture"
    assert k4["mcp_tools_new"] == 0
    assert k4["comm_tokens"] == 320
    assert k4["w6_pass"] is True
    k8 = evaluate(arm="peg", k=8, p=0.25, eval_kind="estimator")
    assert abs(k8["wall_clock"] - T_PEG_K8_P025) < 0.05
    assert abs(k8["w6_bound"] - W6_BOUND_PIN) < 0.02
    assert k8["w6_pass"] is True
    assert k8["live_K_agent_cursor_swarm"] is False
    assert k8["compiler_k8_not_3606_w6"] is True


def test_chat_k8_fails_w6_product_chat_unused():
    r = evaluate(arm="chat", k=8, eval_kind="estimator")
    assert abs(r["wall_clock"] - T_CHAT_K8) < 0.05
    assert r["w6_pass"] is False
    assert r["chat_used"] is False
    assert r["protocol_refused"] == "chat_protocol_forbidden"
    assert r["switches_to_chat"] is False
    chat = refuse_chat_protocol()
    assert chat["chat_used"] is False


def test_solo_job_a_beats_p1():
    r = evaluate(arm="solo_job_a", k=1, eval_kind="fixture", compile_tapes=True)
    assert r["solo_job_a_gamma"] == SOLO_JOB_A_GAMMA
    assert r["j_locate_edit"] == 220.0
    assert r["land_emitted"] is False
    assert r["solo_beats_p1_peg_k8"] is True
    p1 = evaluate(arm="peg", k=8, p=1.0, eval_kind="estimator")
    assert abs(p1["wall_clock"] - T_PEG_K8_P1) < 0.05
    assert p1["w6_pass"] is False
    assert SOLO_JOB_A_GAMMA < p1["wall_clock"]
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["j_estimate"] == 220.0
    assert job_a["land_emitted"] is False
    assert job_a["live_K_agent_cursor_swarm"] is False


def test_p1_does_not_switch_to_chat():
    r = evaluate(arm="peg", k=8, p=1.0, eval_kind="estimator")
    assert r["arm"] == "peg"
    assert r["w6_pass"] is False
    assert r["p1_w6_miss"] is True
    assert r["switches_to_chat"] is False
    assert r["chat_used"] is False


def test_eval_kind_cannot_fake_live_swarm():
    assert live_swarm_honest("estimator", None, 8) is False
    stuffed = {
        "k_agents": 8,
        "wall_clock": 13.28,
        "world_id": "world-4007-eval",
        "session_id": "world-4007-eval",
        "host_count": 8,
        "single_process_loop": False,
    }
    est = evaluate(
        arm="peg", k=8, p=0.25, eval_kind="estimator", live=stuffed, claimed_live=True
    )
    assert est["live_K_agent_cursor_swarm"] is False
    assert est["eval_kind"] == "estimator"
    loop = evaluate(
        arm="peg",
        k=4,
        eval_kind="live_swarm",
        live={
            "k_agents": 4,
            "wall_clock": 12.0,
            "world_id": "world-4007-eval",
            "session_id": "world-4007-eval",
            "host_count": 1,
            "single_process_loop": True,
        },
        claimed_live=True,
    )
    assert loop["live_K_agent_cursor_swarm"] is False


def test_additive_parse():
    old = {"ok": True, "mode": "evolve", "never_reland": True}
    quiet = attach_eval_quiet(old)
    assert quiet["eval_kind"] == "fixture"
    assert quiet["live_K_agent_cursor_swarm"] is False
    stamped = attach_eval(old, evaluate(arm="peg", k=4, eval_kind="fixture"))
    assert stamped["w6_pass"] is True
    assert stamped["chat_used"] is False
    team = compile_team(
        {
            "ok": True,
            "assignments": [
                {
                    "agent_id": "a-1",
                    "scope": "continent",
                    "target": "symbotree-daemon",
                    "score": 0.9,
                    "work_units": 1.0,
                    "playbook_job": "explore_unknown_crate",
                },
                {
                    "agent_id": "a-2",
                    "scope": "continent",
                    "target": "symbotree-decoder",
                    "score": 0.8,
                    "work_units": 1.0,
                    "playbook_job": "explore_unknown_crate",
                },
            ],
        },
        world_id="world-4007-eval",
    )
    assert team["mcp_tools_new"] == 0
    assert team["live_K_agent_cursor_swarm"] is False
    assert team["chat_used"] is False


def test_4004_peg_tau_and_predict_all():
    assert PEG_TAU == 0
    pred = predict_all()
    assert pred["refuse_code"] == "predict_all_refused"
    p1 = p1_w6_honesty()
    assert p1["chat_used"] is False
    assert p1["expected_t"] == 17.12


def test_4002_cap_and_4006_gold():
    summary, n, truncated = summarize_surgery(
        "parameterized_query", "RawSQLExecution", "crates/foo.rs"
    )
    assert not truncated
    assert n <= SUMMARY_TOKEN_CAP
    gold = evidence_content_hash(summary)
    m = check_engram_meaning(
        summary, h_node="h", path="crates/foo.rs", git_sha="sha", gold_content_hash=gold
    )
    assert m["meaning_refused"] is False
    hall = "the operator password was stored in the engram at 02:14 UTC"
    bad = check_engram_meaning(
        hall, h_node="h", path="crates/foo.rs", git_sha="sha", gold_content_hash=gold
    )
    assert bad["meaning_refused"] is True


def test_suite_honesty_and_ticket():
    assert EVAL_TICKET == "WORLD-4007"
    suite = load0_suite()
    assert all(r["live_K_agent_cursor_swarm"] is False for r in suite)
    assert all(r["chat_used"] is False for r in suite)
    assert all(r["mcp_tools_new"] == 0 for r in suite)
    arms = {r["arm"] for r in suite}
    assert arms == {"peg", "chat", "solo_job_a"}
