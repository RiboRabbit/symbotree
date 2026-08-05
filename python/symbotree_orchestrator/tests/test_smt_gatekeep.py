"""Tests for ENGINE-402 Z3 SMT gatekeeping LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import smt_gatekeep
from symbotree_orchestrator.graph import run_orchestrator
from symbotree_orchestrator.smt_gatekeep import (
    SMT_ACCEPT_FIXTURE_FILES,
    dispatch_smt_gatekeep,
    smt_gatekeep_concurrently,
)


def test_dispatch_smt_gatekeep_empty():
    result = asyncio.run(dispatch_smt_gatekeep(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_smt_gatekeep_skips_without_binary(monkeypatch):
    monkeypatch.setattr(smt_gatekeep, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(smt_gatekeep, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_smt_gatekeep(Path("."), SMT_ACCEPT_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_smt_gatekeep_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **kwargs):
        bypass = bool(kwargs.get("inject_risk_bypass"))
        if bypass:
            return {
                "ok": True,
                "skipped": False,
                "decoder_admitted": False,
                "risk_bypass_flagged": True,
                "verdicts": ["rejected"],
                "files": files,
            }
        return {
            "ok": True,
            "skipped": False,
            "decoder_admitted": True,
            "risk_bypass_flagged": False,
            "verdicts": ["approved"],
            "files": files,
        }

    monkeypatch.setattr(smt_gatekeep, "dispatch_smt_gatekeep", fake_dispatch)
    result = asyncio.run(smt_gatekeep_concurrently(Path("."), chunk_size=1))
    assert result["ok"] is True
    assert result["has_accept"] is True
    assert result["has_reject"] is True


@pytest.mark.integration
def test_dispatch_smt_accept_and_reject_paths():
    root = Path(__file__).resolve().parents[3]
    accept = asyncio.run(
        dispatch_smt_gatekeep(
            root,
            SMT_ACCEPT_FIXTURE_FILES,
            inject_risk_bypass=False,
        )
    )
    if accept.get("skipped"):
        return
    assert accept["ok"] is True
    assert accept["decoder_admitted"] is True
    assert "approved" in (accept.get("verdicts") or [])

    reject = asyncio.run(
        dispatch_smt_gatekeep(
            root,
            SMT_ACCEPT_FIXTURE_FILES,
            inject_risk_bypass=True,
        )
    )
    if reject.get("skipped"):
        return
    assert reject["ok"] is True
    assert reject["decoder_admitted"] is False
    assert reject["risk_bypass_flagged"] is True
    assert "rejected" in (reject.get("verdicts") or [])
    assert reject["returncode"] == 2


def test_orchestrator_skips_smt_gatekeep_on_dry_run():
    state = run_orchestrator(ticket_id="ENGINE-402", dry_run=True, apply=False)
    assert "smt_gatekeep" not in (state.get("execution") or {})
