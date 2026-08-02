"""Tests for the CLOUD-1602 LangGraph multi-registry validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import multi_registry_node
from symbotree_orchestrator.multi_registry import (
    DEFAULT_HUB_USER,
    DOCS_REL_PATH,
    MULTI_REGISTRY_CHUNKS,
    TEST_TAG,
    check_docs_presence,
    check_hub_tag_names,
    check_secret_hygiene,
    check_workflow_hub_schema,
    verify_multi_registry,
)


def test_multi_registry_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1601"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(multi_registry_node(state))
    assert result == {}


def test_multi_registry_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1602"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(multi_registry_node(state))
    assert "Skipped multi-registry" in result["messages"][0]


def test_multi_registry_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "workflow_hub_schema": {"ok": True},
                "hub_tag_names": {"ok": True},
                "secret_hygiene": {"ok": True},
                "docs_presence": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "ghcr_primary": True,
            "hub_optional": True,
            "hub_image": f"docker.io/{DEFAULT_HUB_USER}/symbotree",
            "test_tag": TEST_TAG,
        }

    monkeypatch.setattr(graph_mod, "verify_multi_registry", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1602"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(multi_registry_node(state))
    assert result["execution"]["multi_registry"]["ok"] is True
    assert "Multi-registry CLOUD-1602" in result["messages"][0]


def test_workflow_hub_schema_and_docs():
    root = repo_root_from(Path(__file__))
    schema = check_workflow_hub_schema(root)
    assert schema["ok"] is True, schema.get("missing")
    assert schema["ghcr_primary"] is True
    tags = check_hub_tag_names(root)
    assert tags["ok"] is True, tags
    assert tags["hub_image"].startswith("docker.io/")
    assert tags["hub_image"].endswith("/symbotree")
    assert any(t.endswith(f":{TEST_TAG}") for t in tags["tags"])
    # Default DoD tag is a pre-release → :latest omitted.
    assert tags["prerelease_omits_latest"] is True
    assert not any(t.endswith(":latest") for t in tags["tags"])
    secrets = check_secret_hygiene(root)
    assert secrets["ok"] is True, secrets
    docs = check_docs_presence(root)
    assert docs["ok"] is True, docs.get("missing")
    assert (root / DOCS_REL_PATH).is_file()


def test_verify_multi_registry_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_multi_registry(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(MULTI_REGISTRY_CHUNKS)
    assert result["ghcr_primary"] is True
    assert result["hub_optional"] is True
    assert result["hub_image"] == f"docker.io/{DEFAULT_HUB_USER}/symbotree"


def test_hub_tag_names_respect_env_username(monkeypatch):
    monkeypatch.setenv("DOCKERHUB_USERNAME", "Example_User")
    root = repo_root_from(Path(__file__))
    tags = check_hub_tag_names(root)
    assert tags["ok"] is True
    assert tags["hub_user"] == "example_user"
    assert tags["hub_image"] == "docker.io/example_user/symbotree"
