"""Tests for the BOOTSTRAP-702 LangGraph self-optimize node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import self_optimize
from symbotree_orchestrator.graph import self_optimize_node
from symbotree_orchestrator.self_optimize import verify_self_optimize


def test_self_optimize_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "BOOTSTRAP-701"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(self_optimize_node(state))
    assert result == {}


def test_self_optimize_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "self_optimize_cli": {
                    "ok": True,
                    "bottleneck_detected": True,
                    "rewritten": True,
                    "halted_on_hash_match": True,
                    "improvement_ratio": 0.42,
                },
                "self_optimize_unit": {"ok": True},
                "self_optimize_fixture": {"ok": True},
            },
            "bottleneck_detected": True,
            "rewritten": True,
            "halted_on_hash_match": True,
            "improvement_ratio": 0.42,
        }

    monkeypatch.setattr(graph_mod, "verify_self_optimize", fake_verify)
    state = {
        "selected": {"id": "BOOTSTRAP-702"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(self_optimize_node(state))
    assert result["execution"]["self_optimize"]["ok"] is True
    assert result["execution"]["self_optimize"]["improvement_ratio"] == 0.42


def test_verify_self_optimize_skips_without_cargo(monkeypatch):
    async def skipped(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no cargo"}

    monkeypatch.setattr(self_optimize, "dispatch_self_optimize_cli", skipped)
    monkeypatch.setattr(self_optimize, "dispatch_self_optimize_unit", skipped)
    monkeypatch.setattr(self_optimize, "dispatch_self_optimize_fixture", skipped)
    result = asyncio.run(verify_self_optimize(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
