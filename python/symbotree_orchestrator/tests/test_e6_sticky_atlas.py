"""Unit tests for COGARCH-3513 E6 sticky atlas."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.e6_sticky_atlas import (
    EVIDENCE_OUT_REL,
    EXPECTED_MATURITY_HASH,
    STICKY_REUSE_FLOOR,
    affinity_key,
    filter_within_blast_radius,
    hub_reuse_fraction,
    inspect_3513_markers,
    measure_sticky_kpis,
    sticky_attach_pure,
    verify_e6_sticky_atlas,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_affinity_key_stable():
    a = affinity_key("tenant:alpha:s1", "local")
    b = affinity_key("tenant:alpha:s1", "local")
    assert a == b
    assert a.startswith("alpha:local:")
    assert affinity_key("tenant:alpha:s1", "local") != affinity_key(
        "tenant:alpha:s2", "local"
    )


def test_blast_radius_and_reuse():
    hubs = [
        {"path": "in.rs", "continent": "keep"},
        {"path": "out.rs", "continent": "drop"},
    ]
    admitted, refused = filter_within_blast_radius(hubs, {"keep"})
    assert len(admitted) == 1
    assert refused == 1
    assert hub_reuse_fraction({"a", "b"}, {"a", "c"}) == 0.5


def test_sticky_kpis_suite():
    kpis = measure_sticky_kpis()
    assert kpis["ok"] is True
    assert kpis["meets_reuse_floor"] is True
    assert kpis["same_tenant_reuse"] + 1e-12 >= STICKY_REUSE_FLOOR
    assert kpis["cross_tenant_refused"] is True
    assert kpis["cross_tenant_leakage"] == 0
    assert kpis["blast_out_of_radius"] >= 1
    assert kpis["host_mismatch_refused"] is True


def test_cross_tenant_sticky_refuses():
    pin = {
        "source_world_id": "tenant:alpha:s1",
        "tenant": "alpha",
        "host_id": "local",
        "hubs": [{"path": "p.rs", "continent": "c"}],
        "continents": {"c"},
    }
    r = sticky_attach_pure("tenant:beta:x", pin)
    assert r["ok"] is False
    assert r["cross_tenant_leakage"] == 0


def test_3513_markers():
    m = inspect_3513_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["e6_rs_present"] is True
    assert m["e6_mod_in_lib"] is True
    assert m["sticky_in_world_land"] is True
    assert m["sticky_focus_prefix"] is True
    assert m["blast_radius_continent"] is True
    assert m["sticky_in_mcp_schema"] is True
    assert m["merge_mode_still_present"] is True
    assert m["no_plasticity_sgd_in_3513"] is True
    assert m["plasticity_cataloged_3515"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_3513_note_github"] is True
    assert m["ci_3513_note_circle"] is True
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
        "LAND_tokens": 914,
        "LAND_base": 914,
        "continent_coverage": 1.0,
        "measured_land_floor_tokens": 3667,
        "H_S": "4437ca54b40279ac21676a5445516a8972d228db6bf33dbc96c9df3e482094f4",
        "hubs_sampled": 2,
        "quotient": {
            "ticket": "COGARCH-3509",
            "epoch": "E2",
            "n": 2,
            "m": 2,
            "ratio": 1.0,
            "reuse": 0.0,
        },
        "role_arch_present": True,
        "aid_present": True,
        "clinic_3510_module_present": True,
        "replay_len": 2,
        "plane_has_3510_3511_3512_modules": True,
        "daemon_file_count": 24,
        "e3_crdt_on_plane": True,
        "merge_mode_in_live_schema": True,
        "evolve_replay": {
            "replay_applied": True,
            "replay_consolidations": 1,
            "replay_delta_applied": -2.5,
            "replay_lift_cov": 0.2916471140309713,
            "tau_schedule": "adaptive",
            "threshold_delta": -2.5,
            "threshold_effective": 92.5,
            "clamped": False,
            "context_loss": False,
        },
        "merge": {
            "same_tenant": {"merge_applied": True, "cross_tenant_leakage": 0},
            "cross_tenant": {"merge_applied": False, "cross_tenant_leakage": 0},
        },
        "sticky_note": (
            "unit/daemon sticky green; live plane sticky envelope after redeploy"
        ),
    }
    result = verify_e6_sticky_atlas(_root(), live_probe=live)
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["kpis"]["cross_tenant_leakage"] == 0
    assert ev["kpis"]["meets_reuse_floor"] is True
    assert ev["catalog"]["COGARCH-3513"] == "implemented"
    assert ev["catalog"]["COGARCH-3514"] == "implemented"
    assert ev["catalog"]["COGARCH-3515"] == "implemented"
    assert ev["catalog"]["next_open_43"] is None
    assert ev["l5_auto_merge"] is False
    assert ev["main_untouched"] is True
    assert ev["mcp_tools_new"] == 0
    assert ev["plasticity_3515"]["implemented_in_3513"] is False


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "e6.json"
    live = {
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "clamped": False,
        "context_loss": False,
        "homeostasis_tau_schedule": "adaptive",
        "adaptive_tau_enabled": True,
        "quotient": {"ticket": "COGARCH-3509", "epoch": "E2"},
        "role_arch_present": True,
        "aid_present": True,
        "clinic_3510_module_present": True,
        "LAND_tokens": 914,
        "LAND_base": 914,
        "continent_coverage": 1.0,
        "merge_mode_in_live_schema": True,
    }
    result = write_evidence(_root(), path=out, live_probe=live)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3513"


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase43():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3512").status == "implemented"
    assert catalog.get("COGARCH-3513").status == "implemented"
    assert catalog.get("COGARCH-3514").status == "implemented"
    assert catalog.get("COGARCH-3515").status == "implemented"
    assert catalog.next_open(43) is None
