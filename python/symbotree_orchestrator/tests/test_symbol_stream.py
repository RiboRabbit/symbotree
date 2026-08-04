"""STREAM-301 LangGraph symbol-stream hooks."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import symbol_stream
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import STREAM_TICKETS, run_orchestrator
from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.symbol_stream import (
    STREAM_FIXTURE_FILES,
    dispatch_symbol_stream,
    stream_files_concurrently,
)


def test_stream_fixtures_exist():
    root = repo_root_from(Path(__file__))
    for relative in STREAM_FIXTURE_FILES:
        assert (root / relative).exists(), relative


def test_empty_file_list_is_a_no_op():
    result = asyncio.run(dispatch_symbol_stream(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_missing_toolchain_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(symbol_stream, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(symbol_stream, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_symbol_stream(Path("."), STREAM_FIXTURE_FILES))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_stream_fans_files_across_concurrent_chunks(monkeypatch):
    seen: list[list[str]] = []

    async def fake_dispatch(_root, files, **_kwargs):
        seen.append(files)
        await asyncio.sleep(0)
        return {
            "ok": True,
            "skipped": False,
            "total_symbols": 10,
            "sugar_leaked": False,
            "has_func": True,
            "has_if": True,
            "has_return": True,
        }

    monkeypatch.setattr(symbol_stream, "dispatch_symbol_stream", fake_dispatch)
    result = asyncio.run(
        stream_files_concurrently(
            Path("."),
            STREAM_FIXTURE_FILES,
            chunk_size=2,
        )
    )
    assert result["chunk_count"] == 2
    assert seen[0] == STREAM_FIXTURE_FILES[:2]
    assert seen[1] == STREAM_FIXTURE_FILES[2:]
    assert result["ok"] is True
    assert result["has_func"] is True


@pytest.mark.integration
def test_dispatch_symbol_stream_cpp_fixture():
    root = repo_root_from(Path(__file__))
    if locate_symbotree_binary(root) is None:
        return
    result = asyncio.run(dispatch_symbol_stream(root, ["samples/diff/file_A.cpp"]))
    assert result["ok"] is True
    assert result.get("sugar_leaked") is False
    assert result.get("has_func") is True
    assert result.get("has_if") is True
    assert result.get("has_return") is True


def test_orchestrator_skips_symbol_stream_on_dry_run():
    root = repo_root_from(Path(__file__))
    assert "STREAM-301" in STREAM_TICKETS
    state = run_orchestrator(root=root, ticket_id="STREAM-301", dry_run=True)
    assert state["selected"]["id"] == "STREAM-301"
    assert "symbol_stream" not in (state.get("execution") or {})
