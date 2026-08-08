"""Tests for COGARCH-3519 remote plane_split plastic RPC harness."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.durable_plastic_artifact import (
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    build_artifact,
    maturity_sha256,
)
from symbotree_orchestrator.online_plasticity import DEFAULT_CLIP_EPS, FLAT_DIM, offline_prior_flat
from symbotree_orchestrator.remote_plane_split_plastic_rpc import (
    TICKET,
    build_evidence,
    human_unlock_continuity_3519,
    inspect_3519_markers,
    measure_remote_rpc_kpis,
    sync_artifacts,
    sync_gate_matrix,
    write_evidence,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_remote_rpc_kpis() -> None:
    kpis = measure_remote_rpc_kpis()
    assert kpis["ok"] is True
    assert kpis["shared_fs_nonregress"] is True
    assert kpis["plane_split_no_peer_refused"] is True
    assert kpis["plane_split_rpc_pin_refused"] is True
    assert kpis["plane_split_rpc_bit_identical"] is True
    assert kpis["plane_split_rpc_lww_peer_wins"] is True
    assert kpis["cross_tenant_refused"] is True
    assert kpis["within_clip_c"] is True
    assert kpis["flat_dim"] == FLAT_DIM


def test_sync_gate_matrix_includes_plane_split_rpc() -> None:
    rows = sync_gate_matrix()
    assert any(r["sync_mode"] == "plane_split_rpc" for r in rows)
    assert any(r["reason"] == "plane_split_rpc_pin_disabled" for r in rows)
    assert any(r["reason"] == "e4_remote_bit_identity_unproven" for r in rows)
    assert rows[0]["sync_applied"] is False


def test_plane_split_rpc_bit_identical() -> None:
    prior = offline_prior_flat()
    w = list(prior)
    w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    art = build_artifact(w, promote_ready=False, updates_applied=2)
    r = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    assert r["sync_applied"] is True
    assert r["sync_mode"] == "plane_split_rpc"
    assert r["sync_bit_identical"] is True
    assert r["sync_rpc_ok"] is True
    assert r["sync_transport"] == "peer_path_rpc"
    assert r["sync_content_hash"] == art["content_hash"]
    assert r["remote_ticket"] == TICKET


def test_plane_split_refuses_without_peer_or_rpc_pin() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    no_peer = sync_artifacts(
        art,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    assert no_peer["sync_reason"] == "e4_remote_bit_identity_unproven"
    no_rpc = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=False,
    )
    assert no_rpc["sync_reason"] == "plane_split_rpc_pin_disabled"


def test_cross_tenant_plane_split_refused() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    cross = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    assert cross["sync_reason"] == "cross_tenant_refused"


def test_human_unlock_continuity_3519() -> None:
    unlock = human_unlock_continuity_3519()
    assert unlock["authorized"] is True
    assert unlock["human_unlock_3517"]["authorized"] is True
    assert "SYMBOTREE_PLASTIC_SYNC_RPC" in unlock["pins_authorized"]
    assert unlock["maturity_invariant"]["content_hash"] == EXPECTED_MATURITY_HASH
    assert unlock["maturity_invariant"]["sha256"] == EXPECTED_MATURITY_SHA256


def test_3519_markers_and_maturity_bytes() -> None:
    root = _root()
    markers = inspect_3519_markers(root)
    assert markers["module_present"]
    assert markers["remote_ticket_in_rs"]
    assert markers["plane_split_rpc_mode"]
    assert markers["sync_rpc_ok_field"]
    assert markers["edge_test_3519"]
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
    assert "COGARCH-3519" in tickets
    ev = build_evidence(root)
    assert ev["ticket"] == TICKET
    assert ev["expected_maturity_content_hash"] == EXPECTED_MATURITY_HASH
    assert ev["mcp_tools_new"] == 0
    assert ev["l5_auto_merge"] is False
    assert "human_unlock_continuity_3519" in ev
    assert "qa_matrix_cases" in ev
    assert ev["catalog"]["COGARCH-3519"] == "implemented"
