"""AGENT-3702 mission compiler unit tests."""

from __future__ import annotations

from symbotree_orchestrator.mission_compiler import (
    LAND_ON_KNOWN_DELTA_J_FLOOR,
    MATURITY_SHA256_PIN,
    UNLOCK_ENV,
    ci_gate_report,
    compile_mission,
    mcp_mission_refuse,
    run_scripted_eval,
)


def test_golden_allowlist_from_names():
    r = compile_mission("edit allowlist.rs::from_names")
    assert r["ok"] is True
    assert r["playbook_id"] == "locate_edit_known_symbol"
    assert r["land_emitted"] is False
    assert r["next_calls"][0]["tool"] == "query_ast_node"
    assert r["next_calls"][0]["arguments"]["name"] == "from_names"
    assert r["next_calls"][1]["tool"] == "pack_context"
    assert r["next_calls"][1]["arguments"]["mode"] == "edit"
    assert r["j_estimate"] == 220.0
    assert r["mcp_tools_new"] == 0
    assert "NAV" not in r["mission_steps"]


def test_blank_goal_refuse():
    r = compile_mission("   ")
    assert r["ok"] is False
    assert r["refuse_code"] == "goal_blank"


def test_force_playbook_and_land_hard_fail():
    r = compile_mission("status check", force_playbook="closed_loop_status")
    assert r["ok"] is True
    assert r["playbook_id"] == "closed_loop_status"

    bad = compile_mission(
        "edit allowlist.rs::from_names",
        force_playbook="explore_unknown_crate",
    )
    assert bad["ok"] is False
    assert bad["refuse_code"] == "land_on_known_symbol"
    assert bad["j_estimate"] >= 220.0 + LAND_ON_KNOWN_DELTA_J_FLOOR


def test_stub_not_yet():
    r = compile_mission("x", force_playbook="novel_splice")
    assert r["ok"] is False
    assert r["refuse_code"] == "playbook_stub_not_yet"


def test_scripted_eval_gates():
    report = run_scripted_eval()
    assert report["land_skip_rate"] == 1.0
    assert report["first_call_optimal_rate"] >= 0.95
    assert report["follow_rate"] >= 0.90
    assert report["known_symbol_j_equals_bare_query_edit"] is True
    assert report["gate_pass"] is True
    assert report["mcp_tools_new"] == 0


def test_mcp_refuse_and_ci_gate(tmp_path, monkeypatch):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    refuse = mcp_mission_refuse(tmp_path)
    assert refuse["ok"] is False
    assert refuse["refuse_code"] == "mission_mcp_locked"
    assert refuse["mcp_tools_new"] == 0
    report = ci_gate_report(tmp_path)
    assert report["ok"] is True
    assert report["maturity_sha256_pin"] == MATURITY_SHA256_PIN
    assert report["mcp_tools_new"] == 0
