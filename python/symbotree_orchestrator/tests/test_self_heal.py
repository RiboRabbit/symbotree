"""Tests for the AUTONOMY-1505 LangGraph surgical self-heal node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import self_heal_node
from symbotree_orchestrator.self_heal import (
    REQUIRED_SAMPLE_FILES,
    check_sample_fixtures,
    verify_self_heal,
)


def test_self_heal_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "AUTONOMY-1504"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(self_heal_node(state))
    assert result == {}


def test_self_heal_node_dry_run_skips():
    state = {
        "selected": {"id": "AUTONOMY-1505"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(self_heal_node(state))
    assert "Skipped self-heal" in result["messages"][0]


def test_self_heal_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "bug_fix_shadow_surgery": {"ok": True},
                "micro_opt_shadow_surgery": {"ok": True},
                "stage4_rollback": {"ok": True},
                "cargo_self_heal_tests": {"ok": True},
            },
            "healed": 1,
            "optimized": 1,
            "rolled_back": 1,
        }

    monkeypatch.setattr(graph_mod, "verify_self_heal", fake_verify)
    state = {
        "selected": {"id": "AUTONOMY-1505"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(self_heal_node(state))
    assert result["execution"]["self_heal"]["ok"] is True
    assert "Self-heal AUTONOMY-1505" in result["messages"][0]


def test_sample_fixtures_present():
    root = repo_root_from(Path(__file__))
    fixtures = check_sample_fixtures(root)
    assert fixtures["ok"] is True, fixtures.get("missing")
    assert fixtures["present_count"] == len(REQUIRED_SAMPLE_FILES)


def test_verify_self_heal_skips_without_binary(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped_dod(_root: Path, *, queue_path: Path, artifact_dir: Path) -> dict:
        del queue_path, artifact_dir
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_rb(_root: Path, *, queue_path: Path, artifact_dir: Path) -> dict:
        del queue_path, artifact_dir
        return {"ok": False, "skipped": True, "reason": "no binary"}

    async def skipped_cargo(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no cargo"}

    monkeypatch.setattr(
        "symbotree_orchestrator.self_heal.dispatch_self_heal_dod", skipped_dod
    )
    monkeypatch.setattr(
        "symbotree_orchestrator.self_heal.dispatch_self_heal_rollback", skipped_rb
    )
    monkeypatch.setattr(
        "symbotree_orchestrator.self_heal.dispatch_self_heal_cargo_tests",
        skipped_cargo,
    )
    result = asyncio.run(verify_self_heal(root))
    assert result["skipped"] is True
