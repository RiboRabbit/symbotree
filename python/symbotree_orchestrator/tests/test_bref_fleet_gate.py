"""WORLD-4008 BREF fleet KPI gate (LOAD=0)."""

from __future__ import annotations

import os

import pytest

from symbotree_orchestrator.bref_fleet_gate import (
    TICKET,
    attach_bref_gate,
    attach_bref_gate_quiet,
    empty_fixture_only,
    evaluate_bref_gate,
    load0_gate,
    private_plane_live_envelope,
    synthetic_live_proven,
)
from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.engram_ledger import SUMMARY_TOKEN_CAP, summarize_surgery
from symbotree_orchestrator.engram_meaning import check_engram_meaning, evidence_content_hash
from symbotree_orchestrator.fleet_kpi_gate import TICKET as W3608_TICKET
from symbotree_orchestrator.fleet_kpi_gate import empty_fixture_only as w3608_empty
from symbotree_orchestrator.fleet_kpi_gate import evaluate_fleet_gate
from symbotree_orchestrator.k_agent_eval import (
    T_CHAT_K8,
    T_PEG_K8_P025,
    T_PEG_K8_P1,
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


def test_fixture_only_cannot_set_gate_pass():
    r = load0_gate()
    assert r["gate_pass"] is False
    assert r["phase_51_complete"] is False
    assert r["fixture_only_refuse"] is True
    assert r["measurement_kind"] == "fixture_only"
    assert r["ticket"] == TICKET
    assert r["mcp_tools_new"] == 0
    assert r["chat_used"] is False
    assert r["phase_51_complete"] == r["gate_pass"]


def test_required_bi_rows():
    r = load0_gate()
    assert len(r["rows"]) == 8
    for i, row in enumerate(r["rows"], start=1):
        assert row["id"] == f"B{i}"
        assert row["metric"]
        assert row["target"]
        assert row["actual"]
        assert row["measurement_kind"]
        assert row["required"] is True
    assert r["b1"]["pass"] is True
    assert r["b4"]["pass"] is True
    assert r["b5"]["measurement_kind"] == "estimator"
    assert r["b5"]["optional_quarantine"] is True
    assert r["live_K_agent_cursor_swarm"] is False


def test_b5_live_false_estimator_labeled():
    assert live_swarm_honest("estimator", None, 8) is False
    est = evaluate(
        arm="peg",
        k=8,
        p=0.25,
        eval_kind="estimator",
        live={
            "k_agents": 8,
            "wall_clock": 13.28,
            "world_id": "world-4008-bref-gate",
            "session_id": "world-4008-bref-gate",
            "host_count": 8,
            "single_process_loop": False,
        },
        claimed_live=True,
    )
    assert est["live_K_agent_cursor_swarm"] is False
    assert est["eval_kind"] == "estimator"
    r = load0_gate()
    assert abs(r["t_peg_k8_p025"] - T_PEG_K8_P025) < 0.05
    assert "eval_kind=estimator" in r["b5"]["actual"]


def test_b7_optional_neural_quarantine():
    r = load0_gate()
    assert r["b7"]["pass"] is True
    assert r["b7"]["optional_quarantine"] is True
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


def test_p1_miss_visible_no_chat():
    r = load0_gate()
    assert r["p1_w6_miss"] is True
    assert abs(r["t_peg_k8_p1"] - T_PEG_K8_P1) < 0.05
    assert abs(r["t_chat_k8"] - T_CHAT_K8) < 0.05
    assert r["chat_used"] is False
    p1 = evaluate(arm="peg", k=8, p=1.0, eval_kind="estimator")
    assert p1["w6_pass"] is False
    assert p1["switches_to_chat"] is False
    chat = refuse_chat_protocol()
    assert chat["chat_used"] is False


def test_additive_parse():
    old = {"ok": True, "mode": "evolve", "never_reland": True}
    quiet = attach_bref_gate_quiet(old)
    assert quiet["gate_pass"] is False
    assert quiet["phase_51_complete"] is False
    stamped = attach_bref_gate(old, load0_gate())
    assert stamped["never_reland"] is True
    assert stamped["mcp_tools_new"] == 0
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
        world_id="world-4008-bref-gate",
    )
    assert team["mcp_tools_new"] == 0
    assert team["chat_used"] is False
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["j_estimate"] == 220.0
    assert job_a["land_emitted"] is False


def test_4007_units_not_mixed():
    k8 = evaluate(arm="peg", k=8, p=0.25, eval_kind="estimator")
    assert abs(k8["wall_clock"] - T_PEG_K8_P025) < 0.05
    assert k8["live_K_agent_cursor_swarm"] is False
    suite = load0_suite()
    assert all(r["live_K_agent_cursor_swarm"] is False for r in suite)
    gamma = 8.64
    assert abs(gamma / (0.6 * 8) - 1.8) < 0.01


def test_4004_peg_tau():
    assert PEG_TAU == 0
    pred = predict_all()
    assert pred["refuse_code"] == "predict_all_refused"
    p1 = p1_w6_honesty()
    assert p1["chat_used"] is False
    assert p1["expected_t"] == 17.12


def test_3608_not_aliased():
    w = evaluate_fleet_gate(w3608_empty())
    b = load0_gate()
    assert w["ticket"] == W3608_TICKET
    assert b["ticket"] == TICKET
    assert w["wi"][0]["id"] == "W1"
    assert b["b1"]["id"] == "B1"


def test_synthetic_live_conjunction_not_product():
    r = evaluate_bref_gate(synthetic_live_proven())
    assert r["gate_pass"] is True
    assert r["live_K_agent_cursor_swarm"] is False
    assert r["b5"]["optional_quarantine"] is True
    product = load0_gate()
    assert product["gate_pass"] is False
    assert product["phase_51_complete"] is False


def test_private_plane_live_envelope_passes_without_live_k():
    r = evaluate_bref_gate(private_plane_live_envelope())
    assert r["gate_pass"] is True
    assert r["phase_51_complete"] is True
    assert r["measurement_kind"] == "live"
    assert r["live_K_agent_cursor_swarm"] is False
    assert r["eval_kind"] == "estimator"
    assert r["b5"]["optional_quarantine"] is True
    assert r["b7"]["optional_quarantine"] is True
    assert r["world_4009_invented"] is False
    load0 = load0_gate()
    assert load0["gate_pass"] is False
    lie = private_plane_live_envelope()
    lie["live_K_agent_cursor_swarm"] = True
    lied = evaluate_bref_gate(lie)
    assert lied["gate_pass"] is False
    catalog = load_catalog()
    assert catalog.get("WORLD-4009") is None
    assert catalog.next_open(51) is None


def test_live_k_lie_and_neural_claim_fail():
    lie = synthetic_live_proven()
    lie["live_K_agent_cursor_swarm"] = True
    lie["eval_kind"] = "estimator"
    r = evaluate_bref_gate(lie)
    assert r["gate_pass"] is False
    nli = synthetic_live_proven()
    nli["neural_nli_claimed"] = True
    r2 = evaluate_bref_gate(nli)
    assert r2["gate_pass"] is False
    promo = synthetic_live_proven()
    promo["promote_ready"] = True
    assert evaluate_bref_gate(promo)["gate_pass"] is False


def test_catalog_4008_implemented_no_4009():
    catalog = load_catalog()
    assert catalog.get("WORLD-4008").status == "implemented"
    assert catalog.next_open(51) is None
    assert catalog.get("WORLD-4009") is None
    r = empty_fixture_only()
    assert r["world_4009_invented"] is False
