"""COGARCH-3509 — E2 quotient atlas PoC unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.e2_quotient_atlas import (
    EVIDENCE_OUT_REL,
    EXPECTED_MATURITY_HASH,
    LAND_RATIO_TARGET,
    REUSE_TARGET,
    build_evidence,
    greedy_cover_stats,
    inspect_e2_markers,
    structural_signature,
    synthetic_kpi,
    verify_e2_quotient_atlas,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_structural_signature_name_invariant():
    a = structural_signature("func foo\nblock\nreturn")
    b = structural_signature("func bar\nblock\nreturn")
    assert a == b


def test_synthetic_kpi_meets_gates():
    stats = synthetic_kpi()
    assert stats["reuse"] >= REUSE_TARGET
    assert stats["ratio"] <= LAND_RATIO_TARGET
    assert stats["ok"] is True


def test_greedy_cover_complexity_shape():
    bodies = ["module\ndecl x"] * 4 + ["class Y\nfunc z"] * 2
    tokens = [50] * 6
    stats = greedy_cover_stats(tokens, bodies, 10_000)
    assert stats["n"] == 6
    assert stats["m"] == 2
    assert stats["reuse"] >= REUSE_TARGET


def test_e2_markers():
    m = inspect_e2_markers(_root())
    assert m["quotient_module"] is True
    assert m["hub_json_quotient"] is True
    assert m["lean_floor_fallback"] is True
    assert m["role_arch_inst"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["adr_present"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_policy_fast_note_github"] is True
    assert m["ci_policy_fast_note_circle"] is True
    assert m["mcp_tools_new"] == 0


def test_verify_with_live_probe():
    live = {
        "weight_source": (
            f"calibrated:{EXPECTED_MATURITY_HASH}"
        ),
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "homeostasis_fatigue": "threshold_up",
        "context_loss": False,
        "clamped": False,
        "LAND_tokens": 914,
        "continent_coverage": 1.0,
        "H_S": "4437ca54b40279ac21676a5445516a8972d228db6bf33dbc96c9df3e482094f4",
        "hubs_sampled": 2,
    }
    mono = {
        "n": 13,
        "m": 8,
        "reuse": 0.385,
        "ratio": 0.997,
        "billed": 1061,
        "base": 1064,
        "mult": 1.63,
        "LAND_tokens": 1650,
        "LAND_base": 1653,
        "continent_coverage": 1.0,
        "context_loss": False,
        "clamped": False,
    }
    result = verify_e2_quotient_atlas(
        _root(), live_probe=live, monorepo_kpi=mono
    )
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["mcp_tools_new"] == 0
    assert ev["edge_byte_stable"] is True
    assert ev["live_mcp_3508_nonregress"]["calibrated"] is True
    assert ev["e2_kpi"]["gates"]["synthetic_ratio_le_0_85"] is True
    assert ev["e2_kpi"]["gates"]["monorepo_reuse_ge_0_25"] is True


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "ev.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3509"


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase39():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3509").status == "implemented"
    assert catalog.next_open(39) is None


def test_build_evidence_schema():
    ev = build_evidence(_root())
    for k in (
        "ok",
        "claim",
        "complexity",
        "math",
        "residual_risks",
        "falsification",
        "stress_test",
        "out_of_scope",
    ):
        assert k in ev
