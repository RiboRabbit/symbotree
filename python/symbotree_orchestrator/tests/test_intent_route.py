"""Tests for ENGINE-401 structural-intent LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import intent_route
from symbotree_orchestrator.graph import run_orchestrator
from symbotree_orchestrator.intent_route import (
    INTENT_FIXTURE_FILES,
    dispatch_intent_route,
    intent_files_concurrently,
)


def test_dispatch_intent_route_empty():
    result = asyncio.run(dispatch_intent_route(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_intent_route_skips_without_binary(monkeypatch):
    monkeypatch.setattr(intent_route, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(intent_route, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_intent_route(Path("."), INTENT_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_intent_files_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **_kwargs):
        return {
            "ok": True,
            "skipped": False,
            "total_intents": 2,
            "peak_vram_bytes": 4096,
            "has_structural_intent": True,
            "syntax_leaked": False,
            "within_vram_ceiling": True,
            "files": files,
        }

    monkeypatch.setattr(intent_route, "dispatch_intent_route", fake_dispatch)
    result = asyncio.run(intent_files_concurrently(Path("."), INTENT_FIXTURE_FILES, chunk_size=1))
    assert result["ok"] is True
    assert result["chunk_count"] == 1
    assert result["has_structural_intent"] is True
    assert result["syntax_leaked"] is False


@pytest.mark.integration
def test_dispatch_intent_route_fixture_emits_structural_intents():
    root = Path(__file__).resolve().parents[3]
    result = asyncio.run(
        dispatch_intent_route(
            root,
            INTENT_FIXTURE_FILES,
            threshold_percentile=40.0,
            backend="mock",
        )
    )
    if result.get("skipped"):
        return
    assert result["ok"] is True
    assert result["has_structural_intent"] is True
    assert result["syntax_leaked"] is False
    assert result["within_vram_ceiling"] is True
    assert int(result.get("total_intents") or 0) >= 1


def test_orchestrator_skips_intent_route_on_dry_run():
    state = run_orchestrator(ticket_id="ENGINE-401", dry_run=True, apply=False)
    assert "intent_route" not in (state.get("execution") or {})
