"""Tests for the CTXPACK-1801 LangGraph `pack_context` validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import pack_context_validate_node
from symbotree_orchestrator.pack_context_validate import (
    PACK_CONTEXT_CHUNKS,
    PRE_CTXPACK_1801_EDGE_TOOLS,
    check_catalog_status,
    check_dispatch_and_budget_clamp,
    check_edge_invariant,
    check_secret_hygiene,
    check_tool_catalog_contract,
    verify_pack_context,
)


def test_pack_context_validate_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert result == {}


def test_pack_context_validate_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert "Skipped pack_context" in result["messages"][0]


def test_pack_context_validate_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {},
            "ticket": "CTXPACK-1801",
            "tool_name": "pack_context",
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_next_open": "CTXPACK-1802",
        }

    monkeypatch.setattr(graph_mod, "verify_pack_context", fake_verify)
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert result["execution"]["pack_context"]["ok"] is True
    assert "pack_context CTXPACK-1801" in result["messages"][0]
    assert "next_open=CTXPACK-1802" in result["messages"][0]


def test_tool_catalog_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_tool_catalog_contract(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_dispatch_and_budget_clamp_ok():
    root = repo_root_from(Path(__file__))
    result = check_dispatch_and_budget_clamp(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_edge_invariant_unchanged():
    root = repo_root_from(Path(__file__))
    result = check_edge_invariant(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["edge_tool_list_unchanged"] is True
    assert result["widens_public_cloud_run"] is False
    assert len(PRE_CTXPACK_1801_EDGE_TOOLS) == 8


def test_catalog_status_marks_1801_implemented_and_1802_tracked():
    root = repo_root_from(Path(__file__))
    result = check_catalog_status(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["ctxpack_1801_implemented"] is True
    assert result["required"]["ctxpack_1802_tracked"] is True


def test_verify_pack_context_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_pack_context(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(PACK_CONTEXT_CHUNKS)
    assert result["tool_name"] == "pack_context"
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    # After CTXPACK-1802, catalog next-open is none; while 1802 was pending
    # it reported CTXPACK-1802. Accept either closed or transitional value.
    assert result["catalog_next_open"] in (None, "CTXPACK-1802")
