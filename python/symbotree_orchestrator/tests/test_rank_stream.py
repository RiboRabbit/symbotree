"""STREAM-302 LangGraph PageRank / threshold stream hooks."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import rank_stream
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import RANK_STREAM_TICKETS, run_orchestrator
from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.rank_stream import (
    RANK_FIXTURE_FILES,
    dispatch_rank_stream,
    rank_files_concurrently,
)


def test_rank_fixtures_exist():
    root = repo_root_from(Path(__file__))
    for relative in RANK_FIXTURE_FILES:
        assert (root / relative).exists(), relative


def test_empty_file_list_is_a_no_op():
    result = asyncio.run(dispatch_rank_stream(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_missing_toolchain_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(rank_stream, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(rank_stream, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_rank_stream(Path("."), RANK_FIXTURE_FILES))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_rank_fans_files_across_concurrent_chunks(monkeypatch):
    seen: list[list[str]] = []

    async def fake_dispatch(_root, files, **_kwargs):
        seen.append(files)
        await asyncio.sleep(0)
        return {
            "ok": True,
            "skipped": False,
            "total_symbols": 8,
            "total_pre_threshold": 12,
            "sugar_leaked": False,
            "has_main": True,
            "has_core_util": True,
            "orphan_above_main": False,
            "has_control_flow": True,
            "truncated": True,
        }

    monkeypatch.setattr(rank_stream, "dispatch_rank_stream", fake_dispatch)
    result = asyncio.run(
        rank_files_concurrently(
            Path("."),
            RANK_FIXTURE_FILES,
            chunk_size=1,
        )
    )
    assert result["chunk_count"] == len(RANK_FIXTURE_FILES)
    assert seen == [[f] for f in RANK_FIXTURE_FILES]
    assert result["ok"] is True
    assert result["truncated"] is True
    assert result["has_main"] is True


@pytest.mark.integration
def test_dispatch_rank_stream_mock_app():
    root = repo_root_from(Path(__file__))
    if locate_symbotree_binary(root) is None:
        return
    result = asyncio.run(
        dispatch_rank_stream(
            root,
            ["samples/rank/app.cpp"],
            threshold_percentile=40.0,
        )
    )
    assert result["ok"] is True
    assert result.get("sugar_leaked") is False
    assert result.get("orphan_above_main") is False
    assert result.get("has_main") is True
    assert result.get("has_core_util") is True
    assert result.get("truncated") is True
    assert result.get("has_control_flow") is True


def test_orchestrator_skips_rank_stream_on_dry_run():
    root = repo_root_from(Path(__file__))
    assert "STREAM-302" in RANK_STREAM_TICKETS
    state = run_orchestrator(root=root, ticket_id="STREAM-302", dry_run=True)
    assert state["selected"]["id"] == "STREAM-302"
    assert "rank_stream" not in (state.get("execution") or {})
