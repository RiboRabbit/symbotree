"""AGENT-3703 mission compiler + J harness unit tests."""

from __future__ import annotations

from symbotree_orchestrator.mission_compiler import (
    _PLAYBOOKS,
    LAND_ON_KNOWN_DELTA_J_FLOOR,
    MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS,
    TICKET,
    UNLOCK_ENV,
    ci_gate_report,
    compile_mission,
    harness_optimal_beats_naive,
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
    assert r["ticket"] == TICKET == "AGENT-3703"


def test_locate_only_initiation():
    r = compile_mission("locate symbol allowlist.rs::from_names")
    assert r["ok"] is True
    assert r["playbook_id"] == "locate_known_symbol"
    assert r["land_emitted"] is False
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["tool"] == "query_ast_node"


def test_sast_heal_resume_shapes():
    sast = compile_mission("run sast scan on known file", path="samples/intent/raw_sql.c")
    assert sast["playbook_id"] == "sast_known_file"
    assert sast["next_calls"][0]["tool"] == "run_sast_scan"
    assert sast["land_emitted"] is False

    heal = compile_mission("drain heal queue")
    assert heal["playbook_id"] == "heal_queue_drain"
    assert heal["next_calls"][0]["tool"] == "list_heal_queue"

    resume = compile_mission("resume null-delta evolve since H(S)")
    assert resume["playbook_id"] == "resume_null_delta"
    assert resume["next_calls"][0]["arguments"]["mode"] == "evolve"
    assert resume["land_emitted"] is False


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
    r = compile_mission("x", force_playbook="mutate_via_template")
    assert r["ok"] is False
    assert r["refuse_code"] == "playbook_stub_not_yet"


def test_novel_splice_full():
    r = compile_mission("splice please", force_playbook="novel_splice")
    assert r["ok"] is True
    assert r["playbook_id"] == "novel_splice"
    assert r["playbook_maturity"] == "full"
    assert r["next_calls"][0]["tool"] == "query_ast_node"
    assert any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert r["mcp_tools_new"] == 0
    assert r["land_emitted"] is False




def test_non_ast_adapt_full():
    r = compile_mission("rfc6902 json patch", force_playbook="non_ast_adapt")
    assert r["ok"] is True
    assert r["playbook_id"] == "non_ast_adapt"
    assert r["playbook_maturity"] == "full"
    assert any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert any("media_patch" in (c.get("arguments") or {}) for c in r["next_calls"])
    assert r["land_emitted"] is False
    assert r["mcp_tools_new"] == 0


def test_scheduled_e_infinity_soak_full():
    r = compile_mission(
        "scheduled coverage soak to cum_hub_cov floor",
        force_playbook="scheduled_e_infinity_soak",
        world_id="mission-3708",
    )
    assert r["ok"] is True
    assert r["playbook_id"] == "scheduled_e_infinity_soak"
    assert r["playbook_maturity"] == "full"
    assert r["land_emitted"] is True
    assert r["mcp_tools_new"] == 0
    roam = [
        c
        for c in r["next_calls"]
        if c["tool"] == "pack_context"
        and (c.get("arguments") or {}).get("mode") == "roam"
    ]
    assert len(roam) == 7
    assert any(
        "soak_force_unseen" in ((c.get("arguments") or {}).get("focus") or [])
        for c in roam
    )
    known = compile_mission("edit allowlist.rs::from_names")
    assert known["playbook_id"] == "locate_edit_known_symbol"
    assert known["land_emitted"] is False


def test_verify_on_apply_full():
    r = compile_mission(
        "verify bundle fail-closed on apply", force_playbook="verify_on_apply"
    )
    assert r["ok"] is True
    assert r["playbook_id"] == "verify_on_apply"
    assert r["playbook_maturity"] == "full"
    assert any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert r["land_emitted"] is False
    assert r["mcp_tools_new"] == 0
    known = compile_mission("edit allowlist.rs::from_names")
    assert known["playbook_id"] == "locate_edit_known_symbol"


def test_greenfield_inject_full():
    r = compile_mission(
        "create new module under sandbox", force_playbook="greenfield_inject"
    )
    assert r["ok"] is True
    assert r["playbook_id"] == "greenfield_inject"
    assert r["playbook_maturity"] == "full"
    assert any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert r["land_emitted"] is False
    assert r["mcp_tools_new"] == 0


def test_scripted_eval_gates():
    report = run_scripted_eval()
    assert report["land_skip_rate"] == 1.0
    assert report["first_call_optimal_rate"] >= 0.95
    assert report["follow_rate"] >= 0.90
    assert report["known_symbol_j_equals_bare_query_edit"] is True
    assert report["gate_pass"] is True
    assert report["mcp_tools_new"] == 0


def test_harness_optimal_beats_naive():
    h = harness_optimal_beats_naive()
    assert h["ok"] is True
    assert h["known_symbol"]["gamma"] >= 6.0
    assert h["explore"]["gamma"] >= 1.5
    assert h["suite_median_gamma"] >= 2.0
    assert h["suite_median_gamma_without_heavy_roam"] >= 2.0
    assert h["heavy_roam_flips_median"] is False
    assert h["land_on_known_regression"]["caught_by_harness"] is True
    assert abs(h["known_symbol"]["gamma"] - 1900.0 / 220.0) < 1e-9


def test_catalog_bound_and_mcp_refuse(tmp_path, monkeypatch):
    assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS
    assert len(_PLAYBOOKS) >= 14
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    refuse = mcp_mission_refuse(tmp_path)
    assert refuse["ok"] is False
    assert refuse["refuse_code"] == "mission_mcp_locked"
    assert refuse["mcp_tools_new"] == 0
    report = ci_gate_report(tmp_path)
    assert report["ok"] is True
    assert report["maturity_sha256_pin"] == MATURITY_SHA256_PIN
    assert report["mcp_tools_new"] == 0
    assert report["harness_optimal_beats_naive"]["ok"] is True
