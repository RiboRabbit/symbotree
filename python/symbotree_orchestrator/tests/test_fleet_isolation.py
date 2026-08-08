"""COGARCH-3507 — fleet Phase 0 isolation unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.fleet_isolation import (
    EVIDENCE_OUT_REL,
    refuse_cross_tenant_merge,
    run_adversarial_suite,
    tenant_world_id,
    verify_fleet_phase0,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_tenant_partition_and_refuse():
    a = tenant_world_id("alpha")
    b = tenant_world_id("beta")
    r = refuse_cross_tenant_merge(a, b, weights_a={"x": 1}, weights_b={"y": 2})
    assert r["same_tenant"] is False
    assert r["merge_allowed"] is False
    assert r["cross_tenant_leakage"] == 0


def test_shared_object_leak_detected():
    shared = {"w": [1.0]}
    r = refuse_cross_tenant_merge(
        tenant_world_id("a"),
        tenant_world_id("b"),
        weights_a=shared,
        weights_b=shared,
    )
    assert r["cross_tenant_leakage"] == 1


def test_adversarial_suite_ok():
    suite = run_adversarial_suite()
    assert suite["ok"] is True
    assert suite["cross_tenant_merge_refused"] is True


def test_verify_fleet_ok():
    result = verify_fleet_phase0(_root())
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["fleet_phase0"] is True
    assert ev["cross_tenant_leakage"] == 0
    assert set(ev["epochs_opened"]) >= {"E2", "E3", "E4", "E5", "E6", "E∞"}
    assert ev["catalog"]["next_open_37"] is None


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "fleet.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3507"


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase37():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3507").status == "implemented"
    assert catalog.next_open(37) is None
