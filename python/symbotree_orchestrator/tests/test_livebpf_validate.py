"""TINF-3100 livebpf_validate node tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.livebpf_validate import verify_livebpf


def test_livebpf_validate_noop_for_other_tickets():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_livebpf(root, ticket_id="MCPOPS-3005"))
    assert result["skipped"] is True
    assert result["ok"] is True


def test_livebpf_3101_asserts_host_bootstrap():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_livebpf(root, ticket_id="TINF-3101"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"host_bootstrap"}
    assert result["chunks"]["host_bootstrap"]["ok"] is True


def test_livebpf_3102_asserts_daemon_env_smoke():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_livebpf(root, ticket_id="TINF-3102"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"daemon_env_smoke"}
    assert result["chunks"]["daemon_env_smoke"]["ok"] is True


def test_livebpf_3103_asserts_live_probe_attested():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_livebpf(root, ticket_id="TINF-3103"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {"live_probe_attested"}
    attested = result["chunks"]["live_probe_attested"]
    assert attested["ok"] is True, attested
    assert attested["live"] is True
    assert attested["bpftime_available"] is True


def test_livebpf_3104_closes_epic():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_livebpf(root, ticket_id="TINF-3104"))
    assert result["skipped"] is False
    assert result["ok"] is True, result
    assert set(result["chunks"]) == {
        "host_bootstrap",
        "daemon_env_smoke",
        "live_probe_attested",
        "epic_closed",
    }
    for name, chunk in result["chunks"].items():
        assert chunk["ok"] is True, (name, chunk)
    closed = result["chunks"]["epic_closed"]
    assert closed["catalog_next_open_phase19"] is None
    assert closed["catalog_next_open_phase20"] is None
    assert closed["statuses"]["TINF-3101"] == "implemented"
    assert closed["statuses"]["TINF-3102"] == "implemented"
    assert closed["statuses"]["TINF-3103"] == "implemented"
    assert closed["statuses"]["TINF-3104"] == "implemented"
