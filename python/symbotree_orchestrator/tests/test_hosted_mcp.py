"""Tests for the CLOUD-1601 LangGraph hosted MCP ADR validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import hosted_mcp_node
from symbotree_orchestrator.hosted_mcp import (
    ADR_REL_PATH,
    EPIC_REL_PATH,
    REQUIRED_SECTION_MARKERS,
    check_adr_presence,
    check_epic_brief,
    check_required_sections,
    check_secret_hygiene,
    verify_hosted_mcp,
)


def test_hosted_mcp_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1602"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(hosted_mcp_node(state))
    assert result == {}


def test_hosted_mcp_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1601"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(hosted_mcp_node(state))
    assert "Skipped hosted MCP ADR" in result["messages"][0]


def test_hosted_mcp_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "adr_presence": {"ok": True},
                "required_sections": {"ok": True},
                "secret_hygiene": {"ok": True},
                "epic_brief": {"ok": True},
            },
            "adr_path": ADR_REL_PATH,
            "ghcr_primary": True,
            "cloud_run_edge_only": True,
        }

    monkeypatch.setattr(graph_mod, "verify_hosted_mcp", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1601"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(hosted_mcp_node(state))
    assert result["execution"]["hosted_mcp"]["ok"] is True
    assert "Hosted MCP ADR CLOUD-1601" in result["messages"][0]


def test_adr_and_sections_present():
    root = repo_root_from(Path(__file__))
    presence = check_adr_presence(root)
    assert presence["ok"] is True, presence
    assert (root / ADR_REL_PATH).is_file()
    sections = check_required_sections(root)
    assert sections["ok"] is True, sections
    assert sections["checked"] == len(REQUIRED_SECTION_MARKERS)
    secrets = check_secret_hygiene(root)
    assert secrets["ok"] is True, secrets
    epic = check_epic_brief(root)
    assert epic["ok"] is True, epic
    assert (root / EPIC_REL_PATH).is_file()


def test_verify_hosted_mcp_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_hosted_mcp(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == 4
    assert result["ghcr_primary"] is True
    assert result["cloud_run_edge_only"] is True
