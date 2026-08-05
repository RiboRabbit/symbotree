"""CIOPS local-CI validate — asserts removal after cinf retirement."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.local_ci_validate import verify_local_ci


def test_local_ci_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CTXPACK-2202"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_local_ci_validate_asserts_sources_removed():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CIOPS-2701"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert result["chunks"]["local_ci_removed"]["ok"] is True


def test_historical_ciops_tickets_all_assert_removal():
    root = repo_root_from(Path(__file__))
    for tid in (
        "CIOPS-2704",
        "CIOPS-2706",
        "CIOPS-2801",
        "CIOPS-2901",
        "CIOPS-2902",
    ):
        result = asyncio.run(verify_local_ci(root, ticket_id=tid))
        assert result["ok"] is True, (tid, result)
