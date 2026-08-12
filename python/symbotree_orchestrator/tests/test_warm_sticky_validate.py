"""TINF-3200 warm_sticky_validate node tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.warm_sticky_validate import verify_warm_sticky


def test_warm_sticky_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3104"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_warm_sticky_3201_asserts_adr():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3201"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"adr_option_a"}
    assert result["chunks"]["adr_option_a"]["ok"] is True


def test_warm_sticky_3202_asserts_bootstrap():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3202"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"bootstrap_once"}
    assert result["chunks"]["bootstrap_once"]["ok"] is True


def test_warm_sticky_3203_asserts_refresh():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3203"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"refresh_path"}
    assert result["chunks"]["refresh_path"]["ok"] is True


def test_warm_sticky_3204_asserts_runbook():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3204"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"runbook_url"}
    assert result["chunks"]["runbook_url"]["ok"] is True


def test_warm_sticky_3205_closes_epic():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_warm_sticky(root, ticket_id="TINF-3205"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {
        "adr_option_a",
        "bootstrap_once",
        "refresh_path",
        "runbook_url",
        "n1_escape_hatch",
        "edge_unchanged",
        "epic_closed",
    }
    for name, chunk in result["chunks"].items():
        assert chunk["ok"] is True, (name, chunk)
    closed = result["chunks"]["epic_closed"]
    assert closed["catalog_next_open_phase26"] is None
    # Phase 25 emptied by PLATOPT-3206; warm_sticky must not demand it open.
    assert closed["catalog_next_open_phase25"] is None
    # Phase 27 WORLD / Phase 28 E4 / Phase 47 fluency may be product-asked next_open.
    nxt = closed["catalog_next_open"]
    assert (
        nxt is None
        or str(nxt).startswith("WORLD-330")
        or str(nxt).startswith("CLOUD-16")
        or str(nxt).startswith("AGENT-370")
    )
    assert closed["statuses"]["TINF-3201"] == "implemented"
    assert closed["statuses"]["TINF-3202"] == "implemented"
    assert closed["statuses"]["TINF-3203"] == "implemented"
    assert closed["statuses"]["TINF-3204"] == "implemented"
    assert closed["statuses"]["TINF-3205"] == "implemented"
