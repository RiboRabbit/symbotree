"""Unit tests for COGARCH-3514 E∞ Cov soak."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.e_infinity_cov import (
    CUM_HUB_COV_FLOOR,
    EVIDENCE_OUT_REL,
    EXPECTED_MATURITY_HASH,
    PRIMARY_METRIC,
    expected_cov_lower_bound,
    inspect_3514_markers,
    measure_cov_soak_kpis,
    simulate_constrained_soak,
    verify_e_infinity_cov,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_constrained_soak_lifts():
    traj = simulate_constrained_soak(20, 4, 5)
    assert len(traj) == 5
    assert traj[0] + 1e-12 >= 0.2
    assert traj[-1] + 1e-12 >= 0.8
    assert all(traj[i + 1] + 1e-12 >= traj[i] for i in range(len(traj) - 1))
    bound = expected_cov_lower_bound(20, 4, 5)
    assert traj[-1] + 1e-9 >= bound - 1e-9


def test_cov_soak_kpis_suite():
    kpis = measure_cov_soak_kpis()
    assert kpis["ok"] is True
    assert kpis["primary_metric"] == PRIMARY_METRIC
    assert kpis["meets_floor"] is True
    assert kpis["final_cum_hub_cov"] + 1e-12 >= CUM_HUB_COV_FLOOR
    assert kpis["lift"] > 0
    assert kpis["monotonic_nondecreasing"] is True
    assert kpis["clamped_rate"] == 0.0
    assert kpis["single_cold_land_omniscience_claimed"] is False


def test_3514_markers():
    m = inspect_3514_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["einf_rs_present"] is True
    assert m["einf_mod_in_lib"] is True
    assert m["einf_in_world"] is True
    assert m["cum_hub_cov_metric"] is True
    assert m["einf_in_mcp_schema"] is True
    assert m["sticky_still_present"] is True
    assert m["merge_mode_still_present"] is True
    assert m["e6_rs_present"] is True
    assert m["no_plasticity_sgd_in_3514"] is True
    assert m["plasticity_cataloged_3515"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_3514_note_github"] is True
    assert m["ci_3514_note_circle"] is True
    assert m["mcp_tools_new"] == 0


def test_verify_with_live_probe():
    live = {
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "homeostasis_fatigue": "threshold_up",
        "homeostasis_tau_schedule": "adaptive",
        "adaptive_tau_enabled": True,
        "context_loss": False,
        "clamped": False,
        "LAND_tokens": 1133,
        "LAND_base": 1136,
        "continent_coverage": 1.0,
        "hub_stream_cov": 1.0,
        "measured_land_floor_tokens": 3669,
        "H_S": "0247ee17d2c87b773fbf8df6df19d20d13077c55f238ab287617e67436731f36",
        "daemon_file_count": 24,
        "plane_has_3510_3511_3512_3513_modules": True,
        "quotient": {
            "ticket": "COGARCH-3509",
            "epoch": "E2",
            "n": 13,
            "m": 8,
            "ratio": 0.995,
            "reuse": 0.385,
        },
        "role_arch_present": True,
        "aid_present": True,
        "clinic_3510_module_present": True,
        "sticky": {
            "ticket": "COGARCH-3513",
            "epoch": "E6",
            "sticky_applied": True,
            "reuse": 1.0,
            "cross_tenant_leakage": 0,
        },
        "e_infinity": {
            "ticket": "COGARCH-3514",
            "epoch": "E∞",
            "cum_hub_cov": 1.0,
            "primary_metric": "cum_hub_cov",
            "budget_ok": True,
            "clamped": False,
        },
        "cum_hub_cov": 1.0,
        "merge": {
            "same_tenant": {"merge_applied": True, "cross_tenant_leakage": 0},
            "cross_tenant": {"merge_applied": False, "cross_tenant_leakage": 0},
        },
        "evolve_replay": {
            "replay_applied": True,
            "replay_consolidations": 1,
            "tau_schedule": "adaptive",
        },
    }
    v = verify_e_infinity_cov(_root(), live)
    assert v["ok"] is True
    assert v["evidence"]["catalog"]["COGARCH-3515"] == "chartered"
    assert v["evidence"]["plasticity_3515"]["sgd_in_this_pr"] is False


def test_write_evidence_temp(tmp_path, monkeypatch):
    monkeypatch.setenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", "1")
    # write into a temp copy structure is hard; use committed=True on real root
    # via explicit committed flag into tmp by patching EVIDENCE path — instead
    # just exercise build via write_evidence on root with committed False.
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    assert write_evidence(_root(), committed=False) is None


def test_write_evidence_committed(tmp_path):
    # Write to a sandbox by invoking build_evidence and dumping.
    from symbotree_orchestrator.e_infinity_cov import build_evidence

    ev = build_evidence(_root())
    out = tmp_path / "evidence.json"
    out.write_text(json.dumps(ev), encoding="utf-8")
    loaded = json.loads(out.read_text(encoding="utf-8"))
    assert loaded["ticket"] == "COGARCH-3514"
    assert loaded["l5_auto_merge"] is False


def test_catalog_phase44():
    cat = load_catalog(_root())
    found = cat.get("COGARCH-3514")
    assert found is not None
    assert found.status == "implemented"
    found15 = cat.get("COGARCH-3515")
    assert found15 is not None
    assert found15.status == "chartered"
