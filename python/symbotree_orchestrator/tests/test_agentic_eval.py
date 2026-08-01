"""Tests for QA-1202 agentic evaluation LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import agentic_eval
from symbotree_orchestrator.agentic_eval import (
    EXPECTED_SCENARIO_COUNT,
    dispatch_manifest_check,
    verify_agentic_eval,
)
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import agentic_eval_node


def test_dispatch_manifest_check_loads_fifty_polyglot_scenarios():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(dispatch_manifest_check(root))
    assert result["ok"] is True, result
    assert result["scenario_count"] == EXPECTED_SCENARIO_COUNT
    assert set(result["languages"]) >= {"python", "cpp", "go"}
    assert set(result["categories"]) >= {
        "vulnerability_patching",
        "code_refactoring",
    }


def test_agentic_eval_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "CLI-1102"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(agentic_eval_node(state))
    assert result == {}


def test_agentic_eval_node_apply(monkeypatch):
    async def fake_verify(root, **kwargs):
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "syntax_gate": {"syntax_error_rate_zero": True},
        }

    import symbotree_orchestrator.graph as graph_mod

    monkeypatch.setattr(graph_mod, "verify_agentic_eval", fake_verify)
    state = {
        "root": ".",
        "selected": {"id": "QA-1202"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(agentic_eval_node(state))
    assert result["execution"]["agentic_eval"]["ok"] is True
    assert "Agentic-eval QA-1202" in result["messages"][0]


def test_verify_agentic_eval_skips_without_cargo(monkeypatch):
    monkeypatch.setattr(agentic_eval, "_cargo_available", lambda: False)

    async def fake_manifest(root):
        return {
            "ok": True,
            "skipped": False,
            "scenario_count": EXPECTED_SCENARIO_COUNT,
            "languages": ["python", "cpp", "go"],
            "categories": ["vulnerability_patching", "code_refactoring"],
        }

    monkeypatch.setattr(agentic_eval, "dispatch_manifest_check", fake_manifest)
    result = asyncio.run(verify_agentic_eval(Path(".")))
    # Bench + syntax gate skip; overall ok when skipped chunks are tolerated.
    assert result["bench_suite"].get("skipped") is True
