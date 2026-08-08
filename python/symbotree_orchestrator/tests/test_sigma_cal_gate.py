"""WORLD-3405 Cal(σ) KPI / evidence gate tests (fail-closed on 3403 corpus)."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.sigma_cal_gate import (
    EVIDENCE_REL,
    EXPECTED_CONTENT_HASH,
    LOAD_FLAG,
    build_evidence,
    verify_sigma_cal_gate,
    write_evidence,
)
from symbotree_orchestrator.sigma_outcome_ingest import FROZEN_AUTONOMY_EDGE_TOOLS
from symbotree_orchestrator.sigma_weight_load import EXPECTED_CONTENT_HASH as LOAD_HASH
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS as CLINIC_EDGE


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_gate_fail_closed_on_fixture_heavy_3403():
    root = _root()
    evidence = build_evidence(root)
    assert evidence["ticket"] == "WORLD-3405"
    assert evidence["gate_pass"] is False
    assert evidence["promote_ready"] is False
    assert evidence["default_weight_source"] == "fixed"
    assert evidence["load_enabled_default"] is False
    assert evidence["load_flag"] == LOAD_FLAG
    reasons = evidence["fail_closed_reasons"]
    assert "fixture_heavy_corpus_not_promote_evidence" in reasons
    assert "primary_held_log_loss_not_strictly_better_than_w0" in reasons
    assert "secondary_pairwise_tie_no_promote" in reasons
    cal = evidence["cal_floors"]
    assert cal["fixture_heavy"] is True
    assert cal["train_floor_met"] is True
    assert cal["held_floor_met"] is True
    assert cal["primary"]["strictly_better_than_w0"] is False
    assert cal["secondary"]["tie"] is True
    assert cal["secondary"]["pass_for_promote"] is False


def test_content_hash_echoes_3403_authority():
    root = _root()
    echo = build_evidence(root)["artifact_authority"]
    assert echo["expected_content_hash"] == EXPECTED_CONTENT_HASH
    assert echo["expected_content_hash"] == LOAD_HASH
    assert echo["training_report_content_hash"] == EXPECTED_CONTENT_HASH
    assert echo["content_hash_match"] is True
    assert echo["artifact_rewritten"] is False
    assert echo["retrain_authorized"] is False


def test_land_travel_and_sign_flip_still_green():
    root = _root()
    evidence = build_evidence(root)
    assert evidence["land_travel_floors"]["pass"] is True
    assert evidence["sign_flip"]["pass"] is True
    assert evidence["sign_flip"]["default_weight_source_fixed"] is True
    assert evidence["load_path_default_off"] is True


def test_edge_byte_stable_and_no_new_mcp_tools():
    root = _root()
    edge = build_evidence(root)["edge"]
    assert edge["AUTONOMY_EDGE_TOOLS_byte_stable"] is True
    assert edge["pack_context_on_edge"] is False
    assert edge["mcp_tools_new"] == 0
    assert sorted(edge["AUTONOMY_EDGE_TOOLS"]) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert sorted(edge["AUTONOMY_EDGE_TOOLS"]) == sorted(CLINIC_EDGE)


def test_write_evidence_and_verify(tmp_path: Path):
    root = _root()
    out = tmp_path / "WORLD-3405-cal-kpi-gate-evidence.json"
    result = write_evidence(root, path=out)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3405"
    assert out.is_file()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "WORLD-3405"
    assert data["gate_pass"] is False
    assert data["promote_ready"] is False
    assert data["default_weight_source"] == "fixed"
    assert data["load_enabled_default"] is False
    assert data["artifact_authority"]["expected_content_hash"] == EXPECTED_CONTENT_HASH
    assert data["catalog"]["WORLD-3405"] == "implemented"
    assert data["catalog"]["next_open_29"] is None
    assert data["edge"]["mcp_tools_new"] == 0
    assert "E5_attending_clinic" in data["out_of_scope"]


def test_write_evidence_skips_committed_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result["ok"] is True
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_verify_helper_ok():
    root = _root()
    result = verify_sigma_cal_gate(root)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3405"
    assert result["evidence"]["gate_pass"] is False
    assert result["evidence"]["promote_ready"] is False


def test_catalog_3405_implemented_phase29_closed():
    catalog = load_catalog(_root())
    assert catalog.get("WORLD-3402").status == "implemented"
    assert catalog.get("WORLD-3403").status == "implemented"
    assert catalog.get("WORLD-3404").status == "implemented"
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None
