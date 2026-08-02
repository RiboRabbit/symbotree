"""Tests for the QUANT-904 LangGraph eBPF latency-profiling node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import quant_latency_profile
from symbotree_orchestrator.graph import quant_latency_profile_node
from symbotree_orchestrator.quant_latency_profile import verify_quant_latency_profile


def test_quant_latency_profile_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "QUANT-903"},
        "apply": True,
        "execution": {},
    }
    result = asyncio.run(quant_latency_profile_node(state))
    assert result == {}


def test_quant_latency_profile_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "latency_profile_cli": {"ok": True, "hashes_correlated": True},
                "latency_profile_unit": {"ok": True},
                "latency_profile_hf": {"ok": True},
            },
            "hashes_correlated": True,
            "pgo_ready": True,
        }

    monkeypatch.setattr(graph_mod, "verify_quant_latency_profile", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "QUANT-904"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_latency_profile_node(state))
    assert result["execution"]["quant_latency_profile"]["ok"] is True


def test_verify_quant_latency_profile_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(quant_latency_profile, "_cargo_available", lambda: False)
    monkeypatch.setattr(quant_latency_profile, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_quant_latency_profile(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
