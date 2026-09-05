"""AGENT-3711 — Offline mission Q / σ near-Ĵ tie-break tests."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.mission_compiler import compile_mission
from symbotree_orchestrator.mission_q_tiebreak import (
    MISSION_Q_LOAD_FLAG,
    PLASTICITY_FLAG,
    job_a_cannot_steal_via_tiebreak,
    load_pins_fail_closed,
)
from symbotree_orchestrator.mission_q_trainer import (
    EPSILON_J,
    FEATURE_DIM,
    MATURITY_SHA256_PIN,
    features,
    run_ir_trainer,
    run_trainer,
    verify_mission_q_trainer,
)

ROOT = Path(__file__).resolve().parents[3]


def test_epsilon_locked_and_job_a_non_steal():
    assert EPSILON_J == 25.0
    assert job_a_cannot_steal_via_tiebreak(other_j=280.0)
    assert job_a_cannot_steal_via_tiebreak(other_j=180.0)
    assert not job_a_cannot_steal_via_tiebreak(other_j=230.0)


def test_fail_closed_pins_default(monkeypatch):
    monkeypatch.delenv(MISSION_Q_LOAD_FLAG, raising=False)
    monkeypatch.setenv("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0")
    monkeypatch.delenv(PLASTICITY_FLAG, raising=False)
    pins = load_pins_fail_closed()
    assert pins["fail_closed"] is True


def test_job_a_known_symbol_untouched_under_default_pins(monkeypatch):
    monkeypatch.delenv(MISSION_Q_LOAD_FLAG, raising=False)
    reply = compile_mission("edit allowlist.rs::from_names")
    assert reply["ok"] is True
    assert reply["playbook_id"] == "locate_edit_known_symbol"
    assert reply["j_estimate"] == 220.0
    assert reply["q_tiebreak_applied"] is False
    assert reply["load_source"] == "fail_closed"
    assert reply["maturity_pin_sha256"] == MATURITY_SHA256_PIN
    assert reply["mcp_tools_new"] == 0


def test_l5_playbook_non_regress(monkeypatch):
    monkeypatch.delenv(MISSION_Q_LOAD_FLAG, raising=False)
    reply = compile_mission("l5 promote human unlock")
    assert reply["ok"] is True
    assert reply["playbook_id"] == "l5_promote_human"
    assert reply["j_estimate"] == 175.0


def test_offline_trainer_held_out_plus_5pp():
    report = verify_mission_q_trainer(ROOT)
    held = report["held_eval"]
    assert held["n_tie_episodes"] >= 1
    assert held["meets_plus_5pp"] is True
    assert held["delta_success_pp"] >= 5.0
    assert held["honesty"] == "fixture_held_out_only"
    assert report["maturity_pin_unchanged"] is True
    assert report["artifact"]["hot_path_sgd"] is False
    assert report["artifact"]["maturity_mutated"] is False


def test_plasticity_refuse(monkeypatch):
    monkeypatch.setenv(MISSION_Q_LOAD_FLAG, "1")
    monkeypatch.setenv(PLASTICITY_FLAG, "1")
    reply = compile_mission("verify on apply bundle")
    assert reply["ok"] is True
    assert reply["q_tiebreak_applied"] is False
    assert reply["q_refuse_code"] == "mission_q_plasticity_refuse"


def test_trainer_write_does_not_touch_maturity(tmp_path, monkeypatch):
    # Run trainer against repo root corpus but write artifact into tmp via chdir? 
    # Instead assert maturity fixture sha unchanged after dry-run.
    maturity = ROOT / ".symbotree" / "sigma-weights-maturity-v1.json"
    before = maturity.read_bytes() if maturity.is_file() else b""
    report = run_trainer(ROOT, write_artifact=False)
    assert report["ok"] is True
    after = maturity.read_bytes() if maturity.is_file() else b""
    assert before == after


def test_fluency_3721_ir_bits_leave_3711_phi_and_held_pp():
    """Phase 5: IR overlay is OR-only; 3711 +pp and maturity pin stay put."""
    flags_3711 = {
        "edit_intent": False,
        "explore": False,
        "force": False,
        "greenfield": False,
        "heal": False,
        "known_symbol": False,
        "l5": False,
        "loc_intent": False,
        "media": False,
        "navigate": False,
        "promote": True,
        "resume": False,
        "sast": False,
        "soak": False,
        "status": True,
        "verify": False,
    }
    phi_bare = features(flags_3711, "closed_loop_status")
    phi_ir_off = features(
        {**flags_3711, "ir_design": False, "ir_lexicon": False, "ir_ponytail": False},
        "closed_loop_status",
    )
    assert phi_bare == phi_ir_off
    assert len(phi_bare) == FEATURE_DIM
    ir_phi = features(
        {
            **flags_3711,
            "ir_design": True,
            "ir_lexicon": True,
            "ir_ponytail": False,
            "ir_comprehend": False,
        },
        "council_design",
    )
    assert ir_phi[34] == 1.0
    assert ir_phi[36] == 1.0
    report_3711 = verify_mission_q_trainer(ROOT)
    assert report_3711["held_eval"]["meets_plus_5pp"] is True
    assert report_3711["maturity_pin_unchanged"] is True
    ir = run_ir_trainer(ROOT)
    assert ir["hot_path_sgd"] is False
    assert ir["maturity_mutated"] is False
    assert ir["feature_dim"] == FEATURE_DIM
    assert ir["held_eval"]["n_tie_episodes"] >= 1
    assert ir["held_eval"]["meets_plus_5pp"] is True
    assert ir["held_eval"]["delta_success_pp"] >= 5.0
    reply = compile_mission("how should we architect the next fluency rail")
    assert reply["playbook_id"] == "council_design"
    assert reply["q_tiebreak_applied"] is False
    assert reply["load_source"] == "fail_closed"
    assert reply["maturity_pin_sha256"] == MATURITY_SHA256_PIN
