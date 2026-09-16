"""AGENT-3735 live_model_soak_label: mock default, live opt-in, 4502 parked."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.completion_cache_validate import (
    EVIDENCE_4501,
    LIVE_EVIDENCE_4501,
    LIVE_MODEL_ENV,
    MOCK_HITS,
    MOCK_N,
    SOURCE_LIVE,
    SOURCE_MOCK,
    ghost_meter_source,
    verify_completion_cache,
)

ROOT = repo_root_from(Path(__file__))
BACKEND = ROOT / "crates" / "symbotree-engine" / "src" / "backend.rs"
PARSE_EPOCH = ROOT / "crates" / "symbotree-daemon" / "src" / "parse_epoch.rs"
TICKET = ROOT / "docs" / "project-files" / "16-agent-fluency" / "AGENT-3735-live-model-soak-label.md"
ENTRY = ROOT / "scripts" / "cloud_run_entrypoint.sh"


def test_ghost_meter_source_fail_closed_when_unset(monkeypatch):
    monkeypatch.delenv(LIVE_MODEL_ENV, raising=False)
    assert ghost_meter_source() == SOURCE_MOCK
    monkeypatch.setenv(LIVE_MODEL_ENV, "0")
    assert ghost_meter_source() == SOURCE_MOCK
    monkeypatch.setenv(LIVE_MODEL_ENV, "false")
    assert ghost_meter_source() == SOURCE_MOCK
    monkeypatch.setenv(LIVE_MODEL_ENV, "")
    assert ghost_meter_source() == SOURCE_MOCK


def test_ghost_meter_source_live_is_opt_in(monkeypatch):
    monkeypatch.setenv(LIVE_MODEL_ENV, "1")
    assert ghost_meter_source() == SOURCE_LIVE
    monkeypatch.setenv(LIVE_MODEL_ENV, "true")
    assert ghost_meter_source() == SOURCE_LIVE
    monkeypatch.setenv(LIVE_MODEL_ENV, "YES")
    assert ghost_meter_source() == SOURCE_LIVE


def test_live_env_does_not_rewrite_mock_evidence(monkeypatch):
    monkeypatch.setenv(LIVE_MODEL_ENV, "1")
    result = verify_completion_cache(ROOT, ticket_id="CACHE-4501")
    assert result["ok"] is True, result["errors"]
    assert result["source"] == SOURCE_MOCK
    assert result["n"] == MOCK_N
    assert result["hits"] == MOCK_HITS
    assert result["gate_pass"] is False
    evidence = json.loads((ROOT / EVIDENCE_4501).read_text(encoding="utf-8"))
    assert evidence["source"] == SOURCE_MOCK
    assert evidence["n"] == MOCK_N
    assert evidence["hits"] == MOCK_HITS
    assert not (ROOT / LIVE_EVIDENCE_4501).is_file()


def test_mock_backend_stays_default_and_edge_unwidened():
    backend = BACKEND.read_text(encoding="utf-8")
    assert "pub struct MockBackend" in backend
    assert "Without credentials it delegates to [`MockBackend`]" in backend
    parse = PARSE_EPOCH.read_text(encoding="utf-8")
    assert "fn ghost_meter_source" in parse
    assert LIVE_MODEL_ENV in parse
    assert "retrieve_completion" not in parse
    entry = ENTRY.read_text(encoding="utf-8")
    assert "ALLOW_TOOLS=all" not in entry
    ticket = TICKET.read_text(encoding="utf-8")
    assert "SYMBOTREE_LIVE_MODEL=1" in ticket
    assert "fail-closed" in ticket
    assert "CACHE-4502" in ticket


def test_cache_4502_stays_parked():
    catalog = load_catalog(ROOT)
    assert catalog.get("CACHE-4502").is_parked
    assert catalog.get("CACHE-4503").is_parked
    assert catalog.get("CACHE-4504").is_parked
    assert catalog.get("CACHE-4505").is_parked
    assert catalog.get("CACHE-4405").is_parked
    assert catalog.next_open(55) is None
    assert load_catalog(ROOT).get("AGENT-3735").is_done
