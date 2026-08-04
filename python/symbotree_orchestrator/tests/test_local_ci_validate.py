"""CIOPS-2700 local_ci_validate node tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.local_ci_validate import verify_local_ci


def test_local_ci_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CTXPACK-2202"))
    assert result["ok"] is True
    assert result.get("skipped") is True
    assert result["chunk_count"] == 0


def test_ciops_2701_capacity_chunk_passes():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CIOPS-2701"))
    assert result["ok"] is True
    assert result["chunk_count"] == 1
    assert result["chunks"]["capacity_governor"]["ok"] is True


def test_ciops_2702_through_2706_chunks_pass():
    root = repo_root_from(Path(__file__))
    for tid in ("CIOPS-2702", "CIOPS-2703", "CIOPS-2704", "CIOPS-2705", "CIOPS-2706"):
        result = asyncio.run(verify_local_ci(root, ticket_id=tid))
        assert result["ok"] is True, f"{tid}: {result}"
        assert result["chunk_count"] >= 1


def test_ciops_2801_act_noninteractive_chunk_passes():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CIOPS-2801"))
    assert result["ok"] is True, result
    assert result["chunks"]["act_noninteractive"]["actrc_seeded"] is True


def test_ciops_2901_act_event_payload_chunk_passes():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CIOPS-2901"))
    assert result["ok"] is True, result
    assert result["chunks"]["act_event_payload"]["ok"] is True


def test_ciops_2902_act_event_in_checkout_chunk_passes():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_local_ci(root, ticket_id="CIOPS-2902"))
    assert result["ok"] is True, result
    assert result["chunks"]["act_event_in_checkout"]["ok"] is True
