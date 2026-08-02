"""Tests for the SETUP-004 LangGraph bpftime env node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import bpftime_env
from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.bpftime_env import (
    _check_structural,
    verify_bpftime_env,
)
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import bpftime_env_node


def test_bpftime_env_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SETUP-001"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(bpftime_env_node(state))
    assert result == {}


def test_bpftime_env_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "structural": {"ok": True},
                "cli_help": {"ok": True, "skipped": True},
                "mock_malloc": {"ok": True},
                "attach_dry_run": {"ok": True, "dry_run_accepted": True},
            },
            "structural_ok": True,
            "cli_present": False,
            "path_home": str(Path.home() / ".bpftime"),
        }

    monkeypatch.setattr(graph_mod, "verify_bpftime_env", fake_verify)
    state = {
        "selected": {"id": "SETUP-004"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(bpftime_env_node(state))
    assert result["execution"]["bpftime_env"]["ok"] is True
    assert result["execution"]["bpftime_env"]["structural_ok"] is True


def test_structural_wiring_present():
    root = repo_root_from(Path(__file__))
    structural = _check_structural(root)
    assert structural["ok"] is True, structural.get("missing")


def test_verify_bpftime_env_mock_malloc(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skip_help(_root: Path):
        return {"ok": True, "skipped": True, "reason": "no cli"}

    async def skip_attach(_root: Path):
        return {"ok": True, "skipped": True, "dry_run_accepted": True}

    monkeypatch.setattr(bpftime_env, "dispatch_cli_help", skip_help)
    monkeypatch.setattr(bpftime_env, "dispatch_attach_dry_run", skip_attach)
    result = asyncio.run(verify_bpftime_env(root))
    assert result["structural_ok"] is True
    assert result["chunks"]["mock_malloc"]["ok"] is True, result["chunks"]["mock_malloc"]
    assert result["ok"] is True
