"""Tests for DECODER-504 O(1) AST memory rollback LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import ast_rollback
from symbotree_orchestrator.ast_rollback import (
    ROLLBACK_TEST_FILTERS,
    ast_rollback_concurrently,
    dispatch_ast_rollback,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_ast_rollback_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(ast_rollback.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_ast_rollback(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_ast_rollback_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, *, filters=None, timeout_s=180.0):
        name = (filters or ["?"])[0]
        return {
            "ok": True,
            "skipped": False,
            "filters": filters or [],
            "within_5ms": True,
            "durable_untouched": True,
            "pointer_reset": True,
            "returncode": 0,
            "stdout": f"test {name} ok",
            "stderr": "",
        }

    monkeypatch.setattr(ast_rollback, "dispatch_ast_rollback", fake_dispatch)
    result = asyncio.run(
        ast_rollback_concurrently(Path("."), filters=ROLLBACK_TEST_FILTERS[:2])
    )
    assert result["ok"] is True
    assert result["chunk_count"] == 2
    assert result["within_5ms"] is True
    assert result["durable_untouched"] is True
    assert result["pointer_reset"] is True


def test_orchestrator_skips_ast_rollback_on_dry_run():
    state = run_orchestrator(ticket_id="DECODER-504", dry_run=True, apply=False)
    assert "ast_rollback" not in (state.get("execution") or {})


def test_rollback_filters_cover_timeout_dod():
    joined = " ".join(ROLLBACK_TEST_FILTERS)
    assert "z3_timeout" in joined
    assert "under_5ms" in joined
    assert "never_writes" in joined
    assert "np_hard" in joined
