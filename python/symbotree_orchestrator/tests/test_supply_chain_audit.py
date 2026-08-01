"""Tests for the SECURITY-801 LangGraph supply-chain audit node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import supply_chain_audit
from symbotree_orchestrator.graph import supply_chain_audit_node
from symbotree_orchestrator.supply_chain_audit import verify_supply_chain_audit


def test_supply_chain_audit_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "CI-1003"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(supply_chain_audit_node(state))
    assert result == {}


def test_supply_chain_audit_node_apply(monkeypatch):
    async def fake_verify(_root):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "malicious_blocked": {"ok": True},
                "benign_admitted": {"ok": True},
                "supply_unit": {"ok": True},
            },
        }

    monkeypatch.setattr(graph_mod, "verify_supply_chain_audit", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "SECURITY-801"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(supply_chain_audit_node(state))
    assert result["execution"]["supply_chain_audit"]["ok"] is True


def test_verify_supply_chain_audit_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(supply_chain_audit, "_cargo_available", lambda: False)
    monkeypatch.setattr(supply_chain_audit, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_supply_chain_audit(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
    for chunk in result["chunks"].values():
        assert chunk.get("skipped") is True
