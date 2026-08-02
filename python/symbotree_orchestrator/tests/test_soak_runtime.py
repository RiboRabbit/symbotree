"""Tests for the AUTONOMY-1501 LangGraph soak-runtime node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import soak_runtime
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import soak_runtime_node
from symbotree_orchestrator.soak_runtime import (
    DEFAULT_SOAK_MINUTES,
    SMOKE_DURATION_SECONDS,
    _check_workflow_schema,
    verify_soak_runtime,
)


def test_soak_runtime_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CI-1004"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(soak_runtime_node(state))
    assert result == {}


def test_soak_runtime_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "workflow_schema": {"ok": True},
                "validate_script": {"ok": True},
                "smoke_soak": {"ok": True},
            },
            "default_soak_minutes": DEFAULT_SOAK_MINUTES,
            "smoke_duration_seconds": SMOKE_DURATION_SECONDS,
            "structural_ok": True,
            "smoke_ok": True,
        }

    monkeypatch.setattr(graph_mod, "verify_soak_runtime", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1501"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(soak_runtime_node(state))
    assert result["execution"]["soak_runtime"]["ok"] is True
    assert result["execution"]["soak_runtime"]["default_soak_minutes"] == 300


def test_soak_workflow_schema():
    root = repo_root_from(Path(__file__))
    workflow = _check_workflow_schema(root)
    assert workflow["ok"] is True, workflow.get("missing")
    assert workflow["default_minutes_ok"] is True
    assert workflow["default_soak_minutes"] == 300


def test_verify_soak_runtime_skips_smoke_without_cargo(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped(_root: Path, **_kwargs) -> dict:
        return {
            "ok": True,
            "skipped": True,
            "reason": "no cargo",
        }

    monkeypatch.setattr(soak_runtime, "dispatch_smoke_soak", skipped)
    result = asyncio.run(verify_soak_runtime(root))
    assert result["structural_ok"] is True
    assert result["smoke_skipped"] is True
    assert result["ok"] is True
