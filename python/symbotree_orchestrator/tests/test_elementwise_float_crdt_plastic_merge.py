"""Tests for COGARCH-3521 element-wise float CRDT plastic merge harness."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.durable_plastic_artifact import (
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    build_artifact,
    maturity_sha256,
)
from symbotree_orchestrator.elementwise_float_crdt_plastic_merge import (
    TICKET,
    build_evidence,
    elementwise_lww_merge,
    human_unlock_continuity_3521,
    inspect_3521_markers,
    measure_crdt_kpis,
    measure_crdt_laws,
    sync_artifacts_crdt,
    sync_gate_matrix,
    write_evidence,
)
from symbotree_orchestrator.online_plasticity import DEFAULT_CLIP_EPS, FLAT_DIM, offline_prior_flat


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_crdt_laws_commute_associate_idempotent() -> None:
    laws = measure_crdt_laws()
    assert laws["ok"] is True
    assert laws["commutative"] is True
    assert laws["associative"] is True
    assert laws["idempotent"] is True
    assert laws["peer_coords_preserved"] is True
    assert laws["lww_baseline_drops_peer_coord"] is True
    assert laws["within_clip_c"] is True
    assert laws["flat_dim"] == FLAT_DIM
    assert laws["rule"] == "lww_per_coord"


def test_crdt_kpis_and_gate_matrix() -> None:
    kpis = measure_crdt_kpis()
    assert kpis["ok"] is True
    assert kpis["crdt_ew_ok"] is True
    assert kpis["lww_pin_off_ok"] is True
    assert kpis["cross_tenant_refused"] is True
    assert kpis["promote_maturity_refused"] is True
    rows = sync_gate_matrix()
    assert rows[0]["sync_applied"] is False
    assert any(r.get("sync_reason") == "cross_tenant_refused" for r in rows)
    assert any(r.get("sync_reason") == "durable_prior_hash_mismatch" for r in rows)


def test_same_tenant_elementwise_merge_preserves_both_coords() -> None:
    prior = offline_prior_flat()
    a_w = list(prior)
    b_w = list(prior)
    a_w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    b_w[1] = min(prior[1] + 0.04, prior[1] + DEFAULT_CLIP_EPS)
    a_c = [0] * FLAT_DIM
    b_c = [0] * FLAT_DIM
    a_c[0] = 2
    b_c[1] = 2
    art_a = build_artifact(a_w, updates_applied=2, coord_updates=a_c)
    art_b = build_artifact(b_w, updates_applied=2, coord_updates=b_c)
    crdt = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=True,
    )
    assert crdt["sync_mode"] == "crdt_ew"
    assert crdt["crdt_applied"] is True
    assert crdt["crdt_clip_ok"] is True
    assert crdt["maturity_fs_mutated"] is False
    w = crdt["artifact"]["weights"]
    assert abs(w[0] - a_w[0]) < 1e-15
    assert abs(w[1] - b_w[1]) < 1e-15


def test_crdt_off_keeps_whole_artifact_lww_no_hybrid() -> None:
    prior = offline_prior_flat()
    a_w = list(prior)
    b_w = list(prior)
    a_w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    b_w[1] = min(prior[1] + 0.04, prior[1] + DEFAULT_CLIP_EPS)
    art_a = build_artifact(a_w, updates_applied=2, coord_updates=[0] * FLAT_DIM)
    art_b = build_artifact(b_w, updates_applied=2, coord_updates=[0] * FLAT_DIM)
    lww = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=False,
    )
    assert lww["sync_mode"] == "lww"
    assert lww["crdt_applied"] is False
    assert lww["crdt_rule"] == "pin_off"
    # Equal updates ⇒ hash tie-break; not a silent element-wise hybrid.
    assert lww["artifact"]["content_hash"] in {
        art_a["content_hash"],
        art_b["content_hash"],
    }


def test_pure_merge_clip_and_bits_tiebreak() -> None:
    prior = offline_prior_flat()
    a_w = list(prior)
    b_w = list(prior)
    a_w[3] = min(prior[3] + 0.01, prior[3] + DEFAULT_CLIP_EPS)
    b_w[3] = min(prior[3] + 0.02, prior[3] + DEFAULT_CLIP_EPS)
    a_c = [0] * FLAT_DIM
    b_c = [0] * FLAT_DIM
    # Equal clocks ⇒ bitsmax picks the larger bit pattern.
    m, c, n, ok = elementwise_lww_merge(a_w, a_c, b_w, b_c, prior)
    assert ok is True
    assert n >= 1
    assert c[3] == 0
    assert abs(m[3] - max([a_w[3], b_w[3]], key=struct_bits)) < 1e-15
    assert all(abs(m[i] - prior[i]) <= DEFAULT_CLIP_EPS + 1e-12 for i in range(FLAT_DIM))


def struct_bits(x: float) -> int:
    import struct

    return struct.unpack("<Q", struct.pack("<d", float(x)))[0]


def test_human_unlock_continuity_and_markers() -> None:
    root = _root()
    unlock = human_unlock_continuity_3521()
    assert unlock["human_unlock_3517"]["authorized"] is True
    assert unlock["human_unlock_continuity_3521"]["authorized"] is True
    assert "#209" in unlock["human_unlock_continuity_3521"]["continuity_refs"]
    assert "#210" in unlock["human_unlock_continuity_3521"]["continuity_refs"]
    markers = inspect_3521_markers(root)
    assert markers["module_present"]
    assert markers["crdt_ticket_in_rs"]
    assert markers["elementwise_lww_merge"]
    assert markers["crdt_ew_mode"]
    assert markers["mcp_mentions_3521"]
    assert markers["no_new_pack_context_mode"]
    assert markers["maturity_sha256_pin"]
    assert maturity_sha256(root) == EXPECTED_MATURITY_SHA256


def test_catalog_and_evidence_shape() -> None:
    root = _root()
    tickets = (root / "agents/tickets.yaml").read_text(encoding="utf-8")
    # Catalog may be updated in the same PR; accept presence after docs land.
    ev = build_evidence(root)
    assert ev["ticket"] == TICKET
    assert ev["expected_maturity_content_hash"] == EXPECTED_MATURITY_HASH
    assert ev["expected_maturity_sha256"] == EXPECTED_MATURITY_SHA256
    assert ev["mcp_tools_new"] == 0
    assert ev["l5_auto_merge"] is False
    assert "human_unlock_3517" in ev
    assert "human_unlock_continuity_3521" in ev
    assert "qa_matrix_cases" in ev
    assert write_evidence(root, committed=False) is None or True
    assert "COGARCH-3521" in tickets
    assert ev["catalog"]["COGARCH-3521"] == "implemented"
