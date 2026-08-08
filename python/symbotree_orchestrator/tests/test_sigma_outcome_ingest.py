"""WORLD-3402 sigma outcome ingest unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.sigma_outcome_ingest import (
    FEATURE_DIM,
    FROZEN_AUTONOMY_EDGE_TOOLS,
    MIN_HELD,
    MIN_TRAIN,
    SCHEMA_ID,
    approximate_features,
    extract_edge_tools,
    holdout_split,
    normalize_outcome,
    run_ingest,
    validate_outcome,
    verify_sigma_outcome_ingest,
)
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS as CLINIC_EDGE


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_approximate_features_dim_and_security_prior():
    feats = approximate_features(
        "crates/symbotree-cache/src/secret_masking.rs",
        continent="symbotree-cache",
        masked=True,
    )
    assert len(feats) == FEATURE_DIM
    assert feats[2] == 1.0  # path_security
    assert feats[7] == 1.0  # mask_secret


def test_approximate_features_matches_mcp_heal_priors():
    # MCP quest: ontology.rs path_priors.heal=0.0 (daemon hot_path, not heal surface)
    feats = approximate_features(
        "crates/symbotree-daemon/src/ontology.rs",
        continent="symbotree-daemon",
    )
    assert feats[3] == 0.0  # path_heal
    assert feats[4] == 0.55  # daemon hot_path soft
    # decoder continent soft-heal prior 0.6
    dec = approximate_features(
        "crates/symbotree-decoder/src/lib.rs",
        continent="symbotree-decoder",
    )
    assert dec[3] == 0.6


def test_validate_outcome_accepts_seed_row():
    root = _root()
    seed = root / "docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl"
    line = seed.read_text(encoding="utf-8").splitlines()[0]
    row = normalize_outcome(json.loads(line))
    assert validate_outcome(row) == []
    assert row["schema"] == SCHEMA_ID


def test_validate_outcome_rejects_bad_y_signed():
    row = normalize_outcome(
        {
            "schema": SCHEMA_ID,
            "locus": "crates/symbotree-daemon/src/ontology.rs",
            "context": "heal",
            "features": [0.0] * FEATURE_DIM,
            "y": "heal_locus_correct",
            "y_signed": -1,
            "source": "fixture",
            "ts": "2026-08-07T00:00:00Z",
        }
    )
    # normalize_outcome repairs y_signed from y; force mismatch after normalize.
    row["y_signed"] = -1
    assert "y_signed_mismatch" in validate_outcome(row)


def test_holdout_split_by_world_id_prefix():
    rows = [
        {
            "locus": "a",
            "world_id": "e1-train-w1",
            "ts": "2026-08-07T00:00:00Z",
            "source": "fixture",
            "y": "helpful_ranking",
            "context": "explore",
            "features": [0.0] * 10,
            "schema": SCHEMA_ID,
            "y_signed": 1,
        },
        {
            "locus": "b",
            "world_id": "e1-held-w1",
            "ts": "2026-08-07T00:00:01Z",
            "source": "fixture",
            "y": "helpful_ranking",
            "context": "explore",
            "features": [0.0] * 10,
            "schema": SCHEMA_ID,
            "y_signed": 1,
        },
    ]
    train, held = holdout_split(rows)
    assert len(train) == 1 and train[0]["locus"] == "a"
    assert len(held) == 1 and held[0]["locus"] == "b"


def test_heal_item_healed_shadow_maps_closed_loop():
    from symbotree_orchestrator.sigma_outcome_ingest import heal_item_to_outcome

    row = heal_item_to_outcome(
        {
            "path": "samples/heal-queue/known_bug.rs",
            "source": "bug_fixture",
            "component": "bootstrap",
            "status": "healed_shadow",
            "title": "known bug fixture",
            "enqueued_at": "2026-08-07T10:07:33Z",
        },
        world_id="e1-heal-queue-live",
    )
    assert row is not None
    assert row["y"] == "heal_locus_correct"
    assert row["source"] == "closed_loop_verify"
    assert row["context"] == "heal"


def test_run_ingest_green_and_floors(tmp_path: Path):
    root = _root()
    # Stage under real root so fixtures resolve; report → temp (COGARCH-3503 hygiene).
    report = run_ingest(
        root,
        write_stage=True,
        write_report=True,
        report_path=tmp_path / "WORLD-3402-ingest-report.json",
    )
    assert report["ok"] is True, report
    assert report["schema"]["schema_failures"] == 0
    assert report["counts"]["total"] >= MIN_TRAIN + MIN_HELD
    assert report["floors"]["n_train"] >= MIN_TRAIN
    assert report["floors"]["n_held"] >= MIN_HELD
    assert report["floors"]["floors_met"] is True
    assert report["runtime"]["weight_source"] == "fixed"
    assert report["runtime"]["load_enabled_default"] is False
    assert report["runtime"]["sigma_weights_load_path_present"] is True
    assert report["promote_ready"] is False
    assert report["eval_policy_snapshot"]["weight_source"] == "fixed"
    assert report["eval_policy_snapshot"]["beta"] == 0.35
    assert report["edge"]["AUTONOMY_EDGE_TOOLS_byte_stable"] is True
    assert report["edge"]["pack_context_on_edge"] is False
    assert report["edge"]["mcp_tools_new"] == 0
    assert "fs_identity" in report
    assert report["mcp_bootstrap"]["live_heal_queue_items"] >= 0
    strata = report["holdout"]["context_strata"]
    assert "by_context" in strata
    corpus = root / ".symbotree/sigma-outcomes/corpus.jsonl"
    assert corpus.is_file()
    evidence = tmp_path / "WORLD-3402-ingest-report.json"
    assert evidence.is_file()
    data = json.loads(evidence.read_text(encoding="utf-8"))
    assert data["ticket"] == "WORLD-3402"
    assert data["schema"]["schema_failures"] == 0


def test_verify_helper_ok():
    root = _root()
    result = verify_sigma_outcome_ingest(root)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3402"


def test_edge_tools_match_clinic_freeze():
    root = _root()
    tools = extract_edge_tools(root)
    assert sorted(tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert sorted(tools) == sorted(CLINIC_EDGE)
    assert "pack_context" not in tools


def test_catalog_3402_and_3405_implemented_phase29_closed():
    catalog = load_catalog(_root())
    assert catalog.get("WORLD-3402").status == "implemented"
    assert catalog.get("WORLD-3403").status == "implemented"
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None
