"""Tests for DECODER-501 AST surgery LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import ast_surgery
from symbotree_orchestrator.ast_surgery import (
    SURGERY_FIXTURE_FILES,
    ast_surgery_concurrently,
    dispatch_ast_surgery,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_ast_surgery_empty():
    result = asyncio.run(dispatch_ast_surgery(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_ast_surgery_skips_without_binary(monkeypatch):
    monkeypatch.setattr(ast_surgery, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(ast_surgery, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_ast_surgery(Path("."), SURGERY_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_ast_surgery_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "excised_or_replaced": True,
            "parameterized": True,
            "compile_ok": True,
            "llm_syntax_bypassed": True,
            "snprintf_gone": True,
            "files": files,
        }

    monkeypatch.setattr(ast_surgery, "dispatch_ast_surgery", fake_dispatch)
    result = asyncio.run(ast_surgery_concurrently(Path("."), chunk_size=1))
    assert result["ok"] is True
    assert result["parameterized"] is True
    assert result["compile_ok"] is True
    assert result["llm_syntax_bypassed"] is True


@pytest.mark.integration
def test_dispatch_raw_sql_parameterized_compiles():
    root = Path(__file__).resolve().parents[3]
    result = asyncio.run(
        dispatch_ast_surgery(
            root,
            SURGERY_FIXTURE_FILES,
            target_name="RawSQLExecution",
            replacement_kind="parameterized_query",
            compile_native=True,
        )
    )
    if result.get("skipped"):
        return
    assert result["ok"] is True
    assert result["excised_or_replaced"] is True
    assert result["parameterized"] is True
    assert result["compile_ok"] is True
    assert result["llm_syntax_bypassed"] is True
    assert result["snprintf_gone"] is True
    assert result["returncode"] == 0


def test_orchestrator_skips_ast_surgery_on_dry_run():
    state = run_orchestrator(ticket_id="DECODER-501", dry_run=True, apply=False)
    assert "ast_surgery" not in (state.get("execution") or {})
