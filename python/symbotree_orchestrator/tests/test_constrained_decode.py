"""Tests for ENGINE-404 constrained decoding LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import constrained_decode
from symbotree_orchestrator.constrained_decode import (
    CONSTRAINED_FIXTURE_FILES,
    HALLUCINATION_STRESS_TEMPERATURE,
    constrained_decode_concurrently,
    dispatch_constrained_decode,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_stress_temperature_constant():
    assert HALLUCINATION_STRESS_TEMPERATURE == 1.5


def test_dispatch_constrained_decode_empty():
    result = asyncio.run(dispatch_constrained_decode(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_constrained_decode_skips_without_binary(monkeypatch):
    monkeypatch.setattr(constrained_decode, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(constrained_decode, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_constrained_decode(Path("."), CONSTRAINED_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_constrained_decode_concurrently_aggregates(monkeypatch):
    async def fake_dispatch(root, files, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "schema_ok": True,
            "syntax_leaked": False,
            "hallucination_logits_present": True,
            "schema_compliant_intents": 2,
            "files": files,
            "temperature": kwargs.get("temperature", 1.5),
        }

    monkeypatch.setattr(constrained_decode, "dispatch_constrained_decode", fake_dispatch)
    result = asyncio.run(constrained_decode_concurrently(Path("."), chunk_size=1))
    assert result["ok"] is True
    assert result["schema_ok"] is True
    assert result["hallucination_logits_present"] is True
    assert result["schema_compliant_intents"] >= 2


@pytest.mark.integration
def test_dispatch_constrained_decode_high_temperature():
    root = Path(__file__).resolve().parents[3]
    result = asyncio.run(
        dispatch_constrained_decode(
            root,
            ["samples/intent/hallucinate.cpp"],
            temperature=1.5,
        )
    )
    if result.get("skipped"):
        return
    assert result["ok"] is True
    assert result["schema_ok"] is True
    assert result["syntax_leaked"] is False
    assert result["hallucination_logits_present"] is True
    assert int(result.get("schema_compliant_intents") or 0) >= 1


def test_orchestrator_skips_constrained_decode_on_dry_run():
    state = run_orchestrator(ticket_id="ENGINE-404", dry_run=True, apply=False)
    assert "constrained_decode" not in (state.get("execution") or {})
