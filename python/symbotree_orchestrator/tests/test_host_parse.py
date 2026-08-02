"""Tests for the BOOTSTRAP-701 LangGraph host-parse node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import host_parse
from symbotree_orchestrator.graph import host_parse_node
from symbotree_orchestrator.host_parse import verify_host_parse


def test_host_parse_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "QUANT-904"},
        "apply": True,
        "execution": {},
    }
    result = asyncio.run(host_parse_node(state))
    assert result == {}


def test_host_parse_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "host_parse_cli": {"ok": True, "error_free": True, "parity_ok": True},
                "host_parse_unit": {"ok": True},
                "host_parse_parity_script": {"ok": True},
            },
            "error_free": True,
            "parity_ok": True,
            "functions_mapped": 10,
        }

    monkeypatch.setattr(graph_mod, "verify_host_parse", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "BOOTSTRAP-701"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(host_parse_node(state))
    assert result["execution"]["host_parse"]["ok"] is True


def test_verify_host_parse_skips_without_cargo(monkeypatch):
    async def skipped(_root: Path, **_kwargs) -> dict:
        return {"ok": False, "skipped": True, "reason": "unavailable"}

    monkeypatch.setattr(host_parse, "dispatch_host_parse_cli", skipped)
    monkeypatch.setattr(host_parse, "dispatch_host_parse_unit", skipped)
    monkeypatch.setattr(host_parse, "dispatch_host_parse_parity_script", skipped)
    result = asyncio.run(verify_host_parse(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False
