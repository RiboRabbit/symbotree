"""Unit tests for COGARCH-3516 plastic overlay → ontology tint."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.plastic_overlay_tint import (
    DEFAULT_CLIP_EPS,
    EXPECTED_MATURITY_HASH,
    build_evidence,
    measure_tint_kpis,
    tint_gate_matrix,
    verify_plastic_overlay_tint,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_tint_kpis_within_clip_and_lipschitz():
    kpis = measure_tint_kpis()
    assert kpis["ok"] is True
    assert kpis["within_clip_c"] is True
    assert kpis["lipschitz_ok"] is True
    assert kpis["max_abs_delta"] <= DEFAULT_CLIP_EPS + 1e-12


def test_tint_gate_matrix_fail_closed_rows():
    rows = {r["reason"]: r for r in tint_gate_matrix()}
    assert rows["load0_pin"]["tint_applied"] is False
    assert rows["plasticity_disabled"]["tint_applied"] is False
    assert rows["cal_gate_failed"]["tint_applied"] is False
    assert rows["no_overlay"]["tint_applied"] is False
    assert rows["tint_active"]["tint_applied"] is True


def test_3516_markers_and_verify():
    live = {
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "context_loss": False,
        "clamped": False,
        "H_S": "4437ca54b40279ac21676a5445516a8972d228db6bf33dbc96c9df3e482094f4",
        "quotient": {"ticket": "COGARCH-3509", "epoch": "E2"},
        "sticky": {"ticket": "COGARCH-3513", "epoch": "E6"},
        "e_infinity": {
            "ticket": "COGARCH-3514",
            "epoch": "E∞",
            "cum_hub_cov": 0.15,
            "budget_ok": True,
        },
        "plasticity": {
            "ticket": "COGARCH-3515",
            "tint_ticket": "COGARCH-3516",
            "epoch": "E_plasticity",
            "applied": False,
            "reason": "plasticity_disabled",
            "tint_applied": False,
            "tint_reason": "plasticity_disabled",
            "maturity_fs_mutated": False,
            "edge_mutator": False,
            "mcp_tools_new": 0,
        },
    }
    v = verify_plastic_overlay_tint(_root(), live)
    assert v["ok"] is True, v.get("missing_markers")
    assert v["evidence"]["catalog"]["COGARCH-3516"] == "implemented"
    assert v["evidence"]["catalog"]["COGARCH-3515"] == "implemented"


def test_write_evidence_temp(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    assert write_evidence(_root(), committed=False) is None


def test_catalog_3516():
    cat = load_catalog(_root())
    found = cat.get("COGARCH-3516")
    assert found is not None
    assert found.status == "implemented"
    assert cat.get("COGARCH-3515").status == "implemented"


def test_build_evidence_shape():
    ev = build_evidence(_root())
    assert ev["ticket"] == "COGARCH-3516"
    assert ev["l5_auto_merge"] is False
    assert ev["mcp_tools_new"] == 0
    assert "tint_gate_matrix" in ev
    assert json.dumps(ev)  # serializable
