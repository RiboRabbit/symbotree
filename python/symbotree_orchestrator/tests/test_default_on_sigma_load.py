"""COGARCH-3505 — default-on σ load unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.default_on_sigma_load import (
    EVIDENCE_OUT_REL,
    build_evidence,
    inspect_default_on_markers,
    verify_default_on_load,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_ontology_default_on_markers():
    m = inspect_default_on_markers(_root())
    assert m["documents_default_on"] is True
    assert m["unset_defaults_true"] or m["fn_body_mentions_true_default"]
    assert m["explicit_disable_supported"] is True
    assert m["has_default_on_test"] is True
    assert m["has_explicit_disable_test"] is True
    assert m["maturity_artifact_present"] is True
    assert m["authorized_artifact_ready"] is True
    assert m["maturity_fallback_in_resolver"] is True


def test_verify_default_on_ok():
    result = verify_default_on_load(_root())
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["load_enabled_default"] is True
    assert ev["product_ask_recorded"] is True
    assert ev["edge_byte_stable"] is True
    assert ev["catalog"]["COGARCH-3505"] == "implemented"
    assert ev["catalog"]["next_open_35"] is None


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "ev.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3505"
    assert data["load_enabled_default"] is True


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase35():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3505").status == "implemented"
    assert catalog.next_open(35) is None


def test_build_evidence_schema():
    ev = build_evidence(_root())
    for k in ("ok", "load_enabled_default", "product_ask_recorded", "falsification"):
        assert k in ev
