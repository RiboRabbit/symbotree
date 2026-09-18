"""AGENT-3703 mission compiler + J harness unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.mission_compiler import (
    _FACE_PERSONA_FINGERPRINTS,
    _PLAYBOOKS,
    COMPREHEND_PACK_J,
    COMPREHEND_R1B_J,
    LAND_HUB_FLOOR_TOKENS,
    LAND_ON_KNOWN_DELTA_J_FLOOR,
    LOVABILITY_MIN_RATE,
    MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS,
    PHASE_BOUNDARY_COMPACT_HINT,
    PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    TICKET,
    UNLOCK_ENV,
    ci_gate_report,
    compile_mission,
    compile_prompt_ir,
    compile_team,
    harness_optimal_beats_naive,
    matcher_fingerprint,
    mcp_mission_refuse,
    playbook_fingerprint_rows,
    playbook_fingerprints_match_sidecar,
    run_lovability_eval,
    run_scripted_eval,
    run_self_evolution_eval,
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


def test_mutate_via_template_full():
    r = compile_mission("x", force_playbook="mutate_via_template")
    assert r["ok"] is True
    assert r["playbook_id"] == "mutate_via_template"
    assert r["playbook_maturity"] == "full"
    assert r["j_estimate"] == 270.0
    assert any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert r["land_emitted"] is False
    auto = compile_mission("apply parameterized_query template")
    assert auto["playbook_id"] == "mutate_via_template"
    known_mut = compile_mission(
        "parameterized_query on samples/intent/raw_sql.rs::RawSQLExecution"
    )
    assert known_mut["playbook_id"] == "mutate_via_template"
    assert known_mut["land_emitted"] is False
    known = compile_mission("edit allowlist.rs::from_names")
    assert known["playbook_id"] == "locate_edit_known_symbol"
    assert known["j_estimate"] == 220.0
    sql_helper = compile_mission(
        "parameterize SQL helper",
        path=".symbotree/fixtures/raw_sql.c",
        name="execute_query",
    )
    assert sql_helper["playbook_id"] == "locate_edit_known_symbol"
    heal_kind = compile_mission("apply heal_off_by_one template")
    assert heal_kind["playbook_id"] == "mutate_via_template"
    heal_known = compile_mission(
        "heal_off_by_one on samples/intent/off_by_one.rs::loop_bound"
    )
    assert heal_known["playbook_id"] == "mutate_via_template"
    assert heal_known["next_calls"][2]["arguments"]["replacement_kind"] == "heal_off_by_one"


def test_comprehend_intent_explores_instead_of_refuse_or_mut():
    how = compile_mission(
        "How does the mission compiler SelectPlaybook and emit next_calls"
    )
    assert how["ok"] is True
    assert how["playbook_id"] == "explore_unknown_crate"
    assert how["land_emitted"] is True
    kind_in_docs = compile_mission(
        "Understand the fluency feature including parameterized_query rails"
    )
    assert kind_in_docs["playbook_id"] == "comprehend_known_file"
    assert kind_in_docs["land_emitted"] is False
    assert kind_in_docs["j_estimate"] == 80.0
    known_docs = compile_mission("understand allowlist.rs::from_names")
    assert known_docs["playbook_id"] == "locate_known_symbol"
    assert known_docs["land_emitted"] is False
    assert known_docs["j_estimate"] == 130.0
    assert known_docs["next_calls"][0]["tool"] == "query_ast_node"
    assert known_docs["next_calls"][1]["arguments"]["mode"] == "comprehend"
    edit_docs = compile_mission("edit and understand allowlist.rs::from_names")
    assert edit_docs["playbook_id"] == "locate_edit_known_symbol"
    assert edit_docs["j_estimate"] == 220.0
    improve = compile_mission("Can we improve the fluency feature in symbotree")
    assert improve["ok"] is True
    assert improve["playbook_id"] == "comprehend_known_file"
    assert improve["land_emitted"] is False
    assert improve["j_estimate"] == 80.0
    assert (
        improve["next_calls"][0]["arguments"]["path"]
        == "crates/symbotree-daemon/src/mission_compiler.rs"
    )
    file_how = compile_mission(
        "how does crates/symbotree-daemon/src/mission_compiler.rs work"
    )
    assert file_how["playbook_id"] == "comprehend_known_file"
    assert file_how["land_emitted"] is False
    assert file_how["j_estimate"] == 80.0
    assert file_how["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert (
        file_how["next_calls"][0]["arguments"]["path"]
        == "crates/symbotree-daemon/src/mission_compiler.rs"
    )
    read_known = compile_mission("read allowlist.rs::from_names")
    assert read_known["playbook_id"] == "locate_known_symbol"
    assert read_known["j_estimate"] == 130.0
    assert read_known["next_calls"][1]["arguments"]["mode"] == "comprehend"
    improve_known = compile_mission(
        "improve crates/symbotree-daemon/src/mission_compiler.rs::initiation_matches"
    )
    assert improve_known["playbook_id"] == "locate_edit_known_symbol"
    compare = compile_mission("compare locate_edit and mutate_via_template")
    assert compare["playbook_id"] == "explore_unknown_crate"
    mut_file = compile_mission("parameterized_query on samples/intent/raw_sql.rs")
    assert mut_file["playbook_id"] == "mutate_via_template"
    nav_file = compile_mission("navigate path to platform.rs continent")
    assert nav_file["playbook_id"] == "world_navigate"
    heavy_file = compile_mission(
        "heavy roam explore roam world.rs outlier T=853"
    )
    assert heavy_file["playbook_id"] == "heavy_roam_explore"


def test_ponytail_implement_reuse_before_mut():
    r = compile_mission("implement via ponytail")
    assert r["ok"] is True
    assert r["playbook_id"] == "ponytail_implement"
    assert r["playbook_maturity"] == "full"
    assert r["j_estimate"] == 240.0
    assert r["next_calls"][0]["tool"] == "query_ast_node"
    assert r["next_calls"][1]["arguments"]["mode"] == "comprehend"
    assert not any(c["tool"] == "execute_ast_surgery" for c in r["next_calls"])
    assert r["land_emitted"] is False
    assert r["mcp_tools_new"] == 0
    yagni = compile_mission("yagni shortest working diff")
    assert yagni["playbook_id"] == "ponytail_implement"
    known = compile_mission("implement via ponytail on allowlist.rs::from_names")
    assert known["playbook_id"] == "ponytail_implement"
    assert known["land_emitted"] is False
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["j_estimate"] == 220.0
    edit_pony = compile_mission("edit allowlist.rs::from_names via ponytail")
    assert edit_pony["playbook_id"] == "locate_edit_known_symbol"
    mut_kind = compile_mission("apply parameterized_query template")
    assert mut_kind["playbook_id"] == "mutate_via_template"
    improve = compile_mission("Can we improve the fluency feature in symbotree")
    assert improve["playbook_id"] == "comprehend_known_file"
    benefits = compile_mission(
        "upgrade prompting fluency by integrating ponytail repo powered capabilities and benefits"
    )
    assert benefits["playbook_id"] == "comprehend_known_file"
    assert benefits["land_emitted"] is False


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
    assert report["follow_rate"] >= 0.95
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


def test_fluency_3717_bind_edit_from_query_reply():
    r = compile_mission(
        "edit allowlist.rs::from_names",
        last_reply={
            "ok": True,
            "hash": "a" * 64,
            "node_id": 42,
            "matches": [{"hash": "a" * 64, "node_id": 42, "name": "from_names"}],
        },
    )
    assert r["ok"] is True
    assert r["continued"] is True
    assert r["continuation_kind"] == "bind_edit"
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["tool"] == "pack_context"
    assert r["next_calls"][0]["arguments"]["mode"] == "edit"
    assert r["next_calls"][0]["arguments"]["hash"] == "a" * 64
    assert r["next_calls"][0]["arguments"]["node_id"] == 42
    assert r["land_emitted"] is False
    assert r["j_estimate"] == 20.0
    assert r["mcp_tools_new"] == 0
    assert r["playbook_id"] == "locate_edit_known_symbol"


def test_fluency_3717_narrow_clamp_and_same_payload():
    r = compile_mission(
        "explore unknown crate atlas",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "paths": ["a.rs", "b.rs", "c.rs"],
                "threshold": 80,
            },
        },
        last_reply={
            "ok": True,
            "clamped": True,
            "mode": "comprehend",
            "paths": ["a.rs", "b.rs", "c.rs"],
            "threshold": 80,
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "narrow_clamp"
    assert len(r["next_calls"][0]["arguments"]["paths"]) == 1
    same = compile_mission(
        "explore unknown crate atlas",
        last_call={
            "tool": "pack_context",
            "arguments": {"mode": "comprehend", "path": "a.rs", "threshold": 95},
        },
        last_reply={
            "ok": True,
            "clamped": True,
            "mode": "comprehend",
            "path": "a.rs",
            "threshold": 95,
        },
    )
    assert same["ok"] is False
    assert same["refuse_code"] == "same_payload_retry"
    assert same["next_calls"] == []


def test_fluency_3717_context_loss_and_recovery_hint():
    loss = compile_mission(
        "explore unknown crate atlas",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "threshold": 80,
            },
        },
        last_reply={
            "ok": True,
            "context_loss": True,
            "mode": "comprehend",
            "path": "crates/symbotree-daemon/src/allowlist.rs",
            "threshold": 80,
        },
    )
    assert loss["ok"] is True
    assert loss["continuation_kind"] == "lower_threshold"
    assert loss["next_calls"][0]["arguments"]["threshold"] == 60.0
    rec = compile_mission(
        "explore unknown crate atlas",
        last_reply={
            "ok": False,
            "refuse_code": "query_name_blank",
            "recovery_hint": {
                "next_call": {
                    "tool": "query_ast_node",
                    "arguments": {
                        "path": "crates/symbotree-daemon/src/allowlist.rs",
                        "name": "from_names",
                    },
                }
            },
        },
    )
    assert rec["ok"] is True
    assert rec["continuation_kind"] == "recovery_hint"
    assert rec["next_calls"][0]["tool"] == "query_ast_node"


def test_fluency_3717_job_a_unchanged_and_product_ask_explores():
    golden = compile_mission("edit allowlist.rs::from_names")
    assert golden["continued"] is False
    assert golden["j_estimate"] == 220.0
    assert len(golden["next_calls"]) == 2
    improve = compile_mission("improve fluency: compile recovery next_call")
    assert improve["ok"] is True
    assert improve["playbook_id"] == "comprehend_known_file"
    assert improve["land_emitted"] is False
    land = compile_mission(
        "edit allowlist.rs::from_names",
        last_reply={
            "ok": False,
            "refuse_code": "land_budget_floor",
            "recovery_hint": {
                "next_call": {
                    "tool": "pack_context",
                    "arguments": {"mode": "land", "budget_tokens": 3600, "world_id": "w"},
                }
            },
        },
    )
    assert land["ok"] is False
    assert land["refuse_code"] == "land_on_known_symbol"


def test_fluency_3718_named_miss_comprehends_not_unbound_edit():
    r = compile_mission(
        "heal_off_by_one samples/heal-queue/known_bug.rs",
        last_call={
            "tool": "query_ast_node",
            "arguments": {
                "name": "RawSQLExecution",
                "path": "samples/heal-queue/known_bug.rs",
            },
        },
        last_reply={
            "ok": True,
            "not_found": True,
            "match_count": 0,
            "name": "RawSQLExecution",
            "path": "samples/heal-queue/known_bug.rs",
            "tool": "query_ast_node",
            "recovery_hint": {
                "next_call": {
                    "name": "<known_symbol>",
                    "path": "samples/heal-queue/known_bug.rs",
                    "tool": "query_ast_node",
                }
            },
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "named_miss"
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["tool"] == "pack_context"
    assert r["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert r["next_calls"][0]["arguments"]["path"] == "samples/heal-queue/known_bug.rs"
    assert "hash" not in r["next_calls"][0]["arguments"]
    assert r["land_emitted"] is False
    assert r["j_estimate"] == 20.0
    assert r["mcp_tools_new"] == 0


def test_fluency_3718_advance_kind_not_bind_edit():
    r = compile_mission(
        "closed loop status",
        last_call={"tool": "list_promote_status", "arguments": {}},
        last_reply={
            "ok": True,
            "main_untouched": True,
            "promote_ready": False,
            "tool": "list_promote_status",
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "advance"
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["tool"] == "run_closed_loop"
    assert r["next_calls"][0]["arguments"]["dry_run"] is True
    assert r["land_emitted"] is False
    assert r["j_estimate"] == 20.0


def test_fluency_3720_mcp_land_clamped_advances_to_bound_roam():
    r = compile_mission(
        "explain how the atlas works",
        last_reply={
            "tool": "pack_context",
            "mode": "land",
            "ok": True,
            "clamped": True,
            "world_id": "mission-3702",
            "hubs": [{"path": "crates/symbotree-daemon/src/mission_compiler.rs"}],
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "advance"
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["arguments"]["mode"] == "roam"
    assert r["next_calls"][0]["arguments"]["focus"] == [
        "crates/symbotree-daemon/src/mission_compiler.rs"
    ]
    assert "threshold" not in r["next_calls"][0]["arguments"]
    assert r["land_emitted"] is False


def test_fluency_3720_mcp_roam_advances_to_comprehend_read():
    r = compile_mission(
        "explain how the atlas works",
        last_reply={
            "tool": "pack_context",
            "mode": "roam",
            "ok": True,
            "world_id": "mission-3702",
            "focus": ["crates/symbotree-daemon/src/mission_compiler.rs"],
            "patch": [{"path": "crates/symbotree-daemon/src/mission_compiler.rs"}],
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "advance"
    assert len(r["next_calls"]) == 1
    assert r["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert (
        r["next_calls"][0]["arguments"]["path"]
        == "crates/symbotree-daemon/src/mission_compiler.rs"
    )
    assert r["land_emitted"] is False


def test_fluency_3720_how_are_you_using_explores():
    r = compile_mission("How are you using the symbotree")
    assert r["ok"] is True
    assert r["playbook_id"] == "explore_unknown_crate"
    assert r["land_emitted"] is True


def test_fluency_3720_explore_roam_focus_is_source_file():
    r = compile_mission(
        "explain how the atlas works",
        last_reply={
            "tool": "pack_context",
            "mode": "land",
            "ok": True,
            "world_id": "mission-3702",
            "hubs": [{"path": "crates/symbotree-cache/src/lib.rs"}],
        },
    )
    assert r["ok"] is True
    assert r["continuation_kind"] == "advance"
    focus = r["next_calls"][0]["arguments"]["focus"][0]
    assert focus == "crates/symbotree-cache/src/lib.rs"


def test_fluency_3721_product_term_lexicon_binds_file():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    platform = "crates/symbotree-daemon/src/platform.rs"
    fluency = compile_mission("Can we improve the fluency feature in symbotree")
    assert fluency["playbook_id"] == "comprehend_known_file"
    assert fluency["j_estimate"] == 80.0
    assert fluency["land_emitted"] is False
    assert fluency["next_calls"][0]["arguments"]["path"] == compiler
    unknown = compile_mission("Can we improve the frobnicator")
    assert unknown["playbook_id"] == "explore_unknown_crate"
    assert unknown["land_emitted"] is True
    pack = compile_mission("how does pack_context work")
    assert pack["playbook_id"] == "comprehend_known_file"
    assert pack["next_calls"][0]["arguments"]["path"] == platform
    toolset = compile_mission("how does the toolset work")
    assert toolset["playbook_id"] == "comprehend_known_file"
    assert toolset["j_estimate"] == COMPREHEND_R1B_J
    assert toolset["next_calls"] == []
    assert toolset["recovery_hint"]["action"] == "r1b_cheap_first"
    assert toolset["recovery_hint"]["path"] == (
        "crates/symbotree-toolset/src/lib.rs"
    )
    assert toolset["prompt_ir"]["lexicon_term"] == "toolset"
    assert toolset["mcp_tools_new"] == 0
    ctxpack = compile_mission("explain ctxpack session accounting")
    assert ctxpack["next_calls"][0]["arguments"]["path"] == platform
    playbook = compile_mission("what is a playbook in this compiler")
    assert playbook["next_calls"][0]["arguments"]["path"] == compiler
    explicit = compile_mission(
        "how does crates/symbotree-cache/src/lib.rs fluency notes work"
    )
    assert explicit["next_calls"][0]["arguments"]["path"] == (
        "crates/symbotree-cache/src/lib.rs"
    )
    job_a = compile_mission(
        "improve crates/symbotree-daemon/src/mission_compiler.rs::initiation_matches"
    )
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["j_estimate"] == 220.0
    mut_kind = compile_mission("apply parameterized_query template")
    assert mut_kind["playbook_id"] == "mutate_via_template"
    nav = compile_mission("navigate fluency continent")
    assert nav["playbook_id"] == "world_navigate"
    embedded = compile_mission(
        "read docs/project-files/16-agent-fluency/FLUENCY.md overview"
    )
    assert embedded["playbook_id"] == "explore_unknown_crate"
    assert embedded["land_emitted"] is True


def test_fluency_3721_prompt_ir_golden():
    golden_path = (
        Path(__file__).resolve().parents[3]
        / "docs/project-files/16-agent-fluency/AGENT-3721-prompt-ir-golden.json"
    )
    rows = json.loads(golden_path.read_text())
    assert len(rows) >= 30
    for row in rows:
        ir = compile_prompt_ir(row["goal"])
        assert ir == row["ir"], row["goal"]
    improve = compile_mission("Can we improve the fluency feature in symbotree")
    assert improve["prompt_ir"]["lexicon_term"] == "fluency"
    assert improve["prompt_ir"]["mode"] == "Explore"
    assert improve["playbook_id"] == "comprehend_known_file"


def test_fluency_3740_connect_trace_query_then_travel():
    connect = compile_mission("how does foo connect to bar")
    assert connect["playbook_id"] == "world_navigate"
    assert connect["land_emitted"] is False
    assert connect["mcp_tools_new"] == 0
    assert connect["prompt_ir"]["signals"]["graph_path"] is True
    assert [c["tool"] for c in connect["next_calls"]] == [
        "query_ast_node",
        "query_ast_node",
        "pack_context",
    ]
    assert connect["next_calls"][0]["arguments"]["name"] == "foo"
    assert connect["next_calls"][1]["arguments"]["name"] == "bar"
    assert connect["next_calls"][2]["arguments"]["mode"] == "travel"
    assert connect["next_calls"][2]["arguments"]["from"] == "foo"
    assert connect["next_calls"][2]["arguments"]["to"] == "bar"
    assert "world_id" not in connect["next_calls"][2]["arguments"]

    trace = compile_mission("trace foo to bar")
    assert trace["next_calls"][2]["arguments"]["mode"] == "travel"
    assert trace["land_emitted"] is False

    between = compile_mission("path between a.rs::caller and b.rs::foo")
    assert between["playbook_id"] == "world_navigate"
    assert between["land_emitted"] is False
    assert between["next_calls"][0]["arguments"]["path"] == "a.rs"
    assert between["next_calls"][1]["arguments"]["path"] == "b.rs"
    assert between["next_calls"][2]["arguments"]["from"] == "a.rs::caller"
    assert between["next_calls"][2]["arguments"]["to"] == "b.rs::foo"


def test_fluency_3740_connect_trace_does_not_steal():
    how = compile_mission("how does foo work")
    assert how["playbook_id"] == "explore_unknown_crate"
    assert not (how.get("prompt_ir") or {}).get("signals", {}).get("graph_path")

    explain = compile_mission("explain pack_context")
    assert explain["playbook_id"] == "comprehend_known_file"
    assert explain["next_calls"][0]["arguments"]["mode"] == "comprehend"

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"

    mut_kind = compile_mission("apply parameterized_query template")
    assert mut_kind["playbook_id"] == "mutate_via_template"

    ponytail = compile_mission("implement via ponytail")
    assert ponytail["playbook_id"] == "ponytail_implement"
    assert ponytail["next_calls"][1]["arguments"]["mode"] == "comprehend"

    council = compile_mission("how should we architect the next fluency rail")
    assert council["playbook_id"] == "council_design"

    search = compile_mission("search for from_names")
    assert search["playbook_id"] == "locate_known_symbol"

    nav = compile_mission("navigate fluency continent")
    assert nav["playbook_id"] == "world_navigate"
    assert nav["land_emitted"] is True
    assert nav["next_calls"][0]["arguments"]["mode"] == "land"
    assert not nav["prompt_ir"]["signals"].get("graph_path")


def test_fluency_3740_prompt_ir_sidecar_golden():
    golden_path = (
        Path(__file__).resolve().parents[3]
        / "docs/project-files/16-agent-fluency/AGENT-3740-prompt-ir-golden.json"
    )
    rows = json.loads(golden_path.read_text())
    assert len(rows) >= 3
    for row in rows:
        ir = compile_prompt_ir(row["goal"])
        assert ir == row["ir"], row["goal"]
        assert ir["signals"]["graph_path"] is True
        assert ir["world_navigate"] is False


def test_fluency_3740_continuation_binds_travel():
    goal = "how does foo connect to bar"
    init = compile_mission(goal)
    assert init["next_calls"][0]["arguments"]["name"] == "foo"
    after_q1 = compile_mission(
        goal,
        last_call=init["next_calls"][0],
        last_reply={
            "ok": True,
            "tool": "query_ast_node",
            "name": "foo",
            "path": "samples/world-4011/a.rs",
            "match_count": 1,
            "matches": [{"name": "foo", "hash": "aa", "node_id": 1}],
        },
    )
    assert after_q1["continuation_kind"] == "advance"
    assert len(after_q1["next_calls"]) == 1
    assert after_q1["next_calls"][0]["tool"] == "query_ast_node"
    assert after_q1["next_calls"][0]["arguments"]["name"] == "bar"
    assert after_q1["land_emitted"] is False

    after_q2 = compile_mission(
        goal,
        last_call=init["next_calls"][1],
        last_reply={
            "ok": True,
            "tool": "query_ast_node",
            "name": "bar",
            "path": "samples/world-4011/b.rs",
            "match_count": 1,
            "matches": [{"name": "bar", "hash": "bb", "node_id": 2}],
        },
    )
    assert after_q2["continuation_kind"] == "advance"
    assert len(after_q2["next_calls"]) == 1
    assert after_q2["next_calls"][0]["tool"] == "pack_context"
    assert after_q2["next_calls"][0]["arguments"]["mode"] == "travel"
    assert after_q2["next_calls"][0]["arguments"]["from"] == "foo"
    assert after_q2["next_calls"][0]["arguments"]["to"] == "bar"
    assert after_q2["land_emitted"] is False
    assert "H_node" not in after_q2["next_calls"][0]["arguments"]["from"]


def test_fluency_3740_named_miss_comprehends_not_inferred_travel():
    miss = compile_mission(
        "how does foo connect to bar",
        last_call={"tool": "query_ast_node", "arguments": {"name": "foo"}},
        last_reply={
            "ok": True,
            "not_found": True,
            "tool": "query_ast_node",
            "name": "foo",
            "path": "samples/world-4011/c.rs",
            "match_count": 0,
            "matches": [],
        },
    )
    assert miss["continuation_kind"] == "named_miss"
    assert miss["next_calls"][0]["tool"] == "pack_context"
    assert miss["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert miss["next_calls"][0]["arguments"]["path"] == "samples/world-4011/c.rs"

    ambig = compile_mission(
        "how does foo connect to bar",
        last_call={"tool": "query_ast_node", "arguments": {"name": "foo"}},
        last_reply={
            "ok": True,
            "tool": "query_ast_node",
            "name": "foo",
            "path": "samples/world-4011/c.rs",
            "match_count": 2,
            "matches": [
                {"name": "foo", "hash": "aa", "node_id": 1},
                {"name": "foo", "hash": "bb", "node_id": 2},
            ],
        },
    )
    assert ambig["continuation_kind"] == "named_miss"
    assert ambig["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert ambig["next_calls"][0]["arguments"].get("mode") != "travel"


def test_fluency_3741_first_compile_face_has_no_compact_hint():
    job_a = compile_mission("edit allowlist.rs::from_names")
    mut = compile_mission("apply parameterized_query template")
    pony = compile_mission("implement via ponytail")
    council = compile_mission("how should we architect the next fluency rail")
    connect = compile_mission("how does foo connect to bar")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert mut["playbook_id"] == "mutate_via_template"
    assert pony["playbook_id"] == "ponytail_implement"
    assert council["playbook_id"] == "council_design"
    assert connect["playbook_id"] == "world_navigate"
    assert connect["next_calls"][2]["arguments"]["mode"] == "travel"
    for reply in (job_a, mut, pony, council, connect):
        next_move = reply["face"]["next_move_plain"]
        assert PHASE_BOUNDARY_COMPACT_HINT not in next_move
        assert "/compact" not in next_move
        assert reply["mcp_tools_new"] == 0
    assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS


def test_fluency_3741_connect_trace_advance_keeps_query_two():
    goal = "how does foo connect to bar"
    init = compile_mission(goal)
    after_q1 = compile_mission(
        goal,
        last_call=init["next_calls"][0],
        last_reply={
            "ok": True,
            "tool": "query_ast_node",
            "name": "foo",
            "path": "samples/world-4011/a.rs",
            "match_count": 1,
            "matches": [{"name": "foo", "hash": "aa", "node_id": 1}],
            "tokens_per_goal": 9000,
            "would_have_raw_tokens": 12000,
        },
    )
    assert after_q1["continuation_kind"] == "advance"
    assert after_q1["next_calls"][0]["tool"] == "query_ast_node"
    assert after_q1["next_calls"][0]["arguments"]["name"] == "bar"
    next_move = after_q1["face"]["next_move_plain"]
    assert "query_ast_node" in next_move
    assert "name=bar" in next_move
    assert PHASE_BOUNDARY_COMPACT_HINT not in next_move

    after_q2 = compile_mission(
        goal,
        last_call=init["next_calls"][1],
        last_reply={
            "ok": True,
            "tool": "query_ast_node",
            "name": "bar",
            "path": "samples/world-4011/b.rs",
            "match_count": 1,
            "matches": [{"name": "bar", "hash": "bb", "node_id": 2}],
            "tokens_per_goal": 9000,
            "would_have_raw_tokens": 12000,
        },
    )
    assert after_q2["continuation_kind"] == "advance"
    assert after_q2["next_calls"][0]["arguments"]["mode"] == "travel"
    assert PHASE_BOUNDARY_COMPACT_HINT not in after_q2["face"]["next_move_plain"]


def _council_design_done(last_reply: dict) -> dict:
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    return compile_mission(
        "how should we architect the next fluency rail",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
            },
        },
        last_reply=last_reply,
    )


def test_fluency_3741_done_with_hot_meters_emits_compact_hint():
    done = _council_design_done(
        {
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": False,
            "context_loss": False,
            "tokens_per_goal": 1436,
            "would_have_raw_tokens": 56987,
        }
    )
    assert done["continuation_kind"] == "done"
    assert done["next_calls"] == []
    assert done["mcp_tools_new"] == 0
    next_move = done["face"]["next_move_plain"]
    recovery = done["face"]["recovery_plain"]
    assert next_move.startswith("Stop. No next tool call.")
    assert PHASE_BOUNDARY_COMPACT_HINT in next_move
    assert PHASE_BOUNDARY_COMPACT_HINT in recovery
    assert done["recovery_hint"]["phase_boundary_compact"] is True
    assert "/compact" not in next_move
    assert "host compact" not in next_move.lower()
    assert "/compact" not in recovery


def test_fluency_3741_done_without_meters_has_no_compact_hint():
    done = _council_design_done(
        {
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": False,
            "context_loss": False,
        }
    )
    assert done["continuation_kind"] == "done"
    assert done["face"]["next_move_plain"] == "Stop. No next tool call."
    assert done["recovery_hint"].get("phase_boundary_compact") is not True
    assert PHASE_BOUNDARY_COMPACT_HINT not in (done["face"]["recovery_plain"] or "")


def test_fluency_3741_done_below_bound_has_no_compact_hint():
    done = _council_design_done(
        {
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": False,
            "context_loss": False,
            "tokens_per_goal": 7999,
            "would_have_raw_tokens": 100,
        }
    )
    assert done["continuation_kind"] == "done"
    assert done["face"]["next_move_plain"] == "Stop. No next tool call."


def test_fluency_3721_council_design_does_not_steal():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    design = compile_mission("how should we architect the next fluency rail")
    assert design["playbook_id"] == "council_design"
    assert design["j_estimate"] == 90.0
    assert design["land_emitted"] is False
    assert len(design["next_calls"]) == 1
    assert design["next_calls"][0]["tool"] == "pack_context"
    assert design["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert design["next_calls"][0]["arguments"]["path"] == compiler
    assert all(c["tool"] != "execute_ast_surgery" for c in design["next_calls"])
    assert design["prompt_ir"]["mode"] == "Design"
    assert design["prompt_ir"]["comprehend"] is False

    unbound = compile_mission("how should we architect the next frobnicator rail")
    assert unbound["playbook_id"] == "explore_unknown_crate"
    assert unbound["land_emitted"] is True

    implement = compile_mission("implement council_design")
    assert implement["playbook_id"] == "ponytail_implement"
    assert implement["j_estimate"] == 240.0

    understand = compile_mission("understand council_design")
    assert understand["playbook_id"] == "explore_unknown_crate"
    assert understand["playbook_id"] != "council_design"
    assert understand["playbook_id"] != "ponytail_implement"

    review = compile_mission("understand the design of fluency")
    assert review["playbook_id"] == "comprehend_known_file"
    assert review["j_estimate"] == 80.0

    improve_design = compile_mission("improve the design of fluency")
    assert improve_design["playbook_id"] == "comprehend_known_file"
    assert improve_design["j_estimate"] == 80.0

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["j_estimate"] == 220.0

    named = compile_mission("how should we architect allowlist.rs::from_names")
    assert named["playbook_id"] == "council_design"
    assert named["j_estimate"] == 90.0
    assert named["next_calls"][0]["tool"] == "query_ast_node"
    assert named["next_calls"][1]["tool"] == "pack_context"
    assert named["next_calls"][1]["arguments"]["mode"] == "comprehend"
    assert all(c["tool"] != "execute_ast_surgery" for c in named["next_calls"])

    mut_kind = compile_mission("design parameterized_query template")
    assert mut_kind["playbook_id"] == "mutate_via_template"


def test_fluency_3731_negated_implement_does_not_steal():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    council = compile_mission(
        "how should we architect the next fluency rail; do not implement"
    )
    assert council["playbook_id"] == "council_design"
    assert council["j_estimate"] == 90.0
    assert council["prompt_ir"]["mode"] == "Design"
    assert council["prompt_ir"]["ponytail"] is False
    assert council["next_calls"][0]["arguments"]["path"] == compiler
    assert all(c["tool"] != "execute_ast_surgery" for c in council["next_calls"])

    never = compile_mission(
        "how should we architect the next fluency rail, never implement"
    )
    assert never["playbook_id"] == "council_design"
    assert never["prompt_ir"]["ponytail"] is False

    dont = compile_mission(
        "how should we architect the next fluency rail, don't implement"
    )
    assert dont["playbook_id"] == "council_design"
    assert dont["prompt_ir"]["ponytail"] is False

    read = compile_mission("what are the benefits of pack_context; do not implement")
    assert read["playbook_id"] == "comprehend_known_file"
    assert read["prompt_ir"]["mode"] == "Read"
    assert read["playbook_id"] != "ponytail_implement"

    unbound = compile_mission(
        "how should we architect the next frobnicator rail; do not implement"
    )
    assert unbound["playbook_id"] == "explore_unknown_crate"

    explicit = compile_mission("implement the fluency rail")
    assert explicit["playbook_id"] == "ponytail_implement"
    assert explicit["j_estimate"] == 240.0

    yagni = compile_mission("yagni shortest working diff; do not implement")
    assert yagni["playbook_id"] == "ponytail_implement"

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"


def test_fluency_3732_explore_land_meets_hub_floor_or_skips_when_bound():
    r = compile_mission("How are you using the symbotree")
    assert r["ok"] is True
    assert r["playbook_id"] == "explore_unknown_crate"
    assert r["land_emitted"] is True
    land = next(
        c
        for c in r["next_calls"]
        if (c.get("arguments") or {}).get("mode") == "land"
    )
    budget = land["arguments"]["budget_tokens"]
    assert budget >= LAND_HUB_FLOOR_TOKENS
    assert budget != 3600
    for c in r["next_calls"]:
        if (c.get("arguments") or {}).get("mode") == "roam":
            focus = ((c.get("arguments") or {}).get("focus") or [""])[0]
            assert "source_FILE_not_directory" not in focus
            assert not str(focus).startswith("<")
            assert str(focus).endswith(".rs")

    bound = compile_mission(
        "explore atlas",
        path="crates/symbotree-daemon/src/world.rs",
        force_playbook="explore_unknown_crate",
    )
    assert bound["ok"] is True
    assert bound["land_emitted"] is False
    assert bound["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert bound["next_calls"][0]["arguments"]["path"] == (
        "crates/symbotree-daemon/src/world.rs"
    )

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["land_emitted"] is False
    assert job_a["playbook_id"] == "locate_edit_known_symbol"


def test_fluency_3732_zero_hub_land_does_not_roam_peg():
    r = compile_mission(
        "explain how the atlas works",
        last_reply={
            "tool": "pack_context",
            "mode": "land",
            "ok": True,
            "world_id": "mission-3702",
            "hubs": [],
            "budget_tokens": 3600,
        },
    )
    assert r["ok"] is False
    assert r["refuse_code"] == "continuation_unavailable"
    for c in r["next_calls"]:
        focus = ((c.get("arguments") or {}).get("focus") or [""])[0]
        assert "source_FILE_not_directory" not in str(focus)
        assert not str(focus).startswith("<")

    with_hub = compile_mission(
        "explain how the atlas works",
        last_reply={
            "tool": "pack_context",
            "mode": "land",
            "ok": True,
            "world_id": "mission-3702",
            "hubs": [{"path": "crates/symbotree-cache/src/lib.rs"}],
        },
    )
    assert with_hub["ok"] is True
    assert with_hub["next_calls"][0]["arguments"]["mode"] == "roam"
    assert with_hub["next_calls"][0]["arguments"]["focus"][0] == (
        "crates/symbotree-cache/src/lib.rs"
    )


def test_fluency_3733_r1b_cheap_first_small_file_does_not_pack():
    small = "crates/symbotree-engine/src/constrained/mod.rs"
    r = compile_mission(f"how does {small} work")
    assert r["ok"] is True
    assert r["playbook_id"] == "comprehend_known_file"
    assert r["j_estimate"] == COMPREHEND_R1B_J
    assert r["j_estimate"] != COMPREHEND_PACK_J
    assert r["next_calls"] == []
    assert r["recovery_hint"]["action"] == "r1b_cheap_first"
    assert r["recovery_hint"]["path"] == small
    move = r["face"]["next_move_plain"]
    assert "Raw-read" in move and small in move
    assert "pack_context mode=comprehend" not in move
    assert r["land_emitted"] is False
    assert r["mcp_tools_new"] == 0
    assert "CTXPACK-1802 R1b" in (r.get("stop_when") or "")


def test_fluency_3733_second_file_follow_up_large_still_pack():
    small = "crates/symbotree-engine/src/constrained/mod.rs"
    other = "crates/symbotree-quant/src/lib.rs"
    large = "crates/symbotree-daemon/src/mission_compiler.rs"

    big = compile_mission(f"how does {large} work")
    assert big["playbook_id"] == "comprehend_known_file"
    assert big["j_estimate"] == COMPREHEND_PACK_J
    assert big["next_calls"][0]["tool"] == "pack_context"
    assert big["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert big["next_calls"][0]["arguments"]["path"] == large
    assert big["recovery_hint"]["action"] != "r1b_cheap_first"

    two = compile_mission(f"how does {small} and {other} work")
    assert two["playbook_id"] == "comprehend_known_file"
    assert two["j_estimate"] == COMPREHEND_PACK_J
    assert two["next_calls"][0]["tool"] == "pack_context"
    assert two["next_calls"][0]["arguments"]["mode"] == "comprehend"
    assert two["recovery_hint"]["action"] != "r1b_cheap_first"

    first = compile_mission(f"how does {small} work")
    assert first["recovery_hint"]["action"] == "r1b_cheap_first"
    follow = compile_mission(
        f"how does {small} work",
        last_reply=first,
    )
    assert follow["ok"] is True
    assert any(
        c["tool"] == "pack_context"
        and (c.get("arguments") or {}).get("mode") == "comprehend"
        for c in follow["next_calls"]
    )
    assert follow["recovery_hint"]["action"] != "r1b_cheap_first"

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["land_emitted"] is False


def test_fluency_3733_schema_prefix_bytes_unchanged():
    here = Path(__file__).resolve()
    bench = None
    for p in [here, *here.parents]:
        cand = p / "crates" / "symbotree-stream" / "src" / "benchmark.rs"
        if cand.is_file():
            bench = cand
            break
    assert bench is not None
    text = bench.read_text(encoding="utf-8")
    assert "This prefix is intentionally identical across every request" in text
    assert "<<<STREAM_BODY>>>" in text
    assert "CACHE_LINE_080" in text


def test_fluency_3721_council_to_ponytail_continuation():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    council_call = {
        "tool": "pack_context",
        "arguments": {
            "mode": "comprehend",
            "path": compiler,
            "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
        },
    }
    council_reply = {
        "tool": "pack_context",
        "mode": "comprehend",
        "ok": True,
        "path": compiler,
        "clamped": False,
        "context_loss": False,
    }
    done = compile_mission(
        "how should we architect the next fluency rail",
        last_call=council_call,
        last_reply=council_reply,
    )
    assert done["ok"] is True
    assert done["playbook_id"] == "council_design"
    assert done["continuation_kind"] == "done"
    assert done["next_calls"] == []
    assert done["recovery_hint"]["upgrade_path"] == "ponytail_implement"

    handoff = compile_mission(
        "implement the fluency rail we just designed",
        last_call=council_call,
        last_reply=council_reply,
    )
    assert handoff["ok"] is True
    assert handoff["playbook_id"] == "ponytail_implement"
    assert handoff["continuation_kind"] == "advance"
    assert handoff["next_calls"][0]["tool"] == "query_ast_node"
    assert all(c["tool"] != "execute_ast_surgery" for c in handoff["next_calls"])
    assert handoff["land_emitted"] is False

    fresh = compile_mission("implement the fluency rail we just designed")
    assert fresh["playbook_id"] == "ponytail_implement"
    assert fresh["j_estimate"] == 240.0

    pony_done = compile_mission(
        "implement the fluency rail we just designed",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3719 Ponytail: reuse check before Mut; never land; never surgery-first.",
            },
        },
        last_reply=council_reply,
    )
    assert pony_done["playbook_id"] == "ponytail_implement"
    assert pony_done["continuation_kind"] == "done"
    assert pony_done["next_calls"] == []

    same = compile_mission(
        "how should we architect the next fluency rail",
        last_call=council_call,
        last_reply={
            "ok": False,
            "refuse_code": "demo",
            "recovery_hint": {
                "next_call": {
                    "tool": "pack_context",
                    "arguments": {
                        "mode": "comprehend",
                        "path": compiler,
                        "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
                    },
                }
            },
        },
    )
    assert same["refuse_code"] == "same_payload_retry"
    assert same["continuation_kind"] == "same_payload_retry"
    assert same["next_calls"] == []

    init = compile_mission("how should we architect the next fluency rail")
    assert init["recovery_hint"]["upgrade_path"] == "ponytail_implement"


def _k2_plan(prefix: str = "world-4005"):
    return {
        "ok": True,
        "assignments": [
            {
                "agent_id": f"{prefix}-1",
                "scope": "continent",
                "target": "symbotree-daemon",
                "score": 0.95,
                "work_units": 10.0,
                "playbook_job": "explore_unknown_crate",
            },
            {
                "agent_id": f"{prefix}-2",
                "scope": "continent",
                "target": "symbotree-decoder",
                "score": 0.90,
                "work_units": 10.0,
                "playbook_job": "explore_unknown_crate",
            },
        ],
        "overlap_refuse": False,
        "empty_score_set": False,
    }


def test_world_4005_k2_team_compile_job_a_and_peg_hint():
    plan = _k2_plan()
    r = compile_team(
        plan,
        goals=[
            {
                "agent_id": "world-4005-1",
                "goal": "edit crates/symbotree-daemon/src/allowlist.rs::from_names",
            },
            {"agent_id": "world-4005-2", "goal": "explore unknown crate atlas"},
        ],
        peg_focus_hints=["crates/symbotree-decoder/src/lib.rs"],
        world_id="world-4005-team",
    )
    assert r["ok"] is True
    assert r["team_k"] == 2
    assert r["chat_used"] is False
    assert r["mcp_tools_new"] == 0
    assert r["b5_live_swarm_claimed"] is False
    assert r["follow_rate"] >= 0.95
    a1, a2 = r["playbooks"]
    assert a1["playbook_id"] == "locate_edit_known_symbol"
    assert a1["j_estimate"] == 220.0
    assert a1["land_emitted"] is False
    assert a1["q_tiebreak_applied"] is False
    assert a2["playbook_id"] == "explore_unknown_crate"
    assert a2["peg_focus_bound"] is True
    roam = next(
        c
        for c in a2["next_calls"]
        if c["tool"] == "pack_context" and c["arguments"].get("mode") == "roam"
    )
    assert roam["arguments"]["focus"] == ["crates/symbotree-decoder/src/lib.rs"]
    old = compile_mission("edit allowlist.rs::from_names")
    assert "team_k" not in old
    assert old["mcp_tools_new"] == 0


def test_world_4005_overlap_and_out_of_lease_refuse():
    ov = _k2_plan("ov")
    ov["overlap_refuse"] = True
    ov["ok"] = False
    ov["refuse_reason"] = "overlap_refuse"
    r = compile_team(ov, goals=[])
    assert r["ok"] is False
    assert r["refuse_code"] == "overlap_refuse"
    assert r["playbooks"] == []
    assert r["chat_used"] is False

    plan = _k2_plan("ol")
    r2 = compile_team(
        plan,
        goals=[
            {"agent_id": "ol-1", "goal": "explore unknown crate atlas"},
            {"agent_id": "ol-2", "goal": "edit allowlist.rs::from_names"},
        ],
    )
    assert r2["ok"] is False
    assert r2["refuse_code"] == "out_of_lease_next_calls"
    assert r2["playbooks"][1]["next_calls"] == []


def test_world_4005_mut_substring_does_not_steal():
    r = compile_mission("please parameterize the SQL helper")
    assert r["playbook_id"] != "mutate_via_template"
    mut = compile_mission("apply parameterized_query template")
    assert mut["playbook_id"] == "mutate_via_template"
    assert mut["j_estimate"] == 270.0
    heal = compile_mission("apply heal_off_by_one template")
    assert heal["playbook_id"] == "mutate_via_template"
    assert heal["playbook_id"] != "heal_queue_drain"


def test_lexicon_search_sast_verify_slash_and_checklist():
    world = compile_mission("what is the world field")
    assert world["playbook_id"] == "comprehend_known_file"
    assert world["land_emitted"] is False
    assert world["next_calls"][0]["arguments"]["path"] == (
        "crates/symbotree-daemon/src/world.rs"
    )
    assert world["checklist"] == world["mission_steps"]

    unknown = compile_mission("Can we improve the frobnicator")
    assert unknown["playbook_id"] == "explore_unknown_crate"
    assert unknown["land_emitted"] is True

    search = compile_mission("search the repo for from_names")
    assert search["playbook_id"] == "locate_known_symbol"
    assert search["land_emitted"] is False
    assert search["next_calls"][0]["arguments"]["name"] == "from_names"
    assert "path" not in search["next_calls"][0]["arguments"]

    sec = compile_mission(
        "security-review crates/symbotree-daemon/src/allowlist.rs"
    )
    assert sec["playbook_id"] == "sast_known_file"
    assert sec["land_emitted"] is False

    simplify = compile_mission("/simplify the helper")
    assert simplify["playbook_id"] == "ponytail_implement"
    assert simplify["land_emitted"] is False

    plan = compile_mission("/plan the fluency compiler")
    assert plan["playbook_id"] == "council_design"
    assert plan["land_emitted"] is False

    implement = compile_mission(
        "implement yagni shortest-diff helper for fluency"
    )
    assert implement["playbook_id"] == "ponytail_implement"
    assert implement["j_estimate"] == 240.0

    verify = compile_mission("verify this")
    assert verify["playbook_id"] == "verify_on_apply"
    assert verify["land_emitted"] is False

    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"


def test_fluency_3722_face_envelope_first_party():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    design = compile_mission("how should we architect the next fluency rail")
    assert design["playbook_id"] == "council_design"
    assert design["j_estimate"] == 90.0
    assert all(c["tool"] not in ("face", "execute_ast_surgery") for c in design["next_calls"])
    face = design["face"]
    assert face["name"] == "Fluency"
    assert face["role"] == "compiler_colleague"
    assert face["shape"] == "plain"
    assert "pack_context" in face["next_move_plain"]
    assert "comprehend" in face["next_move_plain"]
    assert compiler in face["next_move_plain"]
    assert face["upgrade_path"] == "ponytail_implement"
    assert face["next_move_markup"] is None
    assert face["lower"]["technique"] == "htn"
    assert face["lower"]["method"] == "council_design"
    assert face["lower"]["primitives"][0] == "pack_context"
    assert face["lower"]["cheaper_if"] is None

    unbound = compile_mission("How self evolution recipe works?")
    assert unbound["playbook_id"] == "explore_unknown_crate"
    assert unbound["face"]["lower"]["technique"] == "htn"
    assert unbound["face"]["lower"]["method"] == "explore_unknown_crate"
    assert "lexicon FILE" in (unbound["face"]["lower"]["cheaper_if"] or "")
    dumped = json.dumps(face).lower()
    for banned in (
        "act as claude",
        "act as devin",
        "you are chatgpt",
        "openai system prompt",
        *_FACE_PERSONA_FINGERPRINTS,
    ):
        assert banned not in dumped

    xml = compile_mission("how should we architect fluency xml tool schema")
    assert xml["playbook_id"] == "council_design"
    assert xml["j_estimate"] == 90.0
    assert xml["face"]["shape"] == "xml_shaped"
    assert xml["face"]["next_move_markup"].startswith("<next_call>")
    assert xml["face"]["next_move_markup"].endswith("</next_call>")

    skill = compile_mission("implement the fluency skill helper")
    assert skill["playbook_id"] == "ponytail_implement"
    assert skill["j_estimate"] == 240.0
    assert all(c["tool"] != "execute_ast_surgery" for c in skill["next_calls"])
    assert skill["face"]["shape"] == "skill_first"
    assert "symbotree-mission-compiler" in skill["face"]["next_move_markup"]

    done = compile_mission(
        "how should we architect the next fluency rail",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
            },
        },
        last_reply={
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": compiler,
            "clamped": False,
            "context_loss": False,
        },
    )
    assert done["continuation_kind"] == "done"
    assert done["next_calls"] == []
    assert done["face"]["next_move_plain"] == "Stop. No next tool call."
    assert len(_PLAYBOOKS) == 20
    assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS


def test_fluency_3722_face_refuses_adviser_personas():
    assert len(_PLAYBOOKS) == 20
    assert all("adviser" not in p["id"] and "advisor" not in p["id"] for p in _PLAYBOOKS)
    for goal in (
        "how should we design fluency given a five-adviser decision council addition",
        "help me decide between shipping and waiting",
    ):
        reply = compile_mission(goal)
        dumped = json.dumps(reply.get("face") or {}).lower()
        for banned in _FACE_PERSONA_FINGERPRINTS:
            assert banned not in dumped, (goal, banned)
        assert reply.get("playbook_id") != "five_adviser_council"


def test_fluency_3722_lovability_suite_gate():
    report = run_lovability_eval()
    assert report["gate_pass"] is True, report
    assert report["f15_compile_first"] >= LOVABILITY_MIN_RATE
    assert report["f16_unmissable_next"] >= LOVABILITY_MIN_RATE
    assert report["f17_recovery_playbook"] == 1.0
    assert report["f18_cheap_first_stream"] >= LOVABILITY_MIN_RATE
    assert report["mcp_tools_new"] == 0
    assert report["playbook_count"] == 20
    assert report["fixture_count"] >= 20


def test_fluency_3722_self_evolution_runbook_loop():
    report = run_self_evolution_eval()
    assert report["gate_pass"] is True, report
    assert report["design_council"] is True
    assert report["council_done"] is True
    assert report["implement_ponytail"] is True
    assert report["implement_surgery_first"] is False
    assert report["fresh_implement_without_council"] is True
    assert report["verify_on_apply"] is True
    assert report["soak_scheduled"] is True
    assert report["face_fingerprint_clean"] is True
    assert report["lexicon_design_ok"] is True
    assert report["lexicon_implement_ok"] is True
    assert report["lexicon_file_count"] == 5
    assert report["mcp_tools_new"] == 0
    assert report["playbook_count"] == 20
    assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS


def _agent_3742_sidecar() -> dict:
    repo = Path(__file__).resolve().parents[3]
    text = (repo / PLAYBOOKS_FINGERPRINT_SIDECAR_REL).read_text(encoding="utf-8")
    return json.loads(text)


def test_fluency_3742_playbooks_fingerprint_sidecar():
    sidecar = _agent_3742_sidecar()
    assert sidecar["ticket"] == "AGENT-3742"
    assert sidecar["catalog_size"] == 20
    assert len(_PLAYBOOKS) == 20
    assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS
    assert playbook_fingerprints_match_sidecar(sidecar)
    live = playbook_fingerprint_rows()
    assert {row["id"] for row in live} == {p["id"] for p in _PLAYBOOKS}
    for row in live:
        assert row["fingerprint"]
        assert "allowlist.rs" not in row["fingerprint"]
        assert "from_names" not in row["fingerprint"]
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["next_calls"][0]["tool"] == "query_ast_node"
    assert job_a["mcp_tools_new"] == 0
    pony = compile_mission("implement AGENT-3742 PLAYBOOKS fingerprint sidecar")
    assert pony["playbook_id"] == "ponytail_implement"
    council = compile_mission("how should we architect the next fluency rail")
    assert council["playbook_id"] == "council_design"
    connect = compile_mission("how does foo connect to bar")
    assert connect["playbook_id"] == "world_navigate"
    assert connect["next_calls"][0]["tool"] == "query_ast_node"
    world = next(r for r in live if r["id"] == "world_navigate")
    assert '"mode":"land"' in world["fingerprint"]
    assert "query_ast_node" not in world["fingerprint"]


def test_fluency_3742_id_fingerprint_mismatch_fails_check():
    sidecar = _agent_3742_sidecar()
    assert playbook_fingerprints_match_sidecar(sidecar)
    swapped = json.loads(json.dumps(sidecar))
    rows = swapped["playbooks"]
    fp0, fp1 = rows[0]["fingerprint"], rows[1]["fingerprint"]
    if fp0 != fp1:
        rows[0]["fingerprint"], rows[1]["fingerprint"] = fp1, fp0
    else:
        rows[0]["fingerprint"] = "deliberate-mismatch"
    assert playbook_fingerprints_match_sidecar(swapped) is False
    a = compile_mission("edit allowlist.rs::from_names")
    b = compile_mission(
        "edit crates/symbotree-daemon/src/platform.rs::dispatch",
        path="crates/symbotree-daemon/src/platform.rs",
        name="dispatch",
    )
    assert matcher_fingerprint(a["next_calls"][0]) == matcher_fingerprint(b["next_calls"][0])
    done = compile_mission(
        "how should we architect the next fluency rail",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": "crates/symbotree-daemon/src/mission_compiler.rs",
                "note": "AGENT-3721 council_design",
            },
        },
        last_reply={
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": False,
            "context_loss": False,
        },
    )
    assert done["continuation_kind"] == "done"
    assert done["face"]["next_move_plain"] == "Stop. No next tool call."
    assert "god_nodes" not in json.dumps(sidecar.get("mcp_tools") or [])
