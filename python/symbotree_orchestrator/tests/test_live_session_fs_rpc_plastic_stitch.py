"""Tests for COGARCH-3520 live session FS-RPC plastic stitch harness."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.durable_plastic_artifact import (
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    build_artifact,
    maturity_sha256,
)
from symbotree_orchestrator.live_session_fs_rpc_plastic_stitch import (
    E4_ABSENT,
    E4_PROVEN,
    TICKET,
    build_evidence,
    e4_fs_stitch_from_sync,
    human_unlock_continuity_3520,
    inspect_3520_markers,
    measure_session_fs_rpc_kpis,
    sync_artifacts,
    sync_gate_matrix,
    write_evidence,
)
from symbotree_orchestrator.online_plasticity import (
    DEFAULT_CLIP_EPS,
    FLAT_DIM,
    offline_prior_flat,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_session_fs_rpc_kpis() -> None:
    kpis = measure_session_fs_rpc_kpis()
    assert kpis["ok"] is True
    assert kpis["session_fs_rpc_bit_identical"] is True
    assert kpis["session_fs_rpc_lww_peer_wins"] is True
    assert kpis["e4_fs_stitch_proven"] is True
    assert kpis["peer_path_rpc_nonregress"] is True
    assert kpis["bridge_missing_named"] is True
    assert kpis["byte_budget_refused"] is True
    assert kpis["cross_tenant_refused"] is True
    assert kpis["within_clip_c"] is True
    assert kpis["flat_dim"] == FLAT_DIM


def test_sync_gate_matrix_includes_session_fs_rpc() -> None:
    rows = sync_gate_matrix()
    assert any(r["sync_mode"] == "session_fs_rpc" for r in rows)
    assert any(r["sync_transport"] == "session_fs_rpc" for r in rows)
    assert any(r["reason"] == "session_fs_rpc_bridge_missing" for r in rows)
    assert rows[0]["sync_applied"] is False


def test_session_fs_rpc_bit_identical_upgrades_e4() -> None:
    prior = offline_prior_flat()
    w = list(prior)
    w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    art = build_artifact(w, promote_ready=False, updates_applied=2)
    r = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="session",
        sync_rpc=True,
        workspace_session=True,
    )
    assert r["sync_applied"] is True
    assert r["sync_transport"] == "session_fs_rpc"
    assert r["sync_bit_identical"] is True
    assert r["sync_rpc_ok"] is True
    assert r["stitch_ticket"] == TICKET
    assert r["e4_fs_stitch"] == E4_PROVEN
    assert e4_fs_stitch_from_sync(r) == E4_PROVEN


def test_peer_path_rpc_does_not_fake_e4_proven() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    r = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=False,
    )
    assert r["sync_transport"] == "peer_path_rpc"
    assert r["sync_applied"] is True
    assert r["e4_fs_stitch"] == E4_ABSENT


def test_bridge_missing_and_budget_refuse() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    missing = sync_artifacts(
        art,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=False,
    )
    assert missing["sync_reason"] == "session_fs_rpc_bridge_missing"
    assert missing["e4_fs_stitch"] == "refused_session_fs_rpc_bridge_missing"
    budget = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=True,
        peer_bytes=b"x" * 32001,
    )
    assert budget["sync_reason"] == "session_fs_rpc_byte_budget"


def test_cross_tenant_session_fs_rpc_refused() -> None:
    prior = offline_prior_flat()
    art = build_artifact(list(prior), promote_ready=False, updates_applied=1)
    cross = sync_artifacts(
        art,
        art,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="session",
        sync_rpc=True,
        workspace_session=True,
    )
    assert cross["sync_reason"] == "cross_tenant_refused"


def test_human_unlock_continuity_3520() -> None:
    unlock = human_unlock_continuity_3520()
    assert unlock["authorized"] is True
    assert unlock["human_unlock_3517"]["authorized"] is True
    assert "SYMBOTREE_WORKSPACE_SESSION" in unlock["pins_authorized"]
    assert "SYMBOTREE_PLASTIC_SYNC_RPC" in unlock["pins_authorized"]
    assert unlock["maturity_invariant"]["content_hash"] == EXPECTED_MATURITY_HASH
    assert unlock["maturity_invariant"]["sha256"] == EXPECTED_MATURITY_SHA256
    assert "#207" in unlock["ticket_refs"]
    assert "#208" in unlock["ticket_refs"]


def test_3520_markers_and_maturity_bytes() -> None:
    root = _root()
    markers = inspect_3520_markers(root)
    assert markers["module_present"]
    assert markers["stitch_ticket_in_rs"]
    assert markers["session_fs_rpc_transport"]
    assert markers["e4_fs_stitch_proven_const"]
    assert markers["world_correlates_stitch"]
    assert markers["path_resolver_consumed"]
    assert markers["edge_test_3520"]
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
    assert "COGARCH-3520" in tickets
    ev = build_evidence(root)
    assert ev["ticket"] == TICKET
    assert ev["expected_maturity_content_hash"] == EXPECTED_MATURITY_HASH
    assert ev["mcp_tools_new"] == 0
    assert ev["l5_auto_merge"] is False
    assert "human_unlock_continuity_3520" in ev
    assert "qa_matrix_cases" in ev
    assert ev["catalog"]["COGARCH-3520"] == "implemented"
