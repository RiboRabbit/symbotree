"""Tests for the AUTONOMY-1503 LangGraph architect-inventory node."""

from __future__ import annotations

import asyncio
import json
from pathlib import Path

import pytest

from symbotree_orchestrator import architect_inventory
from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.architect_inventory import (
    REQUIRED_COMPONENTS,
    check_crate_coverage,
    detect_missing_crates,
    verify_architect_inventory,
)
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import architect_inventory_node


def test_architect_inventory_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "AUTONOMY-1502"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(architect_inventory_node(state))
    assert result == {}


def test_architect_inventory_node_dry_run_skips():
    state = {
        "selected": {"id": "AUTONOMY-1503"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(architect_inventory_node(state))
    assert "Skipped architect-inventory" in result["messages"][0]


def test_architect_inventory_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {
                "crate_coverage": {"ok": True},
                "host_parse_inventory": {"ok": True},
                "asg_surfaces": {"ok": True},
                "sast_surfaces": {"ok": True},
                "benchmark_surfaces": {"ok": True},
            },
            "structural_ok": True,
            "component_count": 11,
            "finding_count": 40,
            "h_node_linked_findings": 20,
        }

    monkeypatch.setattr(graph_mod, "verify_architect_inventory", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1503"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(architect_inventory_node(state))
    assert result["execution"]["architect_inventory"]["ok"] is True
    assert "Architect inventory AUTONOMY-1503" in result["messages"][0]


def test_crate_coverage_complete():
    root = repo_root_from(Path(__file__))
    coverage = check_crate_coverage(root)
    assert coverage["ok"] is True, coverage.get("missing")
    assert coverage["required_count"] == len(REQUIRED_COMPONENTS) == 11
    assert coverage["present_count"] == 11
    assert detect_missing_crates(root) == []


def test_missing_crate_detection_fails(tmp_path: Path):
    # Empty tree → every required crate missing.
    missing = detect_missing_crates(tmp_path)
    assert len(missing) == len(REQUIRED_COMPONENTS)
    coverage = check_crate_coverage(tmp_path)
    assert coverage["ok"] is False
    assert coverage["missing"] == missing


def test_verify_architect_inventory_skips_without_binary(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped_inventory(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_asg(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_sast(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_bench(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no binary"}

    monkeypatch.setattr(architect_inventory, "dispatch_host_parse_inventory", skipped_inventory)
    monkeypatch.setattr(architect_inventory, "dispatch_asg_surfaces", skipped_asg)
    monkeypatch.setattr(architect_inventory, "dispatch_sast_surfaces", skipped_sast)
    monkeypatch.setattr(architect_inventory, "dispatch_benchmark_surfaces", skipped_bench)
    result = asyncio.run(verify_architect_inventory(root))
    assert result["structural_ok"] is True
    assert result["ok"] is True


@pytest.mark.integration
def test_stable_inventory_json_from_fixture_subset():
    """DoD: fixture subset produces stable inventory JSON (when binary available)."""
    root = repo_root_from(Path(__file__))
    if (
        architect_inventory.locate_symbotree_binary(root) is None
        and architect_inventory.shutil.which("cargo") is None
    ):
        return

    first = asyncio.run(architect_inventory.dispatch_host_parse_inventory(root))
    if first.get("skipped"):
        return
    assert first["ok"] is True, first
    assert first["component_count"] == 11
    assert first["h_node_linked_findings"] > 0
    inv = first["inventory"]
    assert inv["ticket"] == "AUTONOMY-1503"
    assert inv["missing_crates"] == []
    for component in inv["components"]:
        assert component["present"] is True
        assert component.get("root_h_node")
        assert component.get("entrypoint")
    findings = inv["findings"]
    assert all(f.get("path") for f in findings)

    second = asyncio.run(architect_inventory.dispatch_host_parse_inventory(root))
    assert second["ok"] is True
    assert first["finding_count"] == second["finding_count"]
    assert first["fixture_subset"] == second["fixture_subset"]
    # Stable findings payload (sorted in Rust).
    assert json.dumps(first["inventory"]["findings"], sort_keys=True) == json.dumps(
        second["inventory"]["findings"], sort_keys=True
    )
