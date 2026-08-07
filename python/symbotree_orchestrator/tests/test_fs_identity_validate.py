"""CLOUD-1607/1608/1609/1610 fs_identity_validate + catalog tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.fs_identity_validate import verify_fs_identity


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_fs_identity_validate_noop_for_other_tickets():
    root = _root()
    result = asyncio.run(verify_fs_identity(root, ticket_id="WORLD-3306"))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_fs_identity_validate_1607():
    root = _root()
    result = asyncio.run(verify_fs_identity(root, ticket_id="CLOUD-1607"))
    assert result["ok"] is True, result
    assert result["skipped"] is False
    for name, chunk in result["chunks"].items():
        assert chunk.get("ok") is True, (name, chunk)
    assert result["chunks"]["catalog"]["catalog_next_open_phase28"] is None
    assert result["chunks"]["edge_unchanged"]["edge_tools"]
    assert result["chunks"]["colocate_1608"]["ok"] is True
    assert result["chunks"]["refuse_on_split_1610"]["ok"] is True
    assert result["chunks"]["session_1609"]["ok"] is True


def test_fs_identity_validate_1608():
    root = _root()
    result = asyncio.run(verify_fs_identity(root, ticket_id="CLOUD-1608"))
    assert result["ok"] is True, result
    assert result["skipped"] is False
    assert result["chunks"]["colocate_1608"]["ok"] is True
    assert result["chunks"]["session_1609"]["ok"] is True


def test_fs_identity_validate_1609():
    root = _root()
    result = asyncio.run(verify_fs_identity(root, ticket_id="CLOUD-1609"))
    assert result["ok"] is True, result
    assert result["skipped"] is False
    assert result["chunks"]["session_1609"]["ok"] is True
    assert result["chunks"]["catalog"]["statuses"]["CLOUD-1609"] == "implemented"


def test_fs_identity_validate_1610():
    root = _root()
    result = asyncio.run(verify_fs_identity(root, ticket_id="CLOUD-1610"))
    assert result["ok"] is True, result
    assert result["skipped"] is False
    assert result["chunks"]["refuse_on_split_1610"]["ok"] is True
    assert result["chunks"]["catalog"]["statuses"]["CLOUD-1610"] == "implemented"


def test_catalog_phase28_closed():
    catalog = load_catalog()
    assert catalog.get("CLOUD-1607").status == "implemented"
    assert catalog.get("CLOUD-1608").status == "implemented"
    assert catalog.get("CLOUD-1609").status == "implemented"
    assert catalog.get("CLOUD-1610").status == "implemented"
    assert catalog.get("CLOUD-1610").priority < catalog.get("CLOUD-1609").priority
    assert catalog.next_open(27) is None
    assert catalog.next_open(28) is None
