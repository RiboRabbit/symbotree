"""Tests for the CLOUD-1606 LangGraph live dress rehearsal validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import live_dress_rehearsal_node
from symbotree_orchestrator.live_dress_rehearsal import (
    DOCS_REL_PATH,
    FIXTURE_PATH,
    LIVE_DRESS_REHEARSAL_CHUNKS,
    check_fixture_and_epic,
    check_runbook_ops,
    check_smoke_contract,
    check_validate_script,
    verify_live_dress_rehearsal,
)


def test_live_dress_rehearsal_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1605"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(live_dress_rehearsal_node(state))
    assert result == {}


def test_live_dress_rehearsal_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1606"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(live_dress_rehearsal_node(state))
    assert "Skipped live dress rehearsal" in result["messages"][0]


def test_live_dress_rehearsal_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "runbook_ops": {"ok": True},
                "smoke_contract": {"ok": True},
                "fixture_and_epic": {"ok": True},
                "validate_script": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "fixture_path": FIXTURE_PATH,
            "short_hosted_smoke": True,
            "replaces_autonomy_1501_soak": False,
            "requires_gcp_credentials": False,
            "requires_live_cloud_run": False,
        }

    monkeypatch.setattr(graph_mod, "verify_live_dress_rehearsal", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1606"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(live_dress_rehearsal_node(state))
    assert result["execution"]["live_dress_rehearsal"]["ok"] is True
    assert "Live dress rehearsal CLOUD-1606" in result["messages"][0]


def test_runbook_smoke_fixture_and_validate():
    root = repo_root_from(Path(__file__))
    runbook = check_runbook_ops(root)
    assert runbook["ok"] is True, (runbook.get("missing"), runbook.get("secret_hits"))
    smoke = check_smoke_contract(root)
    assert smoke["ok"] is True, (smoke.get("missing"), smoke.get("secret_hits"))
    fixture = check_fixture_and_epic(root)
    assert fixture["ok"] is True, fixture.get("missing")
    validate = check_validate_script(root)
    assert validate["ok"] is True, (validate.get("missing"), validate.get("script_error"))
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_live_dress_rehearsal_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_live_dress_rehearsal(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(LIVE_DRESS_REHEARSAL_CHUNKS)
    assert result["short_hosted_smoke"] is True
    assert result["replaces_autonomy_1501_soak"] is False
    assert result["requires_gcp_credentials"] is False
    assert result["requires_live_cloud_run"] is False
