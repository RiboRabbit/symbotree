"""Tests for the QUANT-901 LangGraph Python→C++ translation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import quant_translate
from symbotree_orchestrator.graph import quant_translate_node
from symbotree_orchestrator.quant_translate import verify_quant_translate


def test_quant_translate_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "SECURITY-802"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_translate_node(state))
    assert result == {}


def test_quant_translate_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "ma_crossover": {"ok": True},
                "black_scholes": {"ok": True},
                "quant_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_quant_translate", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "QUANT-901"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_translate_node(state))
    assert result["execution"]["quant_translate"]["ok"] is True


def test_verify_quant_translate_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(quant_translate, "_cargo_available", lambda: False)
    monkeypatch.setattr(quant_translate, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_quant_translate(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
