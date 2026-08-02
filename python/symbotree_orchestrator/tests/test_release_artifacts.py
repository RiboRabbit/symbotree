"""Tests for the CI-1004 LangGraph release-artifacts node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator import release_artifacts
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import release_artifacts_node
from symbotree_orchestrator.release_artifacts import (
    TEST_TAG,
    _check_image_tags,
    _check_workflow_schema,
    verify_release_artifacts,
)


def test_release_artifacts_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "BOOTSTRAP-703"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(release_artifacts_node(state))
    assert result == {}


def test_release_artifacts_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 3,
            "chunks": {
                "workflow_schema": {"ok": True},
                "package_checksum": {"ok": True},
                "image_tags": {"ok": True},
            },
            "test_tag": TEST_TAG,
            "structural_ok": True,
            "package_ok": True,
        }

    monkeypatch.setattr(graph_mod, "verify_release_artifacts", fake_verify)
    state = {
        "selected": {"id": "CI-1004"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(release_artifacts_node(state))
    assert result["execution"]["release_artifacts"]["ok"] is True
    assert result["execution"]["release_artifacts"]["test_tag"] == TEST_TAG


def test_workflow_and_dockerfile_schema():
    root = repo_root_from(Path(__file__))
    workflow = _check_workflow_schema(root)
    assert workflow["ok"] is True, workflow.get("missing")
    assert workflow["test_tag_ok"] is True
    image = _check_image_tags(root)
    assert image["ok"] is True, image.get("missing")


def test_verify_release_artifacts_skips_package_without_cargo(monkeypatch):
    root = repo_root_from(Path(__file__))

    async def skipped(_root: Path) -> dict:
        return {"ok": False, "skipped": True, "reason": "no cargo"}

    monkeypatch.setattr(release_artifacts, "dispatch_package_checksum", skipped)
    result = asyncio.run(verify_release_artifacts(root))
    assert result["structural_ok"] is True
    assert result["package_skipped"] is True
    assert result["ok"] is True
