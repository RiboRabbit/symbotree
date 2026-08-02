"""Tests for the SELFOPT-1703 LangGraph MCP gap bridge node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import mcp_gap_bridge_node
from symbotree_orchestrator.mcp_gap_bridge import (
    DOCS_REL_PATH,
    MCP_GAP_BRIDGE_CHUNKS,
    check_cli_mcp_contracts,
    check_edge_gate_markers,
    check_runbook_docs,
    check_validate_script,
    verify_mcp_gap_bridge,
)


def test_mcp_gap_bridge_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SELFOPT-1702"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(mcp_gap_bridge_node(state))
    assert result == {}


def test_mcp_gap_bridge_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1703"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(mcp_gap_bridge_node(state))
    assert "Skipped MCP gap bridge" in result["messages"][0]


def test_mcp_gap_bridge_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "cli_mcp_contracts": {"ok": True},
                "edge_gate_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "mcp_gap_bridge": True,
            "bridge_mode": "cursor_agent_playbook",
            "mcp_surface_growth": "none",
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_private_host": False,
            "widens_public_cloud_run": False,
            "never_disable_z3_bmc_decoder": True,
        }

    monkeypatch.setattr(graph_mod, "verify_mcp_gap_bridge", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1703"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(mcp_gap_bridge_node(state))
    assert result["execution"]["mcp_gap_bridge"]["ok"] is True
    assert "MCP gap bridge SELFOPT-1703" in result["messages"][0]


def test_runbook_contracts_edge_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    contracts = check_cli_mcp_contracts(root)
    assert contracts["ok"] is True, (
        contracts.get("missing"),
        contracts.get("secret_hits"),
    )
    edge = check_edge_gate_markers(root)
    assert edge["ok"] is True, edge.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (
        validate.get("missing"),
        validate.get("script_error"),
    )
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_mcp_gap_bridge_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcp_gap_bridge(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(MCP_GAP_BRIDGE_CHUNKS)
    assert result["mcp_gap_bridge"] is True
    assert result["bridge_mode"] == "cursor_agent_playbook"
    assert result["mcp_surface_growth"] == "none"
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_private_host"] is False
    assert result["widens_public_cloud_run"] is False
    assert result["never_disable_z3_bmc_decoder"] is True
