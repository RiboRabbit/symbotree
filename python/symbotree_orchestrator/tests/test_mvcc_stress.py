import asyncio
from pathlib import Path

from symbotree_orchestrator import mvcc_stress
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import run_orchestrator
from symbotree_orchestrator.mvcc_stress import (
    MVCC_TEST_FILTERS,
    dispatch_mvcc_stress,
    stress_mvcc_concurrently,
)


def test_mvcc_filters_cover_the_ticket_dod():
    assert len(MVCC_TEST_FILTERS) == 3
    assert any("busy_or_locked" in name for name in MVCC_TEST_FILTERS)
    assert any("rejection" in name for name in MVCC_TEST_FILTERS)
    assert any("fifty_agents" in name for name in MVCC_TEST_FILTERS)


def test_missing_cargo_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(mvcc_stress.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_mvcc_stress(Path("."), filters=["two_agents"]))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_stress_fans_filters_across_concurrent_chunks(monkeypatch):
    seen: list[list[str]] = []

    async def fake_dispatch(_root, filters=None, **_kwargs):
        selected = list(filters or [])
        seen.append(selected)
        await asyncio.sleep(0)
        return {
            "ok": True,
            "skipped": False,
            "filters": selected,
            "lock_errors": False,
        }

    monkeypatch.setattr(mvcc_stress, "dispatch_mvcc_stress", fake_dispatch)
    result = asyncio.run(stress_mvcc_concurrently(Path("."), filters=["a", "b", "c"]))

    assert seen == [["a"], ["b"], ["c"]]
    assert result["ok"] is True
    assert result["chunk_count"] == 3
    assert result["lock_errors"] is False


def test_a_failing_filter_fails_the_whole_stress(monkeypatch):
    async def fake_dispatch(_root, filters=None, **_kwargs):
        selected = list(filters or [])
        ok = selected != ["b"]
        return {
            "ok": ok,
            "skipped": False,
            "filters": selected,
            "lock_errors": not ok,
        }

    monkeypatch.setattr(mvcc_stress, "dispatch_mvcc_stress", fake_dispatch)
    result = asyncio.run(stress_mvcc_concurrently(Path("."), filters=["a", "b"]))

    assert result["ok"] is False
    assert result["lock_errors"] is True


def test_cache_204_dry_run_skips_the_mvcc_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="CACHE-204", dry_run=True)
    assert state["selected"]["id"] == "CACHE-204"
    assert any("Skipped MVCC stress" in message for message in state["messages"])


def test_non_mvcc_ticket_does_not_trigger_the_stress_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="CACHE-203", dry_run=True)
    assert not any("MVCC" in message for message in state["messages"])
