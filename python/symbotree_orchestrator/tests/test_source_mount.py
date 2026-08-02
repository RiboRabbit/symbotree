"""Tests for the SELFOPT-1702 LangGraph platform source mount node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import source_mount_node
from symbotree_orchestrator.source_mount import (
    DOCS_REL_PATH,
    SOURCE_MOUNT_CHUNKS,
    check_edge_slim_markers,
    check_path_contracts,
    check_runbook_docs,
    check_validate_script,
    verify_source_mount,
)


def test_source_mount_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "SELFOPT-1701"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(source_mount_node(state))
    assert result == {}


def test_source_mount_node_dry_run_skips():
    state = {
        "selected": {"id": "SELFOPT-1702"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(source_mount_node(state))
    assert "Skipped source mount" in result["messages"][0]


def test_source_mount_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_docs": {"ok": True},
                "path_contracts": {"ok": True},
                "edge_slim_markers": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "source_mount": True,
            "public_edge_allow_tools": "autonomy-edge",
            "requires_live_private_host": False,
            "ships_full_tree_on_public_cloud_run": False,
            "widens_public_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_source_mount", fake_verify)
    state = {
        "selected": {"id": "SELFOPT-1702"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(source_mount_node(state))
    assert result["execution"]["source_mount"]["ok"] is True
    assert "Source mount SELFOPT-1702" in result["messages"][0]


def test_runbook_paths_edge_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_docs(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    paths = check_path_contracts(root)
    assert paths["ok"] is True, (paths.get("missing"), paths.get("secret_hits"))
    edge = check_edge_slim_markers(root)
    assert edge["ok"] is True, edge.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (validate.get("missing"), validate.get("script_error"))
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_source_mount_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_source_mount(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SOURCE_MOUNT_CHUNKS)
    assert result["source_mount"] is True
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["requires_live_private_host"] is False
    assert result["ships_full_tree_on_public_cloud_run"] is False
    assert result["widens_public_cloud_run"] is False
