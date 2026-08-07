"""CLOUD-1607 fs_identity_validate + catalog tests."""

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
    assert result["chunks"]["catalog"]["catalog_next_open_phase28"] == "CLOUD-1608"
    assert result["chunks"]["edge_unchanged"]["edge_tools"]


def test_catalog_phase28_opens_at_1608():
    catalog = load_catalog()
    assert catalog.get("CLOUD-1607").status == "implemented"
    assert catalog.get("CLOUD-1608").status == "partial"
    assert catalog.get("CLOUD-1609").status == "pending"
    assert catalog.get("CLOUD-1610").status == "pending"
    assert catalog.next_open(27) is None
    assert catalog.next_open(28).id == "CLOUD-1608"
    assert catalog.next_open().id == "CLOUD-1608"
