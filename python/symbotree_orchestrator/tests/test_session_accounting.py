"""Tests for the CTXPACK-1802 LangGraph session-accounting validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import session_accounting_validate_node
from symbotree_orchestrator.session_accounting import (
    FILE_REDUCTION_TARGET,
    PUBLIC_EDGE_TOOLS,
    SESSION_ACCOUNTING_CHUNKS,
    SESSION_REDUCTION_TARGET,
    check_cursor_config_contract,
    check_edge_and_catalog,
    check_prompt_pack_contract,
    check_secret_hygiene,
    check_session_metrics,
    verify_session_accounting,
)


def test_session_accounting_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert result == {}


def test_session_accounting_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert "Skipped session accounting" in result["messages"][0]


def test_session_accounting_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {},
            "ticket": "CTXPACK-1802",
            "session_reduction_ratio": 0.5188,
            "session_target": SESSION_REDUCTION_TARGET,
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_epic": "CTXPACK-1800",
            "catalog_epic_complete": True,
            "catalog_next_open": None,
        }

    monkeypatch.setattr(graph_mod, "verify_session_accounting", fake_verify)
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert result["execution"]["session_accounting"]["ok"] is True
    assert "session accounting CTXPACK-1802" in result["messages"][0]
    assert "epic=CTXPACK-1800" in result["messages"][0]
    assert "epic_complete=True" in result["messages"][0]
    assert "next_open=None" in result["messages"][0]


def test_cursor_config_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_cursor_config_contract(root)
    assert result["ok"] is True, result.get("missing")
    assert "symbotree-local" in result["servers"]
    assert "symbotree-cloud-run" in result["servers"]


def test_prompt_pack_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_prompt_pack_contract(root)
    assert result["ok"] is True, result.get("missing")


def test_session_metrics_meet_the_dod():
    root = repo_root_from(Path(__file__))
    result = check_session_metrics(root)
    assert result["ok"] is True, result.get("missing")
    assert result["session_reduction_ratio"] >= SESSION_REDUCTION_TARGET
    assert result["min_file_reduction_ratio"] >= FILE_REDUCTION_TARGET
    assert result["fixture_count"] == 10
    assert result["task_count"] >= 10


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))
    assert result["secret_hits"] == []
    assert result["allow_all_grants"] == []


def test_edge_invariants_and_catalog_closure():
    root = repo_root_from(Path(__file__))
    result = check_edge_and_catalog(root)
    assert result["ok"] is True, result.get("missing")
    assert result["edge_tools"] == sorted(PUBLIC_EDGE_TOOLS)
    assert "pack_context" not in result["edge_tools"]
    assert result["required"]["ctxpack_1804_implemented"] is True
    # CTXPACK-1800 is closed, but CTXPACK-1900 continues the epic: the node
    # reports the next open ticket rather than requiring an empty catalog.
    assert result["pending_ctxpack"] == ["CTXPACK-1902"]
    assert result["next_open"] == "CTXPACK-1902"
    assert result["widens_public_cloud_run"] is False


def test_verify_session_accounting_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_session_accounting(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SESSION_ACCOUNTING_CHUNKS)
    assert result["ticket"] == "CTXPACK-1802"
    assert result["tool_name"] == "pack_context"
    assert result["mcp_surface_growth"] == "none"
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    assert result["requires_gpu"] is False
    assert result["context_loss"] is False
    assert result["session_reduction_ratio"] >= SESSION_REDUCTION_TARGET
    assert result["catalog_epic"] == "CTXPACK-1800"
    assert result["catalog_epic_complete"] is False
    assert result["catalog_next_open"] == "CTXPACK-1902"
