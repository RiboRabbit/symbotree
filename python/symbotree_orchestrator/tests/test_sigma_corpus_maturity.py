"""WORLD-3406 corpus maturity + dry re-eval unit tests."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.sigma_corpus_maturity import (
    ARTIFACT_REL,
    CORPUS_EVIDENCE_REL,
    FIXTURE_SHARE_MAX,
    GATE_EVIDENCE_REL,
    HASH_3403,
    TRAINING_REPORT_REL,
    authorize_dry_retrain,
    build_mature_corpus,
    run_maturity_pipeline,
    verify_sigma_corpus_maturity,
)
from symbotree_orchestrator.sigma_outcome_ingest import FROZEN_AUTONOMY_EDGE_TOOLS, run_ingest
from symbotree_orchestrator.sigma_weight_load import EXPECTED_CONTENT_HASH as LOAD_HASH
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS as CLINIC_EDGE

_PINNED_MATURITY_SHA256 = (
    "4e7891be8fce8c09aa3563269d6e7bb15f4b65a81ba1d9531852b3012bcceae3"
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_maturity_corpus_non_fixture_and_floors():
    root = _root()
    corpus = build_mature_corpus(root, write_stage=True)
    assert corpus["ok"] is True
    assert corpus["fixture_ratio"] < FIXTURE_SHARE_MAX
    assert corpus["fixture_heavy"] is False
    assert corpus["non_fixture_heavy"] is True
    assert corpus["non_fixture_heavy_held"] is True
    assert corpus["floors"]["floors_met"] is True
    assert corpus["floors"]["n_train"] >= 32
    assert corpus["floors"]["n_held"] >= 16
    assert "fixture" in (corpus["counts"]["by_source"] or {})
    # Maturity rows must not be labeled source=fixture.
    assert corpus["maturity_rows_loaded"] >= 40
    auth = authorize_dry_retrain(corpus)
    assert auth["retrain_authorized"] is True


def test_default_ingest_excludes_maturity_keeps_phase29_mass():
    root = _root()
    report = run_ingest(root, write_stage=True, write_report=False)
    by_source = report["counts"]["by_source"]
    n_fixture = by_source.get("fixture", 0)
    n_total = report["counts"]["total"]
    # Maturity JSONL must not inflate default 3402 ingest.
    assert n_fixture == 40
    assert n_total >= 75
    assert (n_fixture / n_total) >= 0.4
    # No maturity world_ids in the default Stage splits.
    corpus = (root / ".symbotree/sigma-outcomes/corpus.jsonl").read_text(encoding="utf-8")
    assert "e1-train-m1" not in corpus
    assert "WORLD-3406 maturity" not in corpus


def test_pipeline_dry_retrain_and_fail_closed_honesty(tmp_path: Path):
    root = _root()
    result = run_maturity_pipeline(root, evidence_dir=tmp_path)
    assert result["ok"] is True
    gate = result["gate"]
    assert gate["load_enabled_default"] is False
    assert gate["default_weight_source"] == "fixed"
    assert gate["edge"]["AUTONOMY_EDGE_TOOLS_byte_stable"] is True
    assert gate["edge"]["pack_context_on_edge"] is False
    assert gate["edge"]["mcp_tools_new"] == 0
    assert sorted(gate["edge"]["AUTONOMY_EDGE_TOOLS"]) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert sorted(gate["edge"]["AUTONOMY_EDGE_TOOLS"]) == sorted(CLINIC_EDGE)
    assert gate["catalog"]["next_open_29"] is None
    assert gate["catalog"]["E5"] == "closed"
    assert "E5_attending_clinic" in gate["out_of_scope"]

    # Retrain authorized → training report (temp) + maturity artifact (temp).
    assert result["retrain"]["retrain_authorized"] is True
    assert result["training"] is not None
    new_hash = result["training"]["content_hash"]
    assert new_hash
    assert new_hash != HASH_3403
    assert HASH_3403 == LOAD_HASH
    assert (tmp_path / TRAINING_REPORT_REL.name).is_file()
    assert (tmp_path / ARTIFACT_REL.name).is_file()
    # Calibrated maturity pin under .symbotree must stay byte-stable.
    pinned = root / ARTIFACT_REL
    assert pinned.is_file()
    pinned_sha = hashlib.sha256(pinned.read_bytes()).hexdigest()
    assert pinned_sha == _PINNED_MATURITY_SHA256
    # Frozen 3403 report must remain Phase 29 authority echo.
    report_3403 = json.loads(
        (root / "docs/project-files/14-world/WORLD-3403-training-report.json").read_text(
            encoding="utf-8"
        )
    )
    assert report_3403["ticket"] == "WORLD-3403"
    assert report_3403["artifact"]["content_hash"] == HASH_3403

    train_3406 = json.loads((tmp_path / TRAINING_REPORT_REL.name).read_text(encoding="utf-8"))
    assert train_3406["ticket"] == "WORLD-3406"
    assert train_3406["retrain_authorized"] is True
    assert train_3406["promote_ready"] is False
    assert train_3406["runtime"]["load_enabled_default"] is False
    assert train_3406["label_provenance"]["fixture_heavy"] is False

    # gate_pass may be true or false; promote_ready tracks it; never default-on.
    assert gate["promote_ready"] is gate["gate_pass"]
    if gate["gate_pass"]:
        assert gate["cal_floors"]["primary"]["pass"] is True
        assert gate["cal_floors"]["fixture_heavy"] is False
    else:
        assert gate["promote_ready"] is False
        assert len(gate["fail_closed_reasons"]) >= 1

    assert (tmp_path / CORPUS_EVIDENCE_REL.name).is_file()
    assert (tmp_path / GATE_EVIDENCE_REL.name).is_file()
    corpus_ev = json.loads((tmp_path / CORPUS_EVIDENCE_REL.name).read_text(encoding="utf-8"))
    assert corpus_ev["fixture_ratio"] < FIXTURE_SHARE_MAX
    assert corpus_ev["load_enabled_default"] is False


def test_pipeline_skips_committed_docs_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    gate_path = root / GATE_EVIDENCE_REL
    before = gate_path.read_bytes()
    result = run_maturity_pipeline(root, write_evidence=False)
    after = gate_path.read_bytes()
    assert result["ok"] is True
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_verify_helper_ok():
    root = _root()
    result = verify_sigma_corpus_maturity(root)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3406"


def test_catalog_phase30_3406_and_phase29_closed():
    catalog = load_catalog(_root())
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None
    t3406 = catalog.get("WORLD-3406")
    assert t3406 is not None
    assert t3406.status == "implemented"
    # E5 must not be opened by this ticket.
    assert catalog.next_open(30) is None or catalog.next_open(30).id != "E5"
