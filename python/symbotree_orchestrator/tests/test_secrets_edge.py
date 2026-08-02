"""Tests for the CLOUD-1604 LangGraph secrets / edge-allowlist validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import secrets_edge_node
from symbotree_orchestrator.secrets_edge import (
    DOCS_REL_PATH,
    SECRETS_EDGE_CHUNKS,
    check_autonomy_edge_allowlist,
    check_docs_rotation_hygiene,
    check_secret_manager_wiring,
    check_validate_script,
    verify_secrets_edge,
)


def test_secrets_edge_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1603"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(secrets_edge_node(state))
    assert result == {}


def test_secrets_edge_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1604"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(secrets_edge_node(state))
    assert "Skipped secrets/edge" in result["messages"][0]


def test_secrets_edge_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "autonomy_edge_allowlist": {"ok": True},
                "secret_manager_wiring": {"ok": True},
                "docs_rotation_hygiene": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "allowlist": "autonomy-edge",
            "secret_id": "symbotree-mcp-rpc-token",
            "requires_gcp_credentials": False,
        }

    monkeypatch.setattr(graph_mod, "verify_secrets_edge", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1604"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(secrets_edge_node(state))
    assert result["execution"]["secrets_edge"]["ok"] is True
    assert "Secrets/edge CLOUD-1604" in result["messages"][0]


def test_edge_secret_docs_and_validate():
    root = repo_root_from(Path(__file__))
    edge = check_autonomy_edge_allowlist(root)
    assert edge["ok"] is True, edge.get("missing")
    secret = check_secret_manager_wiring(root)
    assert secret["ok"] is True, secret.get("missing")
    assert secret["dry_run_ok"] is True
    assert secret["dry_run_has_secrets"] is True
    docs = check_docs_rotation_hygiene(root)
    assert docs["ok"] is True, (docs.get("missing"), docs.get("secret_hits"))
    validate = check_validate_script(root)
    assert validate["ok"] is True, (validate.get("missing"), validate.get("script_error"))
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_secrets_edge_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_secrets_edge(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SECRETS_EDGE_CHUNKS)
    assert result["allowlist"] == "autonomy-edge"
    assert result["secret_id"] == "symbotree-mcp-rpc-token"
    assert result["requires_gcp_credentials"] is False
