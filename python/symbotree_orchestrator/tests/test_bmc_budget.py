"""Tests for ENGINE-403 BMC + 50ms time-budget LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import bmc_budget
from symbotree_orchestrator.bmc_budget import (
    BMC_TIMEOUT_FIXTURE_FILES,
    bmc_budget_concurrently,
    dispatch_bmc_budget,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_bmc_budget_empty():
    result = asyncio.run(dispatch_bmc_budget(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_bmc_budget_skips_without_binary(monkeypatch):
    monkeypatch.setattr(bmc_budget, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(bmc_budget, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_bmc_budget(Path("."), BMC_TIMEOUT_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_bmc_budget_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **kwargs):
        if kwargs.get("inject_np_hard"):
            return {
                "ok": True,
                "skipped": False,
                "timed_out": True,
                "cascading_fallback": True,
                "decoder_admitted": False,
                "evaluated_global": False,
                "excluded_global_symbols": 4,
                "elapsed_ms": 50,
                "verdicts": ["timed_out"],
                "files": files,
            }
        return {
            "ok": True,
            "skipped": False,
            "timed_out": False,
            "cascading_fallback": False,
            "decoder_admitted": True,
            "evaluated_global": False,
            "excluded_global_symbols": 4,
            "elapsed_ms": 1,
            "verdicts": ["approved"],
            "files": files,
        }

    monkeypatch.setattr(bmc_budget, "dispatch_bmc_budget", fake_dispatch)
    result = asyncio.run(bmc_budget_concurrently(Path("."), chunk_size=1))
    assert result["ok"] is True
    assert result["has_timeout"] is True
    assert result["has_fallback"] is True
    assert result["has_localized"] is True


@pytest.mark.integration
def test_dispatch_bmc_timeout_and_localize_paths():
    root = Path(__file__).resolve().parents[3]
    timeout = asyncio.run(
        dispatch_bmc_budget(
            root,
            BMC_TIMEOUT_FIXTURE_FILES,
            inject_np_hard=True,
            smt_budget_ms=50,
        )
    )
    if timeout.get("skipped"):
        return
    assert timeout["ok"] is True
    assert timeout["timed_out"] is True
    assert timeout["cascading_fallback"] is True
    assert timeout["decoder_admitted"] is False
    assert timeout["evaluated_global"] is False
    assert timeout["elapsed_ms"] >= 50
    assert timeout["returncode"] == 2

    localize = asyncio.run(
        dispatch_bmc_budget(
            root,
            BMC_TIMEOUT_FIXTURE_FILES,
            inject_np_hard=False,
            smt_budget_ms=50,
        )
    )
    if localize.get("skipped"):
        return
    assert localize["ok"] is True
    assert localize["decoder_admitted"] is True
    assert localize["evaluated_global"] is False
    assert int(localize.get("excluded_global_symbols") or 0) >= 1


def test_orchestrator_skips_bmc_budget_on_dry_run():
    state = run_orchestrator(ticket_id="ENGINE-403", dry_run=True, apply=False)
    assert "bmc_budget" not in (state.get("execution") or {})
