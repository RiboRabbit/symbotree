"""Unit tests for COGARCH-3511 adaptive τ + replay."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.adaptive_tau_replay import (
    DELTA_TAU_ADAPT,
    DELTA_TAU_RECOVER,
    EXPECTED_MATURITY_HASH,
    PRECISION_AT_K_FLOOR_3510,
    REPLAY_CAP,
    build_evidence,
    inspect_3511_markers,
    measure_replay_recovery_lift,
    measure_schedule_honesty,
    replay_consolidate,
    simulate_tau_schedule,
    verify_adaptive_tau_replay,
    write_evidence,
)
from symbotree_orchestrator.catalog import load_catalog


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_schedule_honesty_predicates():
    s = measure_schedule_honesty()
    assert s["ok"] is True
    assert s["mild_adaptive_moves"] == 0
    assert s["mild_tau_unchanged"] is True
    assert s["hard_adaptive_moves"] >= 1
    assert s["hard_tau_raised"] is True
    assert s["fixed_deterministic"] is True
    assert s["fixed_clamped_rate"] == 0.0


def test_replay_recovery_lift():
    r = measure_replay_recovery_lift()
    assert r["lift_ok"] is True
    assert r["turns_with_replay"] <= r["turns_without_replay"]
    assert r["peak_tau"] > 90.0


def test_replay_complexity_bound_not_exponential():
    outcomes = [
        {"l_t": 0.5, "coverage": 1.0, "tau": 95.0, "salience": float(i), "fatigue_rank": 0.0}
        for i in range(REPLAY_CAP)
    ]
    cons = replay_consolidate(outcomes, 97.0, 90.0)
    assert cons["complexity"] == "O(M log M)"
    assert cons["space_bound"] == REPLAY_CAP
    assert cons["tau_after"] <= 97.0


def test_simulate_deterministic_under_fixed():
    a = simulate_tau_schedule([1.5, 1.2, 0.5], adaptive=False)
    b = simulate_tau_schedule([1.5, 1.2, 0.5], adaptive=False)
    assert a["tau_final"] == b["tau_final"]
    assert a["adaptive_moves"] == 0


def test_3511_markers():
    m = inspect_3511_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["adaptive_tau_in_homeostasis"] is True
    assert m["replay_hook_in_evolve"] is True
    assert m["no_plasticity_sgd_in_3511"] is True
    assert m["plasticity_cataloged_3515"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_3511_note_github"] is True
    assert m["ci_3511_note_circle"] is True
    assert m["mcp_tools_new"] == 0


def test_verify_with_live_probe():
    live = {
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "homeostasis_fatigue": "threshold_up",
        "context_loss": False,
        "clamped": False,
        "LAND_tokens": 914,
        "LAND_base": 914,
        "continent_coverage": 1.0,
        "measured_land_floor_tokens": 3665,
        "H_S": "4437ca54b40279ac21676a5445516a8972d228db6bf33dbc96c9df3e482094f4",
        "hubs_sampled": 2,
        "quotient": {
            "ticket": "COGARCH-3509",
            "epoch": "E2",
            "n": 2,
            "m": 2,
            "reuse": 0.0,
            "ratio": 1.0,
        },
        "role_arch_present": True,
        "aid_present": True,
        "clinic_3510_module_present": True,
        "e5_clinic_present_plane": True,
        "tau_schedule": "adaptive",
        "adaptive_tau_enabled": True,
        "adaptive_tau_moves": 0,
        "replay_len": 1,
        "plane_redeployed_3511": True,
        "replay_applied": True,
        "replay_consolidations": 1,
        "replay_delta_applied": -2.5,
        "replay_lift_cov": 0.29,
        "threshold_effective": 92.5,
        "threshold_delta": -2.5,
    }
    result = verify_adaptive_tau_replay(_root(), live_probe=live)
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["mcp_tools_new"] == 0
    assert ev["l5_auto_merge"] is False
    assert ev["main_untouched"] is True
    assert ev["live_mcp_3508_3509_3510_nonregress"]["calibrated"] is True
    assert ev["live_mcp_3508_3509_3510_nonregress"]["e2_envelope_present"] is True
    assert ev["live_mcp_3508_3509_3510_nonregress"]["homeostasis_tau_schedule"] == "adaptive"
    assert ev["live_mcp_3511_evolve_replay"]["replay_applied"] is True
    assert ev["plasticity_3515"]["implemented_in_3511"] is False
    assert ev["plasticity_3515"]["status"] == "implemented"
    assert ev["kpis"]["schedule_honesty"]["ok"] is True
    assert ev["kpis"]["replay_recovery"]["lift_ok"] is True
    assert PRECISION_AT_K_FLOOR_3510 == 0.7


def test_write_evidence_temp(tmp_path: Path, monkeypatch):
    monkeypatch.setenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", "1")
    out = write_evidence(_root(), path=tmp_path / "ev.json", live_probe={
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "context_loss": False,
        "clamped": False,
        "role_arch_present": True,
        "aid_present": True,
        "quotient": {"ticket": "COGARCH-3509"},
        "clinic_3510_module_present": True,
    })
    assert "written" in out
    data = json.loads(Path(out["written"]).read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3511"


def test_write_skips_without_env(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    result = write_evidence(_root())
    assert result.get("committed_write_skipped") is True


def test_catalog_phase41():
    catalog = load_catalog(_root())
    t = catalog.get("COGARCH-3511")
    assert t is not None
    assert t.status == "implemented"
    t15 = catalog.get("COGARCH-3515")
    assert t15 is not None
    assert t15.status == "implemented"
    assert catalog.next_open(41) is None


def test_build_evidence_schema():
    ev = build_evidence(_root())
    for key in (
        "ok",
        "ticket",
        "complexity",
        "math",
        "kpis",
        "falsification",
        "residual_risks",
        "stress_test",
        "plasticity_3515",
        "out_of_scope",
    ):
        assert key in ev
    assert DELTA_TAU_ADAPT == 2.5
    assert DELTA_TAU_RECOVER == 2.5
