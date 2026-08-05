"""Tests for CLI-1101 unified CLI framework LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator import cli_framework
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.cli_framework import (
    REQUIRED_HELP_SUBCOMMANDS,
    dispatch_cli_help,
    dispatch_cli_invalid_args,
    dispatch_cli_parse_latency,
    verify_cli_framework,
)
from symbotree_orchestrator.graph import cli_framework_node


def test_verify_cli_framework_skips_without_binary(monkeypatch):
    monkeypatch.setattr(cli_framework, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(cli_framework, "_prefer_release_binary", lambda _root: None)
    monkeypatch.setattr(cli_framework, "cargo_available", lambda: False)
    result = asyncio.run(verify_cli_framework(Path(".")))
    assert result["skipped"] is True


def test_verify_cli_framework_aggregates(monkeypatch):
    async def fake_help(root, **kwargs):
        return {"ok": True, "skipped": False, "missing_subcommands": []}

    async def fake_parse(root, **kwargs):
        return {"ok": True, "skipped": False, "elapsed_ms": 3.2, "has_root": True}

    async def fake_invalid(root, **kwargs):
        return {"ok": True, "skipped": False, "descriptive": True, "returncode": 2}

    monkeypatch.setattr(cli_framework, "dispatch_cli_help", fake_help)
    monkeypatch.setattr(cli_framework, "dispatch_cli_parse_latency", fake_parse)
    monkeypatch.setattr(cli_framework, "dispatch_cli_invalid_args", fake_invalid)
    result = asyncio.run(verify_cli_framework(Path(".")))
    assert result["ok"] is True
    assert result["chunk_count"] == 3
    assert result["parse_latency"]["elapsed_ms"] == 3.2


def test_cli_framework_node_noop_for_other_tickets():
    state = {
        "root": ".",
        "selected": {"id": "DECODER-504"},
        "apply": True,
        "execution": {"ok": True},
    }
    result = asyncio.run(cli_framework_node(state))
    assert result == {}


@pytest.mark.integration
def test_cli_framework_live_help_and_parse_latency():
    root = repo_root_from(Path(__file__))
    help_r = asyncio.run(dispatch_cli_help(root))
    if help_r.get("skipped"):
        return
    assert help_r["ok"] is True, help_r
    for name in REQUIRED_HELP_SUBCOMMANDS:
        assert name not in (help_r.get("missing_subcommands") or [])

    parse_r = asyncio.run(dispatch_cli_parse_latency(root))
    if parse_r.get("skipped"):
        return
    assert parse_r["ok"] is True, parse_r
    budget = float(parse_r.get("budget_ms") or 50.0)
    assert float(parse_r["elapsed_ms"]) < budget

    invalid_r = asyncio.run(dispatch_cli_invalid_args(root))
    if invalid_r.get("skipped"):
        return
    assert invalid_r["ok"] is True, invalid_r
