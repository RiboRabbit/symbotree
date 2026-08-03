"""Tests for EPIC-000 catalog closure & LangGraph empty-catalog regression."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import catalog_closure
from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.catalog_closure import (
    EPIC_000_TICKET_ORDER,
    check_catalog_empty,
    check_epic_order,
    check_invariant_paths,
    verify_catalog_closure,
)
from symbotree_orchestrator.graph import catalog_closure_node, run_orchestrator_async


def test_epic_000_order_matches_catalog():
    root = repo_root_from(Path(__file__))
    result = check_epic_order(root)
    assert result["ok"] is True, result
    assert result["expected_count"] == 47
    assert result["actual_count"] == 47
    assert result["catalog_total"] >= 47
    assert len(EPIC_000_TICKET_ORDER) == 47
    assert EPIC_000_TICKET_ORDER[0] == "SETUP-001"
    assert EPIC_000_TICKET_ORDER[-1] == "CI-1004"
    # Post–EPIC-000 AUTONOMY tickets may follow the closed prefix.
    assert "AUTONOMY-1501" in result.get("extras", []) or result["catalog_total"] == 47


def test_catalog_empty_and_next_open_none():
    root = repo_root_from(Path(__file__))
    result = check_catalog_empty(root)
    assert result["ok"] is True, result
    assert result["next_open"] is None  # EPIC-000 subset has no open work
    assert result["active"] == []
    assert result["summary"]["implemented"] == result["summary"]["total"] == 47
    # CTXPACK-1801..1804 closed CTXPACK-1800 and CTXPACK-1901..1905 closed
    # CTXPACK-1900, but CTXPACK-2000 (phase 11) is open past CTXPACK-2001, so
    # the wider catalog still reports a next ticket while EPIC-000 stays closed.
    assert result.get("catalog_next_open") == "CTXPACK-2002"


def test_critical_invariant_paths_present():
    root = repo_root_from(Path(__file__))
    result = check_invariant_paths(root)
    assert result["ok"] is True, result.get("missing")
    for ticket_id in (
        "PARSER-101",
        "CACHE-202",
        "DECODER-504",
        "INSTRUMENT-604",
        "QUANT-904",
        "BOOTSTRAP-701",
        "BOOTSTRAP-702",
        "BOOTSTRAP-703",
        "CI-1003",
        "CI-1004",
        "SECURITY-801",
        "SECURITY-802",
        "SETUP-004",
    ):
        assert result["tickets"][ticket_id]["ok"] is True


def test_verify_catalog_closure_dry_run_skips_dispatch_smoke():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_catalog_closure(root, apply=False))
    assert result["ok"] is True, result
    assert result["closed"] is True
    assert result["chunks"]["dispatch_smoke"]["skipped"] is True


def test_verify_catalog_closure_apply_smoke(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def fake_smoke(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "release_workflow_schema": {"ok": True},
                "release_image_tags": {"ok": True},
                "bpftime_env": {"ok": True, "cli_present": False},
            },
            "bpftime_cli_present": False,
        }

    monkeypatch.setattr(catalog_closure, "dispatch_closure_smoke", fake_smoke)
    result = asyncio.run(verify_catalog_closure(root, apply=True))
    assert result["ok"] is True, result
    assert result["chunks"]["dispatch_smoke"]["ok"] is True
    assert result["chunks"]["dispatch_smoke"]["skipped"] is False


def test_catalog_closure_node_on_empty_selection(monkeypatch):
    async def fake_verify(_root: Path, *, apply: bool = False) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "apply": apply,
            "chunk_count": 4,
            "chunks": {},
            "closed": True,
            "epic_ticket_count": 47,
        }

    monkeypatch.setattr(graph_mod, "verify_catalog_closure", fake_verify)
    state = {
        "root": str(repo_root_from(Path(__file__))),
        "selected": None,
        "done": True,
        "apply": False,
        "execution": {},
    }
    result = asyncio.run(catalog_closure_node(state))
    assert result["done"] is True
    assert result["execution"]["catalog_closure"]["ok"] is True
    assert result["execution"]["ok"] is True


def test_async_dry_run_reports_done_with_closure():
    root = repo_root_from(Path(__file__))
    # Restrict to an EPIC-000 phase so empty selection still hits catalog_closure
    # even when post-EPIC AUTONOMY tickets are pending in the full catalog.
    state = asyncio.run(run_orchestrator_async(root=root, phase=5, dry_run=True))
    assert state.get("selected") is None
    assert state.get("done") is True
    closure = (state.get("execution") or {}).get("catalog_closure")
    assert closure is not None
    assert closure["ok"] is True
    assert closure["closed"] is True
    assert closure["epic_ticket_count"] == 47
