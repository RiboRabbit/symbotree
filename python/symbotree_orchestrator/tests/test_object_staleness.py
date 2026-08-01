"""Tests for the INSTRUMENT-602 LangGraph object-staleness probe node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import object_staleness
from symbotree_orchestrator.graph import object_staleness_node
from symbotree_orchestrator.object_staleness import verify_object_staleness


def test_object_staleness_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-601"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(object_staleness_node(state))
    assert result == {}


def test_object_staleness_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "staleness_suite": {"ok": True},
                "exception_unit": {"ok": True},
                "daemon_staleness_mcp": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_object_staleness", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-602"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(object_staleness_node(state))
    assert result["execution"]["object_staleness"]["ok"] is True


def test_verify_object_staleness_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(object_staleness, "_cargo_available", lambda: False)
    result = asyncio.run(verify_object_staleness(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
