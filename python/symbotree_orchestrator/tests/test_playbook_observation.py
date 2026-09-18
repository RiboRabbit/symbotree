"""AGENT-3743 observation JSONL + ecc2-shaped eval lockstep tests."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from symbotree_orchestrator.mission_compiler import (
    MATURITY_CONTENT_HASH,
    MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS,
    PHASE_BOUNDARY_COMPACT_HINT,
    PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    compile_mission,
    playbook_fingerprints_match_sidecar,
)
from symbotree_orchestrator.playbook_observation import (
    EVAL_SAMPLE_FIXTURE_REL,
    FIXTURE_PROJECT_HASH,
    MIN_SAMPLES,
    OBSERVATION_FIXTURE_REL,
    PARKED_CANDIDATE_DIGEST,
    REFUSE_CAL,
    REFUSE_CATALOG_WRITE,
    REFUSE_DUP_SEED,
    REFUSE_HEALTH,
    REFUSE_IMMUTABLE,
    REFUSE_MEAN_DELTA,
    REFUSE_MIN_SAMPLES,
    REFUSE_Q_LOAD_OFF,
    REFUSE_WIN_RATE,
    TICKET,
    HarnessEval,
    apply_observation_to_playbooks,
    candidate_digest,
    eval_pins_from_env,
    load_eval_samples,
    parked_candidate,
    parse_observation_jsonl,
    playbook_catalog_len,
    try_rewrite_observation,
)

ROOT = Path(__file__).resolve().parents[3]


def _obs_text() -> str:
    return (ROOT / OBSERVATION_FIXTURE_REL).read_text(encoding="utf-8")


def _samples() -> list[dict]:
    return load_eval_samples((ROOT / EVAL_SAMPLE_FIXTURE_REL).read_text(encoding="utf-8"))


def _loaded() -> tuple[HarnessEval, str]:
    eval_h = HarnessEval()
    digest = eval_h.insert_candidate(parked_candidate())
    for sample in _samples():
        eval_h.add_sample(sample)
    return eval_h, digest


def test_fluency_3743_catalog_size_and_mcp_tools_new():
    assert playbook_catalog_len() == 20
    assert playbook_catalog_len() <= MAX_PLAYBOOKS
    sidecar = json.loads((ROOT / PLAYBOOKS_FINGERPRINT_SIDECAR_REL).read_text(encoding="utf-8"))
    assert playbook_fingerprints_match_sidecar(sidecar)
    assert sidecar["catalog_size"] == 20
    names = [row["name"] for row in sidecar.get("mcp_tools") or []]
    assert "god_nodes" not in names
    assert "query_graph" not in names


def test_fluency_3743_observation_fixture_and_catalog_write_forbidden():
    rows = parse_observation_jsonl(_obs_text())
    assert len(rows) >= 3
    assert {row["project_hash"] for row in rows} == {FIXTURE_PROJECT_HASH}
    seeds = [row["seed"] for row in rows]
    assert len(seeds) == len(set(seeds))
    with pytest.raises(ValueError, match=REFUSE_CATALOG_WRITE):
        apply_observation_to_playbooks(rows[0])
    with pytest.raises(ValueError, match=REFUSE_IMMUTABLE):
        try_rewrite_observation(0, rows[0])


def test_fluency_3743_observations_do_not_change_playbook_id():
    parse_observation_jsonl(_obs_text())
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["next_calls"][0]["tool"] == "query_ast_node"
    assert job_a["next_calls"][1]["tool"] == "pack_context"
    assert job_a["next_calls"][1]["arguments"]["mode"] == "edit"
    assert job_a["q_tiebreak_applied"] is False
    assert job_a["mcp_tools_new"] == 0
    assert job_a["maturity_pin_sha256"] == MATURITY_SHA256_PIN
    assert job_a["maturity_pin_content_hash"] == MATURITY_CONTENT_HASH


def test_fluency_3743_rails_unchanged():
    mut = compile_mission("apply parameterized_query template")
    assert mut["playbook_id"] == "mutate_via_template"
    assert mut["next_calls"][0]["tool"] == "query_ast_node"
    assert mut["land_emitted"] is False

    pony = compile_mission("implement AGENT-3743 observation JSONL")
    assert pony["playbook_id"] == "ponytail_implement"
    assert pony["next_calls"][0]["tool"] == "query_ast_node"
    assert pony["next_calls"][1]["arguments"]["mode"] == "comprehend"

    council = compile_mission("how should we architect the next fluency rail")
    assert council["playbook_id"] == "council_design"
    assert council["land_emitted"] is False

    connect = compile_mission("how does foo connect to bar")
    assert connect["playbook_id"] == "world_navigate"
    assert connect["next_calls"][0]["tool"] == "query_ast_node"
    assert connect["next_calls"][1]["tool"] == "query_ast_node"
    assert connect["next_calls"][2]["arguments"]["mode"] == "travel"
    assert connect["q_tiebreak_applied"] is False


def test_fluency_3743_done_without_meters_still_stop():
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    last_call = {
        "tool": "pack_context",
        "arguments": {
            "mode": "comprehend",
            "path": compiler,
            "note": (
                "AGENT-3721 council_design: Design pack; never land; "
                "never execute_ast_surgery. Upgrade path = ponytail_implement / "
                "Job A after a new implement/edit goal."
            ),
        },
    }
    done = compile_mission(
        "how should we architect the next fluency rail",
        last_call=last_call,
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
    assert done["face"]["next_move_plain"] == "Stop. No next tool call."
    assert PHASE_BOUNDARY_COMPACT_HINT not in (done["face"]["next_move_plain"] or "")

    hot = compile_mission(
        "how should we architect the next fluency rail",
        last_call=last_call,
        last_reply={
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": compiler,
            "clamped": False,
            "context_loss": False,
            "tokens_per_goal": 1436,
            "would_have_raw_tokens": 56987,
        },
    )
    next_move = hot["face"]["next_move_plain"]
    assert next_move.startswith("Stop. No next tool call.")
    assert PHASE_BOUNDARY_COMPACT_HINT in next_move


def test_fluency_3743_candidate_digest_lockstep():
    assert candidate_digest(parked_candidate()) == PARKED_CANDIDATE_DIGEST


def test_fluency_3743_eval_refuses_when_gated():
    eval_h, digest = _loaded()
    off = eval_h.maybe_promote(digest, q_load=False, cal_ok=False)
    assert off["promoted"] is False
    assert off["refuse_code"] == REFUSE_Q_LOAD_OFF
    cal = eval_h.maybe_promote(digest, q_load=True, cal_ok=False)
    assert cal["refuse_code"] == REFUSE_CAL
    short = HarnessEval()
    d = short.insert_candidate(parked_candidate())
    short.add_sample({"seed": "only-one", "delta_j": 10.0, "win": True})
    mins = short.maybe_promote(d, q_load=True, cal_ok=True)
    assert mins["refuse_code"] == REFUSE_MIN_SAMPLES
    assert mins["n_samples"] < MIN_SAMPLES


def test_fluency_3743_default_env_fail_closed(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_MISSION_Q_LOAD", raising=False)
    pins = eval_pins_from_env()
    assert pins["q_load"] is False
    eval_h, digest = _loaded()
    report = eval_h.maybe_promote(digest, q_load=pins["q_load"], cal_ok=pins["cal_ok"])
    assert report["refuse_code"] == REFUSE_Q_LOAD_OFF
    assert playbook_catalog_len() == 20


def test_fluency_3743_pointer_promote_rollback_no_catalog_write():
    eval_h, digest_a = _loaded()
    report = eval_h.maybe_promote(digest_a, q_load=True, cal_ok=True)
    assert report["promoted"] is True
    assert report["catalog_len"] == 20
    assert report["mcp_tools_new"] == 0
    cand_b = parked_candidate()
    cand_b["id"] = "parked_candidate_b"
    digest_b = eval_h.insert_candidate(cand_b)
    assert digest_a != digest_b
    report_b = eval_h.maybe_promote(digest_b, q_load=True, cal_ok=True)
    assert report_b["promoted"] is True
    assert eval_h.active_pointer == digest_b
    assert eval_h.previous_pointer == digest_a
    rb = eval_h.rollback_on_failed_health()
    assert rb["rolled_back"] is True
    assert rb["refuse_code"] == REFUSE_HEALTH
    assert eval_h.active_pointer == digest_a
    with pytest.raises(ValueError, match=REFUSE_CATALOG_WRITE):
        apply_observation_to_playbooks(parse_observation_jsonl(_obs_text())[0])
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["q_tiebreak_applied"] is False


def test_fluency_3743_immutable_and_unique_seeds():
    eval_h, digest = _loaded()
    with pytest.raises(ValueError, match=REFUSE_IMMUTABLE):
        eval_h.try_rewrite_candidate(digest, '{"id":"nope"}')
    with pytest.raises(ValueError, match=REFUSE_DUP_SEED):
        eval_h.add_sample({"seed": "s1", "delta_j": 1.0, "win": True})


def test_fluency_3743_mean_delta_and_win_rate_gates():
    eval_h = HarnessEval()
    digest = eval_h.insert_candidate(parked_candidate())
    for i in range(8):
        eval_h.add_sample({"seed": f"bad-{i}", "delta_j": -5.0, "win": False})
    mean = eval_h.maybe_promote(digest, q_load=True, cal_ok=True)
    assert mean["refuse_code"] == REFUSE_MEAN_DELTA

    eval2 = HarnessEval()
    d2 = eval2.insert_candidate(parked_candidate())
    for i in range(8):
        eval2.add_sample({"seed": f"winlow-{i}", "delta_j": 1.0, "win": i == 0})
    wr = eval2.maybe_promote(d2, q_load=True, cal_ok=True)
    assert wr["refuse_code"] == REFUSE_WIN_RATE
    assert TICKET == "AGENT-3743"
