"""MCPOPS-3000 mcpops_validate node tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.mcpops_validate import verify_mcpops


def test_mcpops_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="CIOPS-2902"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_mcpops_3001_cancelled_skips_local_ci_chunk():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="MCPOPS-3001"))
    assert result["skipped"] is True
    assert result["ok"] is True
    assert "cancelled" in result["reason"].lower()


def test_mcpops_3002_cancelled_skips():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="MCPOPS-3002"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_mcpops_3003_asserts_cinf_discontinued_and_closed_loop():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="MCPOPS-3003"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert "cinf_discontinued" in result["chunks"]
    assert result["chunks"]["cinf_discontinued"]["ok"] is True
    assert "closed_loop_attested" in result["chunks"]
    attested = result["chunks"]["closed_loop_attested"]
    assert attested["ok"] is True, attested
    assert attested["promote_mode"] == "dry-run"
    assert attested["main_untouched"] is True


def test_mcpops_3004_asserts_probe_honesty():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="MCPOPS-3004"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert "cinf_discontinued" in result["chunks"]
    assert "probe_honesty_attested" in result["chunks"]
    attested = result["chunks"]["probe_honesty_attested"]
    assert attested["ok"] is True, attested
    assert attested["bpftime_available"] is False
    assert attested["contract_live"] is False


def test_mcpops_3005_closes_epic():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_mcpops(root, ticket_id="MCPOPS-3005"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {
        "cinf_discontinued",
        "closed_loop_attested",
        "probe_honesty_attested",
        "epic_closed",
    }
    for name, chunk in result["chunks"].items():
        assert chunk["ok"] is True, (name, chunk)
    closed = result["chunks"]["epic_closed"]
    assert closed["catalog_next_open_phase19"] is None
    assert closed["statuses"]["MCPOPS-3001"] == "cancelled"
    assert closed["statuses"]["MCPOPS-3002"] == "cancelled"
    assert closed["statuses"]["MCPOPS-3003"] == "implemented"
    assert closed["statuses"]["MCPOPS-3004"] == "implemented"
    assert closed["statuses"]["MCPOPS-3005"] == "implemented"
    # Phase 19 stays closed; global next_open is None once TINF-3100 is closed
    # (or may briefly name a later epic if one opens).
    assert closed["catalog_next_open"] in (None,) or (
        closed["catalog_next_open"] is not None
        and not str(closed["catalog_next_open"]).startswith("MCPOPS-")
    )
