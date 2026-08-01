"""Tests for DECODER-503 topological DAG locking LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import dag_lock
from symbotree_orchestrator.dag_lock import (
    DAG_LOCK_TEST_FILTERS,
    dag_lock_concurrently,
    dispatch_dag_lock,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_dag_lock_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(dag_lock.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_dag_lock(Path(".")))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_dag_lock_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "corruption": False,
            "child_before_parent": True,
            "filters": kwargs.get("filters") or [],
        }

    monkeypatch.setattr(dag_lock, "dispatch_dag_lock", fake_dispatch)
    result = asyncio.run(dag_lock_concurrently(Path("."), filters=DAG_LOCK_TEST_FILTERS[:2]))
    assert result["ok"] is True
    assert result["chunk_count"] == 2
    assert result["child_before_parent"] is True
    assert result["corruption"] is False


def test_orchestrator_skips_dag_lock_on_dry_run():
    state = run_orchestrator(ticket_id="DECODER-503", dry_run=True, apply=False)
    assert "dag_lock" not in (state.get("execution") or {})


def test_dag_lock_filters_cover_race_dod():
    joined = " ".join(DAG_LOCK_TEST_FILTERS)
    assert "same_millisecond_parent_child_race" in joined
    assert "concurrent_agents_barrier_race" in joined
    assert "child_before_parent" in joined or "topo_schedule_forces_child" in joined
