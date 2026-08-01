"""Tests for the QUANT-902 LangGraph execution-module node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import quant_module
from symbotree_orchestrator.graph import quant_module_node
from symbotree_orchestrator.quant_module import verify_quant_module


def test_quant_module_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "QUANT-901"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_module_node(state))
    assert result == {}


def test_quant_module_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "ma_module_bench": {"ok": True},
                "bs_module": {"ok": True},
                "quant_module_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_quant_module", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "QUANT-902"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_module_node(state))
    assert result["execution"]["quant_module"]["ok"] is True


def test_verify_quant_module_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(quant_module, "_cargo_available", lambda: False)
    monkeypatch.setattr(quant_module, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_quant_module(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
