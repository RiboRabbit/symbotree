"""Tests for the QUANT-903 LangGraph Z3 structural risk-gate node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import quant_risk_gate
from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.graph import quant_risk_gate_node
from symbotree_orchestrator.quant_risk_gate import verify_quant_risk_gate


def test_quant_risk_gate_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "QUANT-902"},
        "apply": True,
        "execution": {},
    }
    result = asyncio.run(quant_risk_gate_node(state))
    assert result == {}


def test_quant_risk_gate_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "risk_gate_accept": {"ok": True, "module_admitted": True},
                "risk_gate_reject": {"ok": True, "risk_bypass_flagged": True},
                "risk_gate_unit": {"ok": True},
            },
            "has_accept": True,
            "has_reject": True,
        }

    monkeypatch.setattr(graph_mod, "verify_quant_risk_gate", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "QUANT-903"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(quant_risk_gate_node(state))
    assert result["execution"]["quant_risk_gate"]["ok"] is True


def test_verify_quant_risk_gate_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(quant_risk_gate, "_cargo_available", lambda: False)
    monkeypatch.setattr(quant_risk_gate, "locate_symbotree_binary", lambda _root: None)
    result = asyncio.run(verify_quant_risk_gate(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
