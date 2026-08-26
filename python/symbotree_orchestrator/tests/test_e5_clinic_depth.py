"""COGARCH-3510 — E5 clinic depth unit tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.e5_clinic_depth import (
    EVIDENCE_OUT_REL,
    EXPECTED_MATURITY_HASH,
    GOLD_LOCI,
    K_DEFAULT,
    PRECISION_AT_K_FLOOR,
    attending_dx_rx_depth,
    build_evidence,
    fuse_clinic_candidates,
    inspect_3510_markers,
    precision_at_k,
    rank_clinic_candidates,
    verify_e5_clinic_depth,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_fuse_and_rank_precision_meets_floor():
    fused = fuse_clinic_candidates(_root(), None, context="heal")
    assert len(fused) >= 3
    loci = rank_clinic_candidates(fused, context="heal", limit=K_DEFAULT)
    p = precision_at_k(loci, k=K_DEFAULT)
    assert p >= PRECISION_AT_K_FLOOR, (p, [x["path"] for x in loci])
    assert any(loc.get("edit_preferred") for loc in loci)


def test_rank_is_nlogn_shape_not_exponential():
    # Synthetic n candidates; ranking must return ≤K and prefer gold.
    rows = [
        {
            "path": f"noise/file_{i}.rs",
            "context": "heal",
            "kind": "noise",
            "sigma": -0.1,
            "score": 0.1,
            "affordance": "heal_queue",
            "source": "synthetic",
            "in_gold": False,
            "edit_preferred": False,
            "resolve_path": "world_navigation",
        }
        for i in range(50)
    ]
    gold_path = next(iter(GOLD_LOCI))
    rows.append(
        {
            "path": gold_path,
            "context": "heal",
            "kind": "risk",
            "sigma": -0.95,
            "score": 0.95,
            "affordance": "heal_queue",
            "source": "synthetic",
            "in_gold": True,
            "edit_preferred": True,
            "resolve_path": "query_ast_node_edit",
            "node_id": 1,
        }
    )
    top = rank_clinic_candidates(rows, context="heal", limit=5)
    assert len(top) == 5
    assert top[0]["path"] == gold_path


def test_attending_dx_rx_depth_sandbox():
    session = attending_dx_rx_depth(_root())
    assert session["ok"] is True, session["fail_closed_reasons"]
    assert session["e5_depth"] is True
    assert session["false_promote_to_main"] == 0
    assert session["main_untouched"] is True
    assert session["l5_auto_merge"] is False
    assert session["precision_at_k"] >= session["precision_at_k_floor"]
    assert session["rx_plan"]["edit_preferred_count"] >= 1
    assert session["mechanism"]["dx_rx"].startswith("precision_at_k")


def test_3510_markers():
    m = inspect_3510_markers(_root())
    assert m["adr_present"] is True
    assert m["module_present"] is True
    assert m["no_plasticity_sgd_in_3510"] is True
    assert m["no_stream_302_rewrite"] is True
    assert m["ci_load0_pin_github"] is True
    assert m["ci_load0_pin_circle"] is True
    assert m["ci_policy_fast_note_github"] is True
    assert m["ci_policy_fast_note_circle"] is True
    assert m["mcp_tools_new"] == 0


def test_verify_with_live_probe():
    live = {
        "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
        "fs_identity": "session",
        "bytes_source": "plane_checkout",
        "homeostasis_fatigue": "threshold_up",
        "context_loss": False,
        "clamped": False,
        "LAND_tokens": 914,
        "LAND_base": 914,
        "continent_coverage": 1.0,
        "H_S": "4437ca54b40279ac21676a5445516a8972d228db6bf33dbc96c9df3e482094f4",
        "hubs_sampled": 2,
        "quotient": {
            "ticket": "COGARCH-3509",
            "epoch": "E2",
            "n": 2,
            "m": 2,
            "reuse": 0.0,
            "ratio": 1.0,
        },
        "role_arch_present": True,
        "aid_present": True,
    }
    result = verify_e5_clinic_depth(_root(), live_probe=live)
    assert result["ok"] is True
    ev = result["evidence"]
    assert ev["mcp_tools_new"] == 0
    assert ev["edge_byte_stable"] is True
    assert ev["l5_auto_merge"] is False
    assert ev["main_untouched"] is True
    assert ev["live_mcp_3508_3509_nonregress"]["calibrated"] is True
    assert ev["live_mcp_3508_3509_nonregress"]["e2_envelope_present"] is True
    assert ev["plasticity_3515"]["implemented_in_3510"] is False
    assert ev["precision_at_k"] >= PRECISION_AT_K_FLOOR


def test_write_evidence_temp(tmp_path: Path):
    out = tmp_path / "e5-depth.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3510"
    assert data["false_promote_to_main"] == 0


def test_write_skips_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase40():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3510").status == "implemented"
    assert catalog.get("COGARCH-3515").status == "implemented"
    assert catalog.get("COGARCH-3515").needs_work is False
    assert catalog.next_open(40) is None
    # Chartered plasticity must not reopen closed phases; Phase 47 fluency may be next.
    nxt = catalog.next_open()
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    assert is_allowed_successor_next_open(None if nxt is None else nxt.id)


def test_build_evidence_schema():
    ev = build_evidence(_root())
    for k in (
        "ok",
        "claim",
        "complexity",
        "math",
        "residual_risks",
        "falsification",
        "stress_test",
        "out_of_scope",
        "plasticity_3515",
    ):
        assert k in ev


def test_sast_node_id_preferred_for_edit():
    fused = fuse_clinic_candidates(_root(), None)
    unsafe = next(c for c in fused if c["path"].endswith("unsafe_exec.c"))
    assert unsafe.get("node_id") == 42
    assert unsafe.get("edit_preferred") is True
    assert unsafe.get("resolve_path") == "query_ast_node_edit"
