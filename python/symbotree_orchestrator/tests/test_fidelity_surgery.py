"""Tests for DECODER-502 strict-fidelity LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import fidelity_surgery
from symbotree_orchestrator.fidelity_surgery import (
    FIDELITY_FIXTURE_FILES,
    dispatch_fidelity_surgery,
    fidelity_surgery_concurrently,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_dispatch_fidelity_surgery_empty():
    result = asyncio.run(dispatch_fidelity_surgery(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_fidelity_surgery_skips_without_binary(monkeypatch):
    monkeypatch.setattr(fidelity_surgery, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(fidelity_surgery, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_fidelity_surgery(Path("."), FIDELITY_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_fidelity_surgery_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "outside_identical": True,
            "diff_local_to_targets": True,
            "sibling_markers_ok": True,
            "excised_or_replaced": True,
            "llm_syntax_bypassed": True,
            "files": files,
        }

    monkeypatch.setattr(fidelity_surgery, "dispatch_fidelity_surgery", fake_dispatch)
    result = asyncio.run(fidelity_surgery_concurrently(Path("."), chunk_size=1))
    assert result["ok"] is True
    assert result["outside_identical"] is True
    assert result["diff_local_to_targets"] is True
    assert result["sibling_markers_ok"] is True


@pytest.mark.integration
def test_dispatch_legacy_messy_outside_span_identity():
    root = Path(__file__).resolve().parents[3]
    result = asyncio.run(
        dispatch_fidelity_surgery(
            root,
            FIDELITY_FIXTURE_FILES,
            target_name="RawSQLExecution",
            replacement_kind="parameterized_query",
            compile_native=False,
        )
    )
    if result.get("skipped"):
        return
    assert result["ok"] is True
    assert result["outside_identical"] is True
    assert result["diff_local_to_targets"] is True
    assert result["sibling_markers_ok"] is True
    assert result["excised_or_replaced"] is True
    assert result["llm_syntax_bypassed"] is True
    assert result["returncode"] == 0


def test_orchestrator_skips_fidelity_surgery_on_dry_run():
    state = run_orchestrator(ticket_id="DECODER-502", dry_run=True, apply=False)
    assert "fidelity_surgery" not in (state.get("execution") or {})
