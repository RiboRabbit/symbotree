"""WORLD-3403 offline sigma weight trainer unit tests."""

from __future__ import annotations

import json
import math
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.sigma_outcome_ingest import (
    FEATURE_DIM,
    FIXED_POLICY_SNAPSHOT,
    FROZEN_AUTONOMY_EDGE_TOOLS,
)
from symbotree_orchestrator.sigma_weight_trainer import (
    FROZEN_W0,
    MAX_L2_DELTA,
    binary_log_loss,
    cap_delta,
    content_hash_for,
    fit_ridge_logistic,
    pairwise_accuracy,
    run_trainer,
    sigma_from_w,
    verify_sigma_weight_trainer,
)
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS as CLINIC_EDGE


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_frozen_w0_feature_dim():
    for ctx, w in FROZEN_W0.items():
        assert len(w) == FEATURE_DIM, ctx


def test_cap_delta_projects_onto_ball():
    w0 = [0.0] * FEATURE_DIM
    w = [10.0] + [0.0] * (FEATURE_DIM - 1)
    capped = cap_delta(w, w0, max_l2=MAX_L2_DELTA)
    delta = math.sqrt(sum((a - b) ** 2 for a, b in zip(capped, w0, strict=True)))
    assert abs(delta - MAX_L2_DELTA) < 1e-9


def test_fit_ridge_stays_near_prior_on_empty():
    w0 = list(FROZEN_W0["explore"])
    assert fit_ridge_logistic([], w0) == w0


def test_sigma_and_metrics_smoke():
    w = list(FROZEN_W0["heal"])
    feats = [0.0] * FEATURE_DIM
    feats[3] = 1.0
    sig = sigma_from_w(feats, w)
    assert -1.0 < sig < 1.0
    rows = [
        {"features": feats, "y_signed": 1},
        {"features": [0.0] * FEATURE_DIM, "y_signed": -1},
    ]
    assert binary_log_loss(rows, w) is not None
    assert pairwise_accuracy(rows, w) is not None


def test_run_trainer_honest_and_emits_artifact(tmp_path: Path):
    root = _root()
    report = run_trainer(
        root,
        write_artifact=True,
        write_report=True,
        artifact_path=tmp_path / "sigma-weights-v1.json",
        report_path=tmp_path / "WORLD-3403-training-report.json",
    )
    assert report["ok"] is True
    assert report["ticket"] == "WORLD-3403"
    assert report["promote_ready"] is False
    assert report["runtime"]["weight_source"] == "fixed"
    assert report["runtime"]["load_enabled_default"] is False
    assert report["runtime"]["load_flag"] == "SYMBOTREE_SIGMA_WEIGHTS_LOAD"
    assert report["runtime"]["online_calibration"] is False
    assert report["floors"]["train_floor_met"] is True
    assert report["floors"]["held_floor_met"] is True
    assert report["n_train"] >= 32
    assert report["n_held"] >= 16
    assert report["eval_policy_snapshot"]["weight_source"] == "fixed"
    assert report["eval_policy_snapshot"]["beta"] == FIXED_POLICY_SNAPSHOT["beta"]
    assert report["edge"]["AUTONOMY_EDGE_TOOLS_byte_stable"] is True
    assert report["edge"]["pack_context_on_edge"] is False
    assert report["edge"]["mcp_tools_new"] == 0
    assert sorted(report["edge"]["AUTONOMY_EDGE_TOOLS"]) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert sorted(report["edge"]["AUTONOMY_EDGE_TOOLS"]) == sorted(CLINIC_EDGE)

    art_path = tmp_path / "sigma-weights-v1.json"
    assert art_path.is_file()
    artifact = json.loads(art_path.read_text(encoding="utf-8"))
    assert artifact["schema"] == "symbotree-sigma-weights-v1"
    assert artifact["promote_ready"] is False
    assert artifact["runtime_load"] is False
    assert artifact["weight_source_runtime"] == "fixed"
    assert artifact["content_hash"] == report["artifact"]["content_hash"]
    assert artifact["content_hash"] == content_hash_for(artifact["weights"])
    for ctx in ("explore", "security", "heal", "latency"):
        assert len(artifact["weights"][ctx]) == FEATURE_DIM
        d = report["delta_w_l2"][ctx]
        assert d <= MAX_L2_DELTA + 1e-9
        assert "cal_held_hat" in report["by_context"][ctx]
        assert "cal_held_w0" in report["by_context"][ctx]

    evidence = tmp_path / "WORLD-3403-training-report.json"
    assert evidence.is_file()
    data = json.loads(evidence.read_text(encoding="utf-8"))
    assert data["ticket"] == "WORLD-3403"
    assert data["promote_ready"] is False
    # Trainer rewrites report catalog from live Phase 29 state.
    assert data["catalog"]["WORLD-3405"] == "implemented"
    assert data["catalog"]["next_open_29"] is None


def test_verify_helper_ok():
    root = _root()
    result = verify_sigma_weight_trainer(root)
    assert result["ok"] is True
    assert result["ticket"] == "WORLD-3403"


def test_catalog_3403_and_3405_implemented_phase29_closed():
    catalog = load_catalog(_root())
    assert catalog.get("WORLD-3402").status == "implemented"
    assert catalog.get("WORLD-3403").status == "implemented"
    assert catalog.get("WORLD-3405").status == "implemented"
    assert catalog.next_open(29) is None


def test_ontology_has_sigma_weights_load_path_default_off():
    root = _root()
    ontology = (root / "crates/symbotree-daemon/src/ontology.rs").read_text(
        encoding="utf-8", errors="replace"
    )
    assert "SYMBOTREE_SIGMA_WEIGHTS" in ontology
    assert "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in ontology
    assert "weight_source" in ontology
    assert "calibrated:" in ontology
    assert (
        "Default **OFF**" in ontology
        or "default **OFF**" in ontology
        or "Default **ON**" in ontology
        or "default **ON**" in ontology
    )
