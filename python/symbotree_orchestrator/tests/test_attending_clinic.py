"""COGARCH-3506 — E5 attending clinic unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.attending_clinic import (
    EVIDENCE_OUT_REL,
    attending_dx_rx,
    verify_e5_attending_clinic,
    write_evidence,
)
from symbotree_orchestrator.catalog import load_catalog, repo_root_from


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_attending_dx_rx_sandbox():
    session = attending_dx_rx(_root())
    assert session["ok"] is True, session["fail_closed_reasons"]
    assert session["e5_opened"] is True
    assert session["false_promote_to_main"] == 0
    assert session["main_untouched"] is True
    assert session["l5_auto_merge"] is False
    assert session["precision_at_k"] >= session["precision_at_k_floor"]


def test_verify_e5_ok():
    result = verify_e5_attending_clinic(_root())
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["e5_opened"] is True
    assert ev["e5_mode"] == "sandbox_human_merge"
    assert ev["false_promote_to_main"] == 0
    assert ev["catalog"]["E5"] == "sandbox_human_merge"
    assert ev["catalog"]["next_open_36"] is None


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "e5.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3506"
    assert data["false_promote_to_main"] == 0


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase36():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3506").status == "implemented"
    assert catalog.next_open(36) is None
