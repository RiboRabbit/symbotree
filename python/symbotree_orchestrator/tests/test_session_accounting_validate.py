"""Tests for the CTXPACK-1802 LangGraph session-accounting validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import session_accounting_validate_node
from symbotree_orchestrator.session_accounting_validate import (
    PRE_CTXPACK_EDGE_TOOLS,
    SESSION_ACCOUNTING_CHUNKS,
    check_catalog_status,
    check_config_prompt_pack_contract,
    check_edge_invariant,
    check_secret_hygiene,
    check_session_metrics,
    verify_session_accounting,
)


def test_session_accounting_validate_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert result == {}


def test_session_accounting_validate_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert "Skipped session accounting" in result["messages"][0]


def test_session_accounting_validate_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {},
            "ticket": "CTXPACK-1802",
            "tool_name": "pack_context",
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_next_open": None,
            "session_reduction_ratio": 0.65,
            "file_body_reduction_ratio": 0.89,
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
    assert "session_accounting CTXPACK-1802" in result["messages"][0]
    assert "next_open=None" in result["messages"][0]


def test_config_prompt_pack_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_config_prompt_pack_contract(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_session_metrics_meet_dod():
    root = repo_root_from(Path(__file__))
    result = check_session_metrics(root)
    assert result["ok"] is True, (result.get("missing"), result.get("details"))
    details = result["details"]
    assert details["session_reduction_ratio"] + 1e-12 >= 0.40
    assert details["file_body_reduction_ratio"] + 1e-12 >= 0.75
    assert details["context_loss"] is False


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, result.get("secret_hits")


def test_edge_invariant_unchanged():
    root = repo_root_from(Path(__file__))
    result = check_edge_invariant(root)
    assert result["ok"] is True, result.get("missing")
    assert result["widens_public_cloud_run"] is False
    assert len(PRE_CTXPACK_EDGE_TOOLS) == 8


def test_catalog_status_marks_1802_implemented_and_next_open_none():
    root = repo_root_from(Path(__file__))
    result = check_catalog_status(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["ctxpack_1802_implemented"] is True
    assert result["required"]["no_pending_ctxpack"] is True
    assert result["catalog_next_open"] is None


def test_verify_session_accounting_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_session_accounting(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SESSION_ACCOUNTING_CHUNKS)
    assert result["tool_name"] == "pack_context"
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    assert result["catalog_next_open"] is None
    assert (result.get("session_reduction_ratio") or 0) + 1e-12 >= 0.40
