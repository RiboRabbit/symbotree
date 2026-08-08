"""Unit tests for COGARCH-3512 E3 CRDT session merge."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.e3_crdt_merge import (
    EVIDENCE_OUT_REL,
    EXPECTED_MATURITY_HASH,
    inspect_3512_markers,
    measure_crdt_laws,
    merge_fragments,
    merkle_h_s,
    tenant_partition,
    verify_e3_crdt_merge,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_tenant_partition():
    assert tenant_partition("tenant:alpha:s1") == "alpha"
    assert tenant_partition("tenant:beta:x") == "beta"
    assert tenant_partition("opaque-a") != tenant_partition("opaque-b")


def test_crdt_laws_suite():
    laws = measure_crdt_laws()
    assert laws["ok"] is True
    assert laws["commutative"] is True
    assert laws["idempotent"] is True
    assert laws["associative"] is True
    assert laws["cross_tenant_refused"] is True
    assert laws["budget_law"] is True
    assert laws["clamped_rate"] == 0.0


def test_merge_cross_tenant_refuses():
    a = {
        "world_id": "tenant:alpha:s1",
        "loci": {"p1": {"body": "A", "stream_tokens": 1, "continent": "c",
                       "logical": 1, "writer": "s1", "value": 1.0}},
    }
    b = {
        "world_id": "tenant:beta:s1",
        "loci": {"p1": {"body": "A", "stream_tokens": 1, "continent": "c",
                       "logical": 1, "writer": "s1", "value": 1.0}},
    }
    r = merge_fragments(a, b)
    assert r["ok"] is False
    assert r["cross_tenant_leakage"] == 0
    assert merkle_h_s(r["loci"]) == merkle_h_s(a["loci"])


def test_3512_markers():
    m = inspect_3512_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["e3_rs_present"] is True
    assert m["crdt_carrier_gset_lww"] is True
    assert m["merge_mode_in_platform"] is True
    assert m["merge_mode_in_mcp_schema"] is True
    assert m["no_plasticity_sgd_in_3512"] is True
    assert m["plasticity_cataloged_3515"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_3512_note_github"] is True
    assert m["ci_3512_note_circle"] is True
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
        "measured_land_floor_tokens": 3665,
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
        "plane_has_3510_3511_modules": True,
        "evolve_replay": {
            "replay_applied": True,
            "replay_consolidations": 1,
            "replay_delta_applied": -2.5,
            "replay_lift_cov": 0.2917840375586854,
            "tau_schedule": "adaptive",
            "threshold_delta": -2.5,
            "threshold_effective": 92.5,
            "clamped": False,
            "context_loss": False,
        },
        "merge_note": "unit/daemon merge green; plane redeploy exposes mode=merge",
    }
    result = verify_e3_crdt_merge(_root(), live_probe=live)
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["kpis"]["cross_tenant_leakage"] == 0
    assert ev["catalog"]["COGARCH-3512"] == "implemented"
    assert ev["catalog"]["COGARCH-3513"] in ("chartered", "implemented")
    assert ev["catalog"]["COGARCH-3514"] == "implemented"
    assert ev["catalog"]["COGARCH-3515"] == "implemented"
    assert ev["catalog"]["next_open_42"] is None
    assert ev["l5_auto_merge"] is False
    assert ev["main_untouched"] is True
    assert ev["mcp_tools_new"] == 0


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "e3.json"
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
    }
    result = write_evidence(_root(), path=out, live_probe=live)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3512"


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase42():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3512").status == "implemented"
    assert catalog.get("COGARCH-3513").status in ("chartered", "implemented")
    assert catalog.get("COGARCH-3514").status == "implemented"
    assert catalog.get("COGARCH-3515").status == "implemented"
    assert catalog.next_open(42) is None
