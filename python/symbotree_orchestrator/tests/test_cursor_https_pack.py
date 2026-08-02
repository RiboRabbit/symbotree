"""Tests for the CLOUD-1605 LangGraph Cursor HTTPS pack validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.cursor_https_pack import (
    CURSOR_HTTPS_PACK_CHUNKS,
    DOCS_REL_PATH,
    EXAMPLE_REL_PATH,
    check_bridge_tls_retries,
    check_docs_hygiene,
    check_https_mcp_config,
    check_validate_script,
    verify_cursor_https_pack,
)
from symbotree_orchestrator.graph import cursor_https_pack_node


def test_cursor_https_pack_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1604"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(cursor_https_pack_node(state))
    assert result == {}


def test_cursor_https_pack_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1605"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(cursor_https_pack_node(state))
    assert "Skipped Cursor HTTPS pack" in result["messages"][0]


def test_cursor_https_pack_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "https_mcp_config": {"ok": True},
                "bridge_tls_retries": {"ok": True},
                "docs_hygiene": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "example_path": EXAMPLE_REL_PATH,
            "bridge_tls": True,
            "requires_gcp_credentials": False,
            "requires_live_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_cursor_https_pack", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1605"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(cursor_https_pack_node(state))
    assert result["execution"]["cursor_https_pack"]["ok"] is True
    assert "Cursor HTTPS pack CLOUD-1605" in result["messages"][0]


def test_https_config_bridge_docs_and_validate():
    root = repo_root_from(Path(__file__))
    cfg = check_https_mcp_config(root)
    assert cfg["ok"] is True, cfg.get("missing")
    bridge = check_bridge_tls_retries(root)
    assert bridge["ok"] is True, bridge.get("missing")
    docs = check_docs_hygiene(root)
    assert docs["ok"] is True, (docs.get("missing"), docs.get("secret_hits"))
    validate = check_validate_script(root)
    assert validate["ok"] is True, (validate.get("missing"), validate.get("script_error"))
    assert (root / DOCS_REL_PATH).is_file()
    assert (root / EXAMPLE_REL_PATH).is_file()


def test_verify_cursor_https_pack_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_cursor_https_pack(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(CURSOR_HTTPS_PACK_CHUNKS)
    assert result["bridge_tls"] is True
    assert result["requires_gcp_credentials"] is False
    assert result["requires_live_cloud_run"] is False
