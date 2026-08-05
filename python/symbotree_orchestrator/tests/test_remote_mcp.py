"""Tests for the AUTONOMY-1502 LangGraph remote MCP gateway node."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import remote_mcp
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import remote_mcp_node
from symbotree_orchestrator.remote_mcp import verify_remote_mcp
from symbotree_orchestrator.rpc_daemon import locate_symbotreed_binary as locate_daemon


def test_remote_mcp_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "AUTONOMY-1501"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(remote_mcp_node(state))
    assert result == {}


def test_remote_mcp_node_dry_run_skips():
    state = {
        "selected": {"id": "AUTONOMY-1502"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(remote_mcp_node(state))
    assert "Skipped remote MCP" in result["messages"][0]


def test_remote_mcp_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "auth_failure": {"ok": True},
                "tools_list": {"ok": True},
                "remote_query_scan": {"ok": True},
                "cursor_config": {"ok": True},
            },
            "listen": "127.0.0.1:8741",
            "allowlist": "autonomy",
        }

    monkeypatch.setattr(graph_mod, "verify_remote_mcp", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1502"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(remote_mcp_node(state))
    assert result["execution"]["remote_mcp"]["ok"] is True
    assert "Remote MCP AUTONOMY-1502" in result["messages"][0]


def test_cursor_config_docs_present():
    root = repo_root_from(Path(__file__))
    result = remote_mcp._check_cursor_config(root)
    assert result["ok"] is True, result.get("missing")


def test_verify_remote_mcp_skips_without_binary(monkeypatch):
    monkeypatch.setattr(remote_mcp, "locate_symbotreed_binary", lambda _root: None)
    monkeypatch.setattr(remote_mcp, "cargo_available", lambda: False)
    result = asyncio.run(verify_remote_mcp(Path(".")))
    assert result["skipped"] is True


@pytest.mark.integration
def test_remote_mcp_live_contract():
    """DoD: auth fail + tools/list + query_ast_node + read-only scan."""
    root = repo_root_from(Path(__file__))
    if locate_daemon(root) is None and remote_mcp.shutil.which("cargo") is None:
        return
    result = asyncio.run(verify_remote_mcp(root))
    if result.get("skipped"):
        return
    assert result["ok"] is True, result
    assert result["chunks"]["auth_failure"]["ok"] is True
    assert result["chunks"]["tools_list"]["ok"] is True
    assert result["chunks"]["remote_query_scan"]["ok"] is True
    assert result["chunks"]["cursor_config"]["ok"] is True
    assert "execute_ast_surgery" not in (result["chunks"]["tools_list"].get("tool_names") or [])
