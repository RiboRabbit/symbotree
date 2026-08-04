"""Tests for CLI-1102 MCP/RPC daemon LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import rpc_daemon
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import rpc_daemon_node
from symbotree_orchestrator.rpc_daemon import (
    locate_symbotreed_binary,
    verify_rpc_daemon,
)


def test_verify_rpc_daemon_skips_without_binary(monkeypatch):
    monkeypatch.setattr(rpc_daemon, "locate_symbotreed_binary", lambda _root: None)
    monkeypatch.setattr(rpc_daemon, "cargo_available", lambda: False)
    result = asyncio.run(verify_rpc_daemon(Path(".")))
    assert result["skipped"] is True


def test_rpc_daemon_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "CLI-1101"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(rpc_daemon_node(state))
    assert result == {}


def test_rpc_daemon_node_apply(monkeypatch):
    async def fake_verify(root, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "concurrent": {"successes": 8, "dropped_connections": 0},
        }

    # graph.py binds the symbol at import time; patch the graph module binding.
    import symbotree_orchestrator.graph as graph_mod

    monkeypatch.setattr(graph_mod, "verify_rpc_daemon", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "CLI-1102"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(rpc_daemon_node(state))
    assert result["execution"]["rpc_daemon"]["ok"] is True
    assert "RPC-daemon CLI-1102" in result["messages"][0]


@pytest.mark.integration
def test_rpc_daemon_live_agent_simulation():
    """DoD: Python client simulates an external AI agent over UNIX sockets."""
    root = repo_root_from(Path(__file__))
    if locate_symbotreed_binary(root) is None and not rpc_daemon.cargo_available():
        return
    result = asyncio.run(verify_rpc_daemon(root))
    if result.get("skipped"):
        return
    assert result["ok"] is True, result
    assert result["tools"]["ok"] is True
    assert result["query_ast_node"]["ok"] is True
    assert result["execute_ast_surgery"]["ok"] is True
    assert result["concurrent"]["dropped_connections"] == 0
    assert result["concurrent"]["successes"] == result["concurrent"]["clients"]
