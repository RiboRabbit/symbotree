"""PLATOPT-3200 platopt_validate node tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.platopt_validate import verify_platopt


def test_platopt_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="TINF-3205"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_platopt_3201_asserts_inventory():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3201"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"inventory_attested"}
    assert result["chunks"]["inventory_attested"]["ok"] is True


def test_platopt_3202_asserts_ingest():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3202"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"ingest_attested"}
    assert result["chunks"]["ingest_attested"]["ok"] is True


def test_platopt_3203_asserts_probe():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3203"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"probe_attested"}
    attested = result["chunks"]["probe_attested"]
    assert attested["ok"] is True, attested
    assert attested["live"] is True
    assert attested["bpftime_available"] is True


def test_platopt_3204_asserts_campaign():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3204"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"campaign_attested"}
    attested = result["chunks"]["campaign_attested"]
    assert attested["ok"] is True, attested
    assert attested["main_untouched"] is True
    assert attested["platform_crates_ge_3"] is True


def test_platopt_3205_asserts_policy():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3205"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"policy_governor"}
    assert result["chunks"]["policy_governor"]["ok"] is True


def test_platopt_3206_closes_epic():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3206"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {
        "inventory_attested",
        "ingest_attested",
        "probe_attested",
        "campaign_attested",
        "policy_governor",
        "cadence_runbook",
        "attestation_index",
        "edge_unchanged",
        "epic_closed",
    }
    for name, chunk in result["chunks"].items():
        assert chunk["ok"] is True, (name, chunk)
    closed = result["chunks"]["epic_closed"]
    assert closed["catalog_next_open_phase25"] is None
    assert closed["catalog_next_open_phase26"] is None
    # Product-asked Phase 27 WORLD / Phase 28 E4 / Phase 47 fluency may be global next_open.
    nxt = closed["catalog_next_open"]
    assert (
        nxt is None
        or str(nxt).startswith("WORLD-330")
        or str(nxt).startswith("CLOUD-16")
        or str(nxt).startswith("AGENT-370")
    )
    for tid in (
        "PLATOPT-3201",
        "PLATOPT-3202",
        "PLATOPT-3203",
        "PLATOPT-3204",
        "PLATOPT-3205",
        "PLATOPT-3206",
    ):
        assert closed["statuses"][tid] == "implemented"


def test_catalog_phase25_empty_after_3206():
    catalog = load_catalog()
    assert catalog.get("PLATOPT-3206").status == "implemented"
    assert catalog.get("PLATOPT-3206").is_done is True
    assert catalog.next_open(25) is None
    assert catalog.next_open(26) is None
    nxt = catalog.next_open()
    assert nxt is None or str(nxt.id).startswith("CLOUD-16") or str(nxt.id).startswith(
        "AGENT-370"
    )
    assert catalog.next_open(27) is None
