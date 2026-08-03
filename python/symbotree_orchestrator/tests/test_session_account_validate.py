"""Tests for the CTXPACK-1802 LangGraph session_account validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import session_account_validate_node
from symbotree_orchestrator.session_account_validate import (
    SESSION_ACCOUNT_CHUNKS,
    check_catalog_status,
    check_cursor_config_contract,
    check_edge_invariant,
    check_prompt_pack_contract,
    check_secret_hygiene,
    check_session_metrics_surface,
    verify_session_account,
)


def test_session_account_validate_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_account_validate_node(state))
    assert result == {}


def test_session_account_validate_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_account_validate_node(state))
    assert "Skipped session_account" in result["messages"][0]


def test_session_account_validate_node_apply(monkeypatch):
    async def fake_verify(_root: Path, *, run_harness: bool = True) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 6,
            "chunks": {},
            "ticket": "CTXPACK-1802",
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_next_open": None,
            "catalog_epic_complete": "CTXPACK-1800",
        }

    monkeypatch.setattr(graph_mod, "verify_session_account", fake_verify)
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(session_account_validate_node(state))
    assert result["execution"]["session_account"]["ok"] is True
    assert "session_account CTXPACK-1802" in result["messages"][0]
    assert "epic=CTXPACK-1800" in result["messages"][0]


def test_cursor_config_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_cursor_config_contract(root)
    assert result["ok"] is True, result.get("missing")


def test_prompt_pack_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_prompt_pack_contract(root)
    assert result["ok"] is True, result.get("missing")


def test_session_metrics_surface_ok():
    root = repo_root_from(Path(__file__))
    result = check_session_metrics_surface(root)
    assert result["ok"] is True, result.get("missing")


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, result.get("secret_hits")


def test_edge_invariant_unchanged():
    root = repo_root_from(Path(__file__))
    result = check_edge_invariant(root)
    assert result["ok"] is True, result.get("missing")
    assert result["widens_public_cloud_run"] is False


def test_catalog_status_marks_1802_implemented_and_epic_closed():
    root = repo_root_from(Path(__file__))
    result = check_catalog_status(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["ctxpack_1801_implemented"] is True
    assert result["required"]["ctxpack_1802_implemented"] is True
    assert result["required"]["no_pending_ctxpack"] is True


def test_verify_session_account_structural_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_session_account(root, run_harness=False))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SESSION_ACCOUNT_CHUNKS)
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    assert result["catalog_next_open"] is None
    assert result["catalog_epic_complete"] == "CTXPACK-1800"
