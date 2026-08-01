"""Tests for the SECURITY-802 LangGraph surgical vuln-patch node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import vuln_patch
from symbotree_orchestrator.graph import vuln_patch_node
from symbotree_orchestrator.vuln_patch import verify_vuln_patch


def test_vuln_patch_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "SECURITY-801"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(vuln_patch_node(state))
    assert result == {}


def test_vuln_patch_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "sql_and_buffer_patch": {"ok": True},
                "safe_sibling_noop": {"ok": True},
                "vuln_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_vuln_patch", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "SECURITY-802"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(vuln_patch_node(state))
    assert result["execution"]["vuln_patch"]["ok"] is True


def test_verify_vuln_patch_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(vuln_patch, "_cargo_available", lambda: False)
    monkeypatch.setattr(vuln_patch, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_vuln_patch(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
