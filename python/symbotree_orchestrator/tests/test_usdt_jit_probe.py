"""Tests for the INSTRUMENT-603 LangGraph USDT JIT probe node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import usdt_jit_probe
from symbotree_orchestrator.graph import usdt_jit_probe_node
from symbotree_orchestrator.usdt_jit_probe import verify_usdt_jit_probe


def test_usdt_jit_probe_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-601"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(usdt_jit_probe_node(state))
    assert result == {}


def test_usdt_jit_probe_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "decoder_inject": {"ok": True},
                "gc_stability": {"ok": True},
                "daemon_usdt_mcp": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_usdt_jit_probe", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-603"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(usdt_jit_probe_node(state))
    assert result["execution"]["usdt_jit_probe"]["ok"] is True


def test_verify_usdt_jit_probe_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(usdt_jit_probe, "_cargo_available", lambda: False)
    result = asyncio.run(verify_usdt_jit_probe(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
