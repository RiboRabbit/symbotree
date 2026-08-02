"""Tests for the CLOUD-1603 LangGraph Cloud Run service validation node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.cloud_run_service import (
    CLOUD_RUN_SERVICE_CHUNKS,
    DOCS_REL_PATH,
    ENTRYPOINT_REL_PATH,
    check_docs_and_secrets,
    check_entrypoint_port_health,
    check_gcloud_skeleton,
    check_terraform_skeleton,
    verify_cloud_run_service,
)
from symbotree_orchestrator.graph import cloud_run_service_node


def test_cloud_run_service_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CLOUD-1602"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(cloud_run_service_node(state))
    assert result == {}


def test_cloud_run_service_node_dry_run_skips():
    state = {
        "selected": {"id": "CLOUD-1603"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(cloud_run_service_node(state))
    assert "Skipped Cloud Run service" in result["messages"][0]


def test_cloud_run_service_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 4,
            "chunks": {
                "entrypoint_port_health": {"ok": True},
                "gcloud_skeleton": {"ok": True},
                "terraform_skeleton": {"ok": True},
                "docs_and_secrets": {"ok": True},
            },
            "docs_path": DOCS_REL_PATH,
            "entrypoint": ENTRYPOINT_REL_PATH,
            "region_default": "us-central1",
            "ghcr_primary": True,
            "requires_gcp_credentials": False,
        }

    monkeypatch.setattr(graph_mod, "verify_cloud_run_service", fake_verify)
    state = {
        "selected": {"id": "CLOUD-1603"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(cloud_run_service_node(state))
    assert result["execution"]["cloud_run_service"]["ok"] is True
    assert "Cloud Run service CLOUD-1603" in result["messages"][0]


def test_entrypoint_gcloud_terraform_and_docs():
    root = repo_root_from(Path(__file__))
    entry = check_entrypoint_port_health(root)
    assert entry["ok"] is True, entry.get("missing")
    gcloud = check_gcloud_skeleton(root)
    assert gcloud["ok"] is True, gcloud.get("missing")
    assert gcloud["dry_run_ok"] is True
    tf = check_terraform_skeleton(root)
    assert tf["ok"] is True, tf.get("missing")
    docs = check_docs_and_secrets(root)
    assert docs["ok"] is True, (docs.get("missing"), docs.get("secret_hits"))
    assert (root / DOCS_REL_PATH).is_file()
    assert (root / ENTRYPOINT_REL_PATH).is_file()


def test_verify_cloud_run_service_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_cloud_run_service(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(CLOUD_RUN_SERVICE_CHUNKS)
    assert result["ghcr_primary"] is True
    assert result["requires_gcp_credentials"] is False
    assert result["region_default"] == "us-central1"
    assert result["entrypoint"] == ENTRYPOINT_REL_PATH
