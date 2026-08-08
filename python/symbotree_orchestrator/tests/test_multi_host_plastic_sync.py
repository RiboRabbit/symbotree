"""Tests for COGARCH-3518 E4-gated multi-host plastic sync harness."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.durable_plastic_artifact import (
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    build_artifact,
    maturity_sha256,
)
from symbotree_orchestrator.multi_host_plastic_sync import (
    TICKET,
    build_evidence,
    human_unlock_3517_section,
    inspect_3518_markers,
    measure_sync_kpis,
    sync_artifacts,
    sync_gate_matrix,
    tenant_partition,
    write_evidence,
)
from symbotree_orchestrator.online_plasticity import DEFAULT_CLIP_EPS, FLAT_DIM, offline_prior_flat


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_sync_kpis_shared_fs_lww_and_refuses() -> None:
    kpis = measure_sync_kpis()
    assert kpis["ok"] is True
    assert kpis["shared_fs_ok"] is True
    assert kpis["lww_peer_wins"] is True
    assert kpis["cross_tenant_refused"] is True
    assert kpis["plane_split_refused"] is True
    assert kpis["prior_mismatch_refused"] is True
    assert kpis["promote_maturity_refused"] is True
    assert kpis["within_clip_c"] is True
    assert kpis["flat_dim"] == FLAT_DIM


def test_sync_gate_matrix_fail_closed_rows() -> None:
    rows = sync_gate_matrix()
    assert rows[0]["sync_applied"] is False
    assert rows[1]["sync_applied"] is False
    assert any(r["sync_mode"] == "shared_fs" for r in rows)
    assert any(r["reason"] == "cross_tenant_refused" for r in rows)


def test_shared_fs_identical_hash() -> None:
    prior = offline_prior_flat()
    w = list(prior)
    w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    art = build_artifact(w, promote_ready=False, updates_applied=2)
    r = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="local",
    )
    assert r["sync_applied"] is True
    assert r["sync_mode"] == "shared_fs"
    assert r["sync_content_hash"] == art["content_hash"]


def test_cross_tenant_and_plane_split() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    cross = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="local",
    )
    assert cross["sync_reason"] == "cross_tenant_refused"
    plane = sync_artifacts(
        art,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
    )
    assert plane["sync_reason"] == "e4_remote_bit_identity_unproven"


def test_tenant_partition() -> None:
    assert tenant_partition("tenant:alpha:s1") == "alpha"
    assert tenant_partition("tenant:beta:x") == "beta"
    assert tenant_partition("opaque-a") != tenant_partition("opaque-b")


def test_human_unlock_3517_phase0() -> None:
    unlock = human_unlock_3517_section()
    assert unlock["authorized"] is True
    assert unlock["unlock_scope"] == "COGARCH-3517_durable_plastic_adapter_only"
    assert "offline_maturity_retrain" in unlock["not_in_scope"]
    assert unlock["maturity_invariant"]["content_hash"] == EXPECTED_MATURITY_HASH
    assert unlock["maturity_invariant"]["sha256"] == EXPECTED_MATURITY_SHA256
    assert unlock["promote_semantics"] == "plastic_adapter_file_only"


def test_3518_markers_and_maturity_bytes() -> None:
    root = _root()
    markers = inspect_3518_markers(root)
    assert markers["module_present"]
    assert markers["sync_ticket_in_rs"]
    assert markers["sync_applied_field"]
    assert markers["cross_tenant_refuse"]
    assert markers["maturity_hash_pin"]
    assert markers["maturity_sha256_pin"]
    assert markers["edge_byte_stable"]
    assert maturity_sha256(root) == EXPECTED_MATURITY_SHA256


def test_write_evidence_temp() -> None:
    root = _root()
    assert write_evidence(root, committed=False) is None


def test_catalog_and_evidence_shape() -> None:
    root = _root()
    tickets = (root / "agents/tickets.yaml").read_text(encoding="utf-8")
    assert "COGARCH-3518" in tickets
    ev = build_evidence(root)
    assert ev["ticket"] == TICKET
    assert ev["expected_maturity_content_hash"] == EXPECTED_MATURITY_HASH
    assert ev["mcp_tools_new"] == 0
    assert ev["l5_auto_merge"] is False
    assert "human_unlock_3517" in ev
    assert "qa_matrix_cases" in ev
    assert ev["catalog"]["COGARCH-3518"] == "implemented"
