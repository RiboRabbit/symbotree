"""WORLD-3404 daemon weight load path tests (default-off)."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.sigma_outcome_ingest import FROZEN_AUTONOMY_EDGE_TOOLS
from symbotree_orchestrator.sigma_weight_load import (
    EXPECTED_CONTENT_HASH,
    LOAD_FLAG,
    build_evidence,
    verify_sigma_weight_load,
    write_evidence,
)
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS as CLINIC_EDGE


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_load_flag_default_off_and_honesty_markers():
    root = _root()
    evidence = build_evidence(root)
    assert evidence["default_weight_source"] == "fixed"
    assert evidence["load_enabled_default"] is False
    assert evidence["load_flag"] == LOAD_FLAG
    assert evidence["promote_ready"] is False
    markers = evidence["ontology_markers"]
    assert markers["has_load_flag"] is True
    assert markers["has_override_env"] is True
    assert markers["has_weight_source"] is True
    assert markers["documents_default_off"] is True
    assert markers["has_calibrated_prefix"] is True
    assert markers["has_override_prefix"] is True


def test_content_hash_echoes_3403_authority():
    root = _root()
    echo = build_evidence(root)["artifact_authority"]
    assert echo["expected_content_hash"] == EXPECTED_CONTENT_HASH
    assert echo["training_report_content_hash"] == EXPECTED_CONTENT_HASH
    assert echo["content_hash_match"] is True
    assert echo["promote_ready_3403"] is False
    assert echo["artifact_rewritten"] is False


def test_edge_byte_stable_and_no_new_mcp_tools():
    root = _root()
    edge = build_evidence(root)["edge"]
    assert edge["AUTONOMY_EDGE_TOOLS_byte_stable"] is True
    assert edge["pack_context_on_edge"] is False
    assert edge["mcp_tools_new"] == 0
    assert sorted(edge["AUTONOMY_EDGE_TOOLS"]) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert sorted(edge["AUTONOMY_EDGE_TOOLS"]) == sorted(CLINIC_EDGE)


def test_write_evidence_and_verify(tmp_path: Path):
    root = _root()
    out = tmp_path / "WORLD-3404-load-path-evidence.json"
    result = write_evidence(root, path=out)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3404"
    assert out.is_file()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "WORLD-3404"
    assert data["default_weight_source"] == "fixed"
    assert data["load_enabled_default"] is False
    assert data["promote_ready"] is False
    assert data["artifact_authority"]["expected_content_hash"] == EXPECTED_CONTENT_HASH
    assert data["artifact_authority"]["training_report_content_hash"] == EXPECTED_CONTENT_HASH
    assert data["artifact_authority"]["content_hash_match"] is True


def test_write_evidence_skips_committed_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    before = (root / "docs/project-files/14-world/WORLD-3404-load-path-evidence.json").read_bytes()
    result = write_evidence(root)
    after = (root / "docs/project-files/14-world/WORLD-3404-load-path-evidence.json").read_bytes()
    assert result["ok"] is True
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_verify_helper_ok():
    root = _root()
    # Catalog must already be flipped to implemented for verify to pass.
    catalog = load_catalog(root)
    assert catalog.get("WORLD-3404").status == "implemented"
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None
    result = verify_sigma_weight_load(root)
    assert result["ok"] is True


def test_catalog_3404_and_3405_implemented_phase29_closed():
    catalog = load_catalog(_root())
    assert catalog.get("WORLD-3403").status == "implemented"
    assert catalog.get("WORLD-3404").status == "implemented"
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None
