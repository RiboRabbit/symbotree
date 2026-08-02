"""Tests for the AUTONOMY-1506 LangGraph closed-loop promote node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.closed_loop import (
    REQUIRED_DOCS,
    REQUIRED_WORKFLOWS,
    check_gate_surface,
    verify_closed_loop,
)
from symbotree_orchestrator.graph import closed_loop_node


def test_closed_loop_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "AUTONOMY-1505"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(closed_loop_node(state))
    assert result == {}


def test_closed_loop_node_dry_run_skips():
    state = {
        "selected": {"id": "AUTONOMY-1506"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(closed_loop_node(state))
    assert "Skipped closed-loop" in result["messages"][0]


def test_closed_loop_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "gate_surface": {"ok": True},
                "dry_run_plan": {"ok": True},
                "apply_sandbox": {"ok": True},
                "rollback_regression": {"ok": True},
            },
            "main_untouched": True,
            "force_push_main": False,
        }

    monkeypatch.setattr(graph_mod, "verify_closed_loop", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1506"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(closed_loop_node(state))
    assert result["execution"]["closed_loop"]["ok"] is True
    assert "Closed-loop AUTONOMY-1506" in result["messages"][0]


def test_gate_surface_present():
    root = repo_root_from(Path(__file__))
    gate = check_gate_surface(root)
    assert gate["ok"] is True, gate
    for path in REQUIRED_WORKFLOWS:
        assert (root / path).is_file(), path
    for path in REQUIRED_DOCS:
        assert (root / path).is_file(), path


def test_verify_closed_loop_skips_without_binary(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped_cli(
        _root: Path, *, apply: bool, force_regression: bool = False
    ) -> dict:
        del apply, force_regression
        return {"ok": False, "skipped": True, "reason": "no binary"}

    monkeypatch.setattr(
        "symbotree_orchestrator.closed_loop.dispatch_closed_loop_cli", skipped_cli
    )
    result = asyncio.run(verify_closed_loop(root))
    assert result["skipped"] is True
