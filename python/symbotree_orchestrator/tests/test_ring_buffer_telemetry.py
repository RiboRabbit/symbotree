"""Tests for the INSTRUMENT-604 LangGraph ring-buffer telemetry node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import ring_buffer_telemetry
from symbotree_orchestrator.graph import ring_buffer_telemetry_node
from symbotree_orchestrator.ring_buffer_telemetry import verify_ring_buffer_telemetry


def test_ring_buffer_telemetry_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-602"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(ring_buffer_telemetry_node(state))
    assert result == {}


def test_ring_buffer_telemetry_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "ring_stress": {"ok": True},
                "ring_unit": {"ok": True},
                "daemon_ring_mcp": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_ring_buffer_telemetry", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-604"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(ring_buffer_telemetry_node(state))
    assert result["execution"]["ring_buffer_telemetry"]["ok"] is True


def test_verify_ring_buffer_telemetry_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(ring_buffer_telemetry, "_cargo_available", lambda: False)
    result = asyncio.run(verify_ring_buffer_telemetry(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
