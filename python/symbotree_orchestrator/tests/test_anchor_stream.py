"""Tests for STREAM-303 Semantic Anchor LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import anchor_stream
from symbotree_orchestrator.anchor_stream import (
    ANCHOR_FIXTURE_FILES,
    anchor_files_concurrently,
    dispatch_anchor_stream,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_anchor_stream_empty():
    result = asyncio.run(dispatch_anchor_stream(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_anchor_stream_skips_without_binary(monkeypatch):
    monkeypatch.setattr(anchor_stream, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(anchor_stream, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_anchor_stream(Path("."), ANCHOR_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_anchor_files_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **_kwargs):
        return {
            "ok": True,
            "skipped": False,
            "total_symbols": 3,
            "total_pre_threshold": 40,
            "total_anchors": 3,
            "sugar_leaked": False,
            "has_memory_pointer": True,
            "has_handler": True,
            "has_risk_check": True,
            "truncated": True,
            "files": files,
        }

    monkeypatch.setattr(anchor_stream, "dispatch_anchor_stream", fake_dispatch)
    result = asyncio.run(anchor_files_concurrently(Path("."), ANCHOR_FIXTURE_FILES, chunk_size=2))
    assert result["ok"] is True
    assert result["chunk_count"] == 1
    assert result["anchors_retained"] is True
    assert result["truncated"] is True


@pytest.mark.integration
def test_dispatch_anchor_stream_fixture_keeps_anchors():
    root = Path(__file__).resolve().parents[3]
    result = asyncio.run(
        dispatch_anchor_stream(
            root,
            ANCHOR_FIXTURE_FILES,
            threshold_percentile=99.0,
        )
    )
    if result.get("skipped"):
        return
    assert result["ok"] is True
    assert result["has_memory_pointer"] is True
    assert result["has_handler"] is True
    assert result["has_risk_check"] is True
    assert result["truncated"] is True
    assert result["sugar_leaked"] is False


def test_orchestrator_skips_anchor_stream_on_dry_run():
    state = run_orchestrator(ticket_id="STREAM-303", dry_run=True, apply=False)
    assert "anchor_stream" not in (state.get("execution") or {})
