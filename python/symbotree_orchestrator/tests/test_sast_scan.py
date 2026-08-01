"""Tests for the CI-1003 LangGraph differential SAST scan node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import sast_scan
from symbotree_orchestrator.graph import sast_scan_node
from symbotree_orchestrator.sast_scan import verify_sast_scan


def test_sast_scan_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "OBS-1301"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(sast_scan_node(state))
    assert result == {}


def test_sast_scan_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 2,
            "chunks": {
                "unsafe_exec_sarif": {"ok": True},
                "sast_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_sast_scan", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "CI-1003"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(sast_scan_node(state))
    assert result["execution"]["sast_scan"]["ok"] is True


def test_verify_sast_scan_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(sast_scan, "_cargo_available", lambda: False)
    monkeypatch.setattr(sast_scan, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_sast_scan(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
