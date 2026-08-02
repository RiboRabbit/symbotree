"""Tests for the CTXPACK-1801 LangGraph pack_context validation node."""

from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import run_orchestrator
from symbotree_orchestrator.pack_context import (
    check_allowlist_autonomy_edge_split,
    check_budget_clamp_dispatch,
    check_mcp_catalog_contract,
    check_secret_stream_reuse,
    verify_pack_context,
)


def test_pack_context_structural_checks():
    root = repo_root_from(Path(__file__))
    catalog = check_mcp_catalog_contract(root)
    assert catalog["ok"], catalog
    clamp = check_budget_clamp_dispatch(root)
    assert clamp["ok"], clamp
    assert clamp["default_budget_tokens"] == 8192
    allow = check_allowlist_autonomy_edge_split(root)
    assert allow["ok"], allow
    assert allow["widens_public_cloud_run"] is False
    secret = check_secret_stream_reuse(root)
    assert secret["ok"], secret


def test_verify_pack_context_async():
    import asyncio

    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_pack_context(root))
    assert result["ok"] is True
    assert result["tool"] == "pack_context"
    assert result["requires_live_daemon"] is False
    assert result["widens_public_cloud_run"] is False
    assert result["chunk_count"] == 4


def test_orchestrator_pack_context_apply():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(
        root=root, ticket_id="CTXPACK-1801", dry_run=False, apply=True
    )
    assert state["selected"]["id"] == "CTXPACK-1801"
    execution = state.get("execution") or {}
    assert "pack_context" in execution
    assert execution["pack_context"]["ok"] is True
    assert any("Pack context CTXPACK-1801" in m for m in state.get("messages", []))
