"""Tests for the SELFOPT-1706 LangGraph rc3 cut / catalog-closure node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import rc3_cut_node
from symbotree_orchestrator.rc3_cut import (
    DOCS_REL_PATH,
    RC3_CUT_CHUNKS,
    RELEASE_TAG,
    check_edge_redeploy_markers,
    check_release_catalog_contracts,
    check_runbook_docs,
    check_validate_script,
    verify_rc3_cut,
)


def test_rc3_cut_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SELFOPT-1705"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(rc3_cut_node(state))
    assert result == {}


def test_rc3_cut_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1706"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(rc3_cut_node(state))
    assert "Skipped rc3 cut" in result["messages"][0]


def test_rc3_cut_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "release_catalog_contracts": {"ok": True},
                "edge_redeploy_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "rc3_cut": True,
            "cut_mode": "cursor_operator_prompt_pack",
            "release_tag": RELEASE_TAG,
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_tag_push": False,
            "requires_live_private_host": False,
            "widens_public_cloud_run": False,
            "catalog_epic_complete": "SELFOPT-1700",
            "catalog_next_open": None,
        }

    monkeypatch.setattr(graph_mod, "verify_rc3_cut", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1706"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(rc3_cut_node(state))
    assert result["execution"]["rc3_cut"]["ok"] is True
    assert "RC3 cut SELFOPT-1706" in result["messages"][0]


def test_runbook_contracts_edge_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    contracts = check_release_catalog_contracts(root)
    assert contracts["ok"] is True, (
        contracts.get("missing"),
        contracts.get("secret_hits"),
    )
    edge = check_edge_redeploy_markers(root)
    assert edge["ok"] is True, edge.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (
        validate.get("missing"),
        validate.get("script_error"),
    )
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_rc3_cut_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_rc3_cut(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(RC3_CUT_CHUNKS)
    assert result["rc3_cut"] is True
    assert result["cut_mode"] == "cursor_operator_prompt_pack"
    assert result["release_tag"] == RELEASE_TAG
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_tag_push"] is False
    assert result["requires_live_private_host"] is False
    assert result["widens_public_cloud_run"] is False
    assert result["catalog_epic_complete"] == "SELFOPT-1700"
    assert result["catalog_next_open"] is None
