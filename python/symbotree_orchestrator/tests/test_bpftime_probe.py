"""Tests for the INSTRUMENT-601 LangGraph bpftime probe node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import bpftime_probe
from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.bpftime_probe import verify_bpftime_probe
from symbotree_orchestrator.graph import bpftime_probe_node


def test_bpftime_probe_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "QA-1202"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(bpftime_probe_node(state))
    assert result == {}


def test_bpftime_probe_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "attach_suite": {"ok": True},
                "overhead_bench": {"ok": True},
                "daemon_mcp": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_bpftime_probe", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "INSTRUMENT-601"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(bpftime_probe_node(state))
    assert result["execution"]["bpftime_probe"]["ok"] is True


def test_verify_bpftime_probe_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(bpftime_probe, "_cargo_available", lambda: False)

    async def boom(*_a, **_k):
        raise AssertionError("should not run cargo")

    monkeypatch.setattr(bpftime_probe, "dispatch_attach_suite", boom)
    result = asyncio.run(verify_bpftime_probe(Path(".")))
    assert result["skipped"] is True
