"""COGARCH-3508 — deploy honesty / calibrated-load live unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.deploy_calibrated_live import (
    EVIDENCE_OUT_REL,
    EXPECTED_HASH,
    build_evidence,
    inspect_deploy_honesty_markers,
    verify_deploy_calibrated_live,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_deploy_honesty_markers():
    m = inspect_deploy_honesty_markers(_root())
    assert m["discover_repo_root"] is True
    assert m["fixture_rel_in_resolver"] is True
    assert m["embedded_maturity_prior"] is True
    assert m["maturity_content_hash_pin"] is True
    assert m["deploy_honesty_test"] is True
    assert m["maturity_runtime_present"] is True
    assert m["maturity_fixture_present"] is True
    assert m["hashes_match_expected"] is True
    assert m["refresh_syncs_maturity"] is True
    assert m["gitignore_allows_maturity"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["maturity_runtime_hash"] == EXPECTED_HASH
    assert m["maturity_fixture_hash"] == EXPECTED_HASH


def test_verify_deploy_calibrated_live_ok():
    live = {
        "weight_source_default": "fixed",
        "bytes_source": "plane_checkout",
        "fs_identity": "session",
        "homeostasis_fatigue": "threshold_up",
        "H_S": "2fbdd69458b5ba351d126f821e0e499b378b969fc36238c7a16c1ea719a558b7",
    }
    result = verify_deploy_calibrated_live(_root(), live_probe=live)
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["edge_byte_stable"] is True
    assert ev["mcp_tools_new"] == 0
    assert ev["catalog"]["COGARCH-3508"] == "implemented"
    assert ev["catalog"]["next_open_38"] is None
    assert ev["live_mcp"]["baseline_fixed"] is True


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "ev.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3508"
    assert data["expected_maturity_content_hash"] == EXPECTED_HASH


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase38():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3508").status == "implemented"
    assert catalog.next_open(38) is None


def test_build_evidence_schema():
    ev = build_evidence(_root())
    for k in (
        "ok",
        "claim",
        "root_cause",
        "operator_runbook_oneliner",
        "residual_risks",
        "falsification",
    ):
        assert k in ev
