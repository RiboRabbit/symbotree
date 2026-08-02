"""Tests for the SELFOPT-1701 LangGraph private MCP control plane node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import private_mcp_plane_node
from symbotree_orchestrator.private_mcp_plane import (
    DOCS_REL_PATH,
    PRIVATE_MCP_PLANE_CHUNKS,
    check_allowlist_markers,
    check_cursor_stdio_contract,
    check_runbook_docs,
    check_validate_script,
    verify_private_mcp_plane,
)


def test_private_mcp_plane_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1606"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(private_mcp_plane_node(state))
    assert result == {}


def test_private_mcp_plane_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1701"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(private_mcp_plane_node(state))
    assert "Skipped private MCP plane" in result["messages"][0]


def test_private_mcp_plane_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "cursor_stdio_contract": {"ok": True},
                "allowlist_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "private_plane": True,
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_private_host": False,
            "widens_public_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_private_mcp_plane", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1701"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(private_mcp_plane_node(state))
    assert result["execution"]["private_mcp_plane"]["ok"] is True
    assert "Private MCP plane SELFOPT-1701" in result["messages"][0]


def test_runbook_stdio_allowlist_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    stdio = check_cursor_stdio_contract(root)
    assert stdio["ok"] is True, (stdio.get("missing"), stdio.get("secret_hits"))
    allow = check_allowlist_markers(root)
    assert allow["ok"] is True, allow.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (validate.get("missing"), validate.get("script_error"))
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_private_mcp_plane_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_private_mcp_plane(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(PRIVATE_MCP_PLANE_CHUNKS)
    assert result["private_plane"] is True
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_private_host"] is False
    assert result["widens_public_cloud_run"] is False
