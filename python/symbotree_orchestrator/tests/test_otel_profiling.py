"""Tests for the OBS-1301 LangGraph OpenTelemetry profiling node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import otel_profiling
from symbotree_orchestrator.graph import otel_profiling_node
from symbotree_orchestrator.otel_profiling import verify_otel_profiling


def test_otel_profiling_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-604"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(otel_profiling_node(state))
    assert result == {}


def test_otel_profiling_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 2,
            "chunks": {
                "cli_json_spans": {"ok": True},
                "cli_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_otel_profiling", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "OBS-1301"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(otel_profiling_node(state))
    assert result["execution"]["otel_profiling"]["ok"] is True


def test_verify_otel_profiling_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(otel_profiling, "_cargo_available", lambda: False)
    result = asyncio.run(verify_otel_profiling(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
