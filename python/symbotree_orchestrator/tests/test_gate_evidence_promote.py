"""Tests for the SELFOPT-1705 LangGraph gate evidence / promote discipline node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.gate_evidence_promote import (
    DOCS_REL_PATH,
    GATE_EVIDENCE_PROMOTE_CHUNKS,
    check_ci_overseer_contracts,
    check_edge_force_push_markers,
    check_runbook_docs,
    check_validate_script,
    verify_gate_evidence_promote,
)
from symbotree_orchestrator.graph import gate_evidence_promote_node


def test_gate_evidence_promote_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SELFOPT-1704"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(gate_evidence_promote_node(state))
    assert result == {}


def test_gate_evidence_promote_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1705"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(gate_evidence_promote_node(state))
    assert "Skipped gate evidence" in result["messages"][0]


def test_gate_evidence_promote_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "ci_overseer_contracts": {"ok": True},
                "edge_force_push_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "gate_evidence_promote": True,
            "discipline_mode": "cursor_agent_prompt_pack",
            "sandbox_dir": ".symbotree/closed-loop-sandbox",
            "required_ci_gates": ["fmt", "clippy", "test", "sast"],
            "main_untouched_required": True,
            "force_push_main": False,
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_private_host": False,
            "widens_public_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_gate_evidence_promote", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1705"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(gate_evidence_promote_node(state))
    assert result["execution"]["gate_evidence_promote"]["ok"] is True
    assert "Gate evidence promote SELFOPT-1705" in result["messages"][0]


def test_runbook_contracts_edge_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    contracts = check_ci_overseer_contracts(root)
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


def test_verify_gate_evidence_promote_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_gate_evidence_promote(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(GATE_EVIDENCE_PROMOTE_CHUNKS)
    assert result["gate_evidence_promote"] is True
    assert result["discipline_mode"] == "cursor_agent_prompt_pack"
    assert result["sandbox_dir"] == ".symbotree/closed-loop-sandbox"
    assert result["required_ci_gates"] == ["fmt", "clippy", "test", "sast"]
    assert result["main_untouched_required"] is True
    assert result["force_push_main"] is False
    assert result["overseer_implements_1401_1402"] is False
    assert result["rollback_never_force_push_main"] is True
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_private_host"] is False
    assert result["widens_public_cloud_run"] is False
