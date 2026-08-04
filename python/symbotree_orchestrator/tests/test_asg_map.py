"""PARSER-104 LangGraph ASG mapping hooks."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import asg_map
from symbotree_orchestrator.asg_map import (
    ASG_FIXTURE_FILES,
    dispatch_asg_map,
    map_asg_concurrently,
)
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import ASG_MAP_TICKETS, run_orchestrator
from symbotree_orchestrator.parser_pool import locate_symbotree_binary


def test_asg_fixtures_exist():
    root = repo_root_from(Path(__file__))
    for relative in ASG_FIXTURE_FILES:
        assert (root / relative).exists(), relative


def test_empty_file_list_is_a_no_op():
    result = asyncio.run(dispatch_asg_map(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_missing_toolchain_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(asg_map, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(asg_map, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_asg_map(Path("."), ASG_FIXTURE_FILES))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_map_fans_groups_across_concurrent_chunks(monkeypatch):
    seen: list[list[str]] = []

    async def fake_dispatch(_root, files, **_kwargs):
        seen.append(files)
        await asyncio.sleep(0)
        connections = []
        if "samples/asg/handler.go" in files:
            connections.append("Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)")
        return {
            "ok": True,
            "skipped": False,
            "edge_count": len(connections),
            "connections": connections,
        }

    monkeypatch.setattr(asg_map, "dispatch_asg_map", fake_dispatch)
    result = asyncio.run(
        map_asg_concurrently(
            Path("."),
            [ASG_FIXTURE_FILES, ["samples/hello/hello.go"]],
        )
    )
    assert seen == [ASG_FIXTURE_FILES, ["samples/hello/hello.go"]]
    assert result["ok"] is True
    assert result["chunk_count"] == 2
    assert result["has_handler_memory_link"] is True


@pytest.mark.integration
def test_dispatch_asg_map_go_cpp_fixtures():
    root = repo_root_from(Path(__file__))
    if locate_symbotree_binary(root) is None:
        return
    result = asyncio.run(dispatch_asg_map(root, ASG_FIXTURE_FILES, cache_write=True))
    assert result["ok"] is True
    assert "Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)" in (result.get("connections") or [])


def test_orchestrator_skips_asg_map_on_dry_run():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="PARSER-104", dry_run=True)
    assert state["selected"]["id"] == "PARSER-104"
    assert "PARSER-104" in ASG_MAP_TICKETS
    assert any("Skipped ASG mapping" in m for m in state.get("messages") or [])
