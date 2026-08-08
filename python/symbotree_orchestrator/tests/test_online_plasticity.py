"""Unit tests for COGARCH-3515 guarded online plasticity."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.online_plasticity import (
    DEFAULT_CLIP_EPS,
    EXPECTED_MATURITY_HASH,
    FEATURE_DIM,
    MAX_CREDIT_BUFFER,
    guarded_sgd_step,
    inspect_3515_markers,
    measure_plasticity_kpis,
    offline_prior_flat,
    verify_online_plasticity,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_clip_bounds_adversarial_step():
    prior = offline_prior_flat()
    samples = [(9.0, [1.0] * FEATURE_DIM, 0) for _ in range(8)]
    w2, _, max_abs, used = guarded_sgd_step(
        list(prior), prior, samples, eta=1.0, lam=0.0
    )
    assert used == 8
    assert max_abs <= DEFAULT_CLIP_EPS + 1e-12
    assert all(abs(w2[i] - prior[i]) <= DEFAULT_CLIP_EPS + 1e-12 for i in range(len(w2)))


def test_buffer_cap():
    prior = offline_prior_flat()
    samples = [(0.1, [0.05] * FEATURE_DIM, 2) for _ in range(MAX_CREDIT_BUFFER + 30)]
    _, _, _, used = guarded_sgd_step(list(prior), prior, samples)
    assert used == MAX_CREDIT_BUFFER


def test_plasticity_kpis():
    kpis = measure_plasticity_kpis()
    assert kpis["ok"] is True
    assert kpis["within_clip_c"] is True
    assert kpis["buffer_cap_honoured"] is True


def test_3515_markers():
    m = inspect_3515_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["plast_rs_present"] is True
    assert m["plast_mod_in_lib"] is True
    assert m["plast_in_world"] is True
    assert m["plast_in_mcp_schema"] is True
    assert m["no_new_mcp_mode_plast"] is True
    assert m["load0_gate_in_rs"] is True
    assert m["plasticity_env_pin"] is True
    assert m["cal_gate_in_rs"] is True
    assert m["clip_in_rs"] is True
    assert m["edge_test_present"] is True
    assert m["einf_still_present"] is True
    assert m["maturity_hash_pin"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_3515_note_github"] is True
    assert m["ci_3515_note_circle"] is True
    assert m["mcp_tools_new"] == 0
    assert m["edge_byte_stable"] is True


def test_verify_with_live_probe():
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
            "epoch": "E_plasticity",
            "applied": False,
            "reason": "load0_pin",
            "maturity_fs_mutated": False,
            "edge_mutator": False,
            "mcp_tools_new": 0,
        },
    }
    v = verify_online_plasticity(_root(), live)
    assert v["ok"] is True
    assert v["evidence"]["catalog"]["COGARCH-3515"] == "implemented"


def test_write_evidence_temp(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    assert write_evidence(_root(), committed=False) is None


def test_write_evidence_committed(tmp_path):
    from symbotree_orchestrator.online_plasticity import build_evidence

    ev = build_evidence(_root())
    out = tmp_path / "evidence.json"
    out.write_text(json.dumps(ev), encoding="utf-8")
    loaded = json.loads(out.read_text(encoding="utf-8"))
    assert loaded["ticket"] == "COGARCH-3515"
    assert loaded["l5_auto_merge"] is False


def test_catalog_phase45():
    cat = load_catalog(_root())
    found = cat.get("COGARCH-3515")
    assert found is not None
    assert found.status == "implemented"
    assert cat.get("COGARCH-3514").status == "implemented"
