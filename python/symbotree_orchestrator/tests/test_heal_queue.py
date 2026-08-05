"""Tests for the AUTONOMY-1504 LangGraph self-heal queue node."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import heal_queue
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import heal_queue_node
from symbotree_orchestrator.heal_queue import (
    REQUIRED_SAMPLE_FILES,
    check_sample_fixtures,
    verify_heal_queue,
)


def test_heal_queue_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "AUTONOMY-1503"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(heal_queue_node(state))
    assert result == {}


def test_heal_queue_node_dry_run_skips():
    state = {
        "selected": {"id": "AUTONOMY-1504"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(heal_queue_node(state))
    assert "Skipped heal-queue" in result["messages"][0]


def test_heal_queue_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "inject_bug_fixture": {"ok": True},
                "synthetic_ingest": {"ok": True},
                "benign_dedupe": {"ok": True},
                "mcp_list_queue": {"ok": True},
            },
            "item_count": 6,
            "bug_component": "bootstrap",
        }

    monkeypatch.setattr(graph_mod, "verify_heal_queue", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1504"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(heal_queue_node(state))
    assert result["execution"]["heal_queue"]["ok"] is True
    assert "Heal queue AUTONOMY-1504" in result["messages"][0]


def test_sample_fixtures_present():
    root = repo_root_from(Path(__file__))
    fixtures = check_sample_fixtures(root)
    assert fixtures["ok"] is True, fixtures.get("missing")
    assert fixtures["present_count"] == len(REQUIRED_SAMPLE_FILES)


def test_verify_heal_queue_skips_without_binary(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped_inject(_root: Path, *, queue_path: Path) -> dict:
        del queue_path
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_ingest(_root: Path, *, queue_path: Path) -> dict:
        del queue_path
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_dedupe(_root: Path, *, queue_path: Path) -> dict:
        del queue_path
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_mcp(_root: Path, *, queue_path: Path) -> dict:
        del queue_path
        return {"ok": False, "skipped": True, "reason": "no binary"}

    monkeypatch.setattr(heal_queue, "dispatch_inject_bug_fixture", skipped_inject)
    monkeypatch.setattr(heal_queue, "dispatch_synthetic_ingest", skipped_ingest)
    monkeypatch.setattr(heal_queue, "dispatch_benign_dedupe", skipped_dedupe)
    monkeypatch.setattr(heal_queue, "dispatch_mcp_list_queue", skipped_mcp)
    result = asyncio.run(verify_heal_queue(root))
    assert result["skipped"] is True
    assert result["ok"] is True


@pytest.mark.integration
def test_verify_heal_queue_live():
    """DoD live path when cargo/binary available: inject + ingest + dedupe."""
    root = repo_root_from(Path(__file__))
    if heal_queue._symbotree_cmd(root) is None:
        return
    result = asyncio.run(verify_heal_queue(root))
    assert result["ok"] is True, result
    assert int(result.get("item_count") or 0) >= 5
    assert result.get("bug_component") == "bootstrap"
