"""Tests for the SELFOPT-1704 LangGraph full heal iteration node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.full_heal_iteration import (
    DOCS_REL_PATH,
    FULL_HEAL_ITERATION_CHUNKS,
    check_edge_force_push_markers,
    check_runbook_docs,
    check_sandbox_promote_contracts,
    check_validate_script,
    verify_full_heal_iteration,
)
from symbotree_orchestrator.graph import full_heal_iteration_node


def test_full_heal_iteration_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SELFOPT-1703"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(full_heal_iteration_node(state))
    assert result == {}


def test_full_heal_iteration_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1704"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(full_heal_iteration_node(state))
    assert "Skipped full heal iteration" in result["messages"][0]


def test_full_heal_iteration_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "sandbox_promote_contracts": {"ok": True},
                "edge_force_push_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "full_heal_iteration": True,
            "iteration_mode": "cursor_agent_prompt_pack",
            "sandbox_dir": ".symbotree/closed-loop-sandbox",
            "main_untouched_required": True,
            "force_push_main": False,
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_private_host": False,
            "widens_public_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_full_heal_iteration", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1704"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(full_heal_iteration_node(state))
    assert result["execution"]["full_heal_iteration"]["ok"] is True
    assert "Full heal iteration SELFOPT-1704" in result["messages"][0]


def test_runbook_contracts_edge_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    contracts = check_sandbox_promote_contracts(root)
    assert contracts["ok"] is True, (
        contracts.get("missing"),
        contracts.get("secret_hits"),
    )
    edge = check_edge_force_push_markers(root)
    assert edge["ok"] is True, edge.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (
        validate.get("missing"),
        validate.get("script_error"),
    )
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_full_heal_iteration_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_full_heal_iteration(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(FULL_HEAL_ITERATION_CHUNKS)
    assert result["full_heal_iteration"] is True
    assert result["iteration_mode"] == "cursor_agent_prompt_pack"
    assert result["sandbox_dir"] == ".symbotree/closed-loop-sandbox"
    assert result["main_untouched_required"] is True
    assert result["force_push_main"] is False
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_private_host"] is False
    assert result["widens_public_cloud_run"] is False
