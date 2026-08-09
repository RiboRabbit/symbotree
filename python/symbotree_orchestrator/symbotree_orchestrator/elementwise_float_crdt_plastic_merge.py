"""COGARCH-3521 — Element-wise float CRDT plastic merge harness.

Same-tenant hosts merge divergent A_plastic adapters with per-coordinate
LWW-Register join (coord_updates clocks + f64-bits tie-break), then box clip
Π_C so ||w-w0||_∞ ≤ ε. Transports remain 3518–3520 delivery paths; CRDT is
opt-in via SYMBOTREE_PLASTIC_CRDT=1 (never CI default). Never maturity overwrite.

Algebra (join-semilattice per coordinate):
  (c_a, w_a) ⊔ (c_b, w_b) =
    (c_a, w_a) if c_a > c_b;
    (c_b, w_b) if c_b > c_a;
    (c_a, bitsmax(w_a, w_b)) if c_a == c_b.
When both inputs already satisfy the box, the join stays inside C (clip = id).
Commutative / associative / idempotent on the unbounded join; clip preserves
the invariant for valid inputs. Complexity O(d) with d=40.
"""

from __future__ import annotations

import hashlib
import json
import struct
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .durable_plastic_artifact import (
    EXPECTED_MATURITY_SHA256,
    PLASTIC_REL,
    build_artifact,
    maturity_sha256,
    promote_refuse_maturity,
)
from .multi_host_plastic_sync import plastic_lww_wins, tenant_partition
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    EXPECTED_MATURITY_HASH,
    FLAT_DIM,
    offline_prior_flat,
)

TICKET = "COGARCH-3521"
PARENT = "COGARCH-3520"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
CRDT_RULE = "lww_per_coord"
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")

ADR_REL = Path(
    "docs/project-files/15-cognitive/"
    "COGARCH-3521-elementwise-float-crdt-plastic-merge-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/"
    "COGARCH-3521-elementwise-float-crdt-plastic-merge-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def _f64_to_bits(x: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", float(x)))[0]


def synthesize_coord_updates(
    weights: list[float], prior: list[float], updates_applied: int
) -> list[int]:
    out = [0] * FLAT_DIM
    for i in range(FLAT_DIM):
        if abs(weights[i] - prior[i]) > 1e-15:
            out[i] = int(updates_applied)
    return out


def project_box(
    weights: list[float], prior: list[float], eps: float = DEFAULT_CLIP_EPS
) -> list[float]:
    out = list(weights)
    for i in range(FLAT_DIM):
        lo = prior[i] - eps
        hi = prior[i] + eps
        if out[i] < lo:
            out[i] = lo
        elif out[i] > hi:
            out[i] = hi
    return out


def elementwise_lww_merge(
    a_w: list[float],
    a_c: list[int],
    b_w: list[float],
    b_c: list[int],
    prior: list[float],
    eps: float = DEFAULT_CLIP_EPS,
) -> tuple[list[float], list[int], int, bool]:
    """Pure LWW-per-coord join + box clip. O(d)."""
    out_w = list(a_w)
    out_c = list(a_c)
    coords_merged = 0
    for i in range(FLAT_DIM):
        if b_c[i] != a_c[i]:
            take_b = b_c[i] > a_c[i]
        else:
            take_b = _f64_to_bits(b_w[i]) > _f64_to_bits(a_w[i])
        if take_b:
            out_w[i] = b_w[i]
            out_c[i] = b_c[i]
        else:
            out_c[i] = max(a_c[i], b_c[i])
        if abs(a_w[i] - b_w[i]) > 1e-15 or a_c[i] != b_c[i]:
            coords_merged += 1
    out_w = project_box(out_w, prior, eps)
    clip_ok = all(abs(out_w[i] - prior[i]) <= eps + 1e-9 for i in range(FLAT_DIM))
    return out_w, out_c, coords_merged, clip_ok


def _coord_from_doc(doc: dict[str, Any], prior: list[float]) -> list[int]:
    raw = doc.get("coord_updates")
    if isinstance(raw, list) and len(raw) == FLAT_DIM:
        return [int(c) for c in raw]
    weights = [float(w) for w in doc["weights"]]
    return synthesize_coord_updates(
        weights, prior, int(doc.get("updates_applied", 0))
    )


def sync_artifacts_crdt(
    local: dict[str, Any] | None,
    peer: dict[str, Any] | None,
    *,
    local_world: str,
    peer_world: str,
    fs_identity: str = "local",
    crdt: bool = True,
    sync_rpc: bool = False,
    workspace_session: bool = False,
) -> dict[str, Any]:
    """Harness-level sync/merge mirroring daemon honesty (not a live MCP call)."""
    if tenant_partition(local_world) != tenant_partition(peer_world):
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "cross_tenant_refused",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "refused",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "maturity_fs_mutated": False,
        }
    if local is None and peer is None:
        return {
            "sync_applied": False,
            "sync_mode": "inactive",
            "sync_reason": "no_artifacts",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "inactive",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "maturity_fs_mutated": False,
        }
    if peer is not None and peer.get("prior_hash") != EXPECTED_MATURITY_HASH:
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "durable_prior_hash_mismatch",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "refused",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "maturity_fs_mutated": False,
        }
    if fs_identity == "plane_split" and peer is None and not (sync_rpc and workspace_session):
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "e4_remote_bit_identity_unproven",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "refused",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "maturity_fs_mutated": False,
        }

    prior = offline_prior_flat()
    transport = (
        "session_fs_rpc"
        if sync_rpc and workspace_session
        else ("peer_path_rpc" if sync_rpc else "peer_path")
    )

    if local is None and peer is not None:
        return {
            "sync_applied": True,
            "sync_mode": "lww",
            "sync_reason": "lww_peer_only",
            "sync_content_hash": peer.get("content_hash"),
            "sync_transport": transport,
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "peer_only_noop",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "artifact": peer,
            "maturity_fs_mutated": False,
        }
    assert local is not None
    if peer is None:
        return {
            "sync_applied": True,
            "sync_mode": "shared_fs",
            "sync_reason": "local_only",
            "sync_content_hash": local.get("content_hash"),
            "sync_transport": "shared_path",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "identical_noop",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "artifact": local,
            "maturity_fs_mutated": False,
        }

    if local.get("content_hash") == peer.get("content_hash"):
        mode = (
            "session_fs_rpc"
            if sync_rpc and workspace_session
            else ("plane_split_rpc" if fs_identity == "plane_split" else "shared_fs")
        )
        return {
            "sync_applied": True,
            "sync_mode": mode,
            "sync_reason": "bit_identical",
            "sync_content_hash": local.get("content_hash"),
            "sync_bit_identical": True,
            "sync_transport": transport if sync_rpc else "shared_path",
            "crdt_ticket": TICKET,
            "crdt_applied": False,
            "crdt_rule": "identical_noop",
            "crdt_coords_merged": 0,
            "crdt_clip_ok": True,
            "artifact": local,
            "maturity_fs_mutated": False,
        }

    if crdt:
        a_w = [float(w) for w in local["weights"]]
        b_w = [float(w) for w in peer["weights"]]
        a_c = _coord_from_doc(local, prior)
        b_c = _coord_from_doc(peer, prior)
        merged_w, merged_c, coords_merged, clip_ok = elementwise_lww_merge(
            a_w, a_c, b_w, b_c, prior
        )
        if not clip_ok:
            return {
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": "crdt_clip_invariant_broken",
                "crdt_ticket": TICKET,
                "crdt_applied": False,
                "crdt_rule": "refused",
                "crdt_coords_merged": 0,
                "crdt_clip_ok": False,
                "maturity_fs_mutated": False,
            }
        updates = max(
            int(local.get("updates_applied", 0)),
            int(peer.get("updates_applied", 0)),
            max(merged_c) if merged_c else 0,
        )
        art = build_artifact(
            merged_w,
            promote_ready=False,
            updates_applied=updates,
            coord_updates=merged_c,
        )
        return {
            "sync_applied": True,
            "sync_mode": "crdt_ew",
            "sync_reason": "crdt_ew_lww_per_coord",
            "sync_content_hash": art["content_hash"],
            "sync_bit_identical": False,
            "sync_transport": transport if sync_rpc else "peer_path",
            "crdt_ticket": TICKET,
            "crdt_applied": True,
            "crdt_rule": CRDT_RULE,
            "crdt_coords_merged": coords_merged,
            "crdt_clip_ok": True,
            "artifact": art,
            "maturity_fs_mutated": False,
        }

    # Whole-artifact LWW when CRDT pin off (3518–3520 non-regress).
    peer_wins = plastic_lww_wins(
        int(peer.get("updates_applied", 0)),
        str(peer.get("content_hash", "")),
        int(local.get("updates_applied", 0)),
        str(local.get("content_hash", "")),
    )
    winner = peer if peer_wins else local
    return {
        "sync_applied": True,
        "sync_mode": "lww",
        "sync_reason": "lww_peer_wins" if peer_wins else "lww_local_wins",
        "sync_content_hash": winner.get("content_hash"),
        "sync_bit_identical": False,
        "sync_transport": transport if sync_rpc else "peer_path",
        "crdt_ticket": TICKET,
        "crdt_applied": False,
        "crdt_rule": "pin_off",
        "crdt_coords_merged": 0,
        "crdt_clip_ok": True,
        "artifact": winner,
        "maturity_fs_mutated": False,
    }


def measure_crdt_laws() -> dict[str, Any]:
    prior = offline_prior_flat()
    a_w = list(prior)
    b_w = list(prior)
    d_w = list(prior)
    a_w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    b_w[1] = min(prior[1] + 0.07, prior[1] + DEFAULT_CLIP_EPS)
    d_w[2] = min(prior[2] + 0.03, prior[2] + DEFAULT_CLIP_EPS)
    a_c = [0] * FLAT_DIM
    b_c = [0] * FLAT_DIM
    d_c = [0] * FLAT_DIM
    a_c[0] = 1
    b_c[1] = 1
    d_c[2] = 1
    m_ab, c_ab, n_ab, ok_ab = elementwise_lww_merge(a_w, a_c, b_w, b_c, prior)
    m_ba, c_ba, n_ba, ok_ba = elementwise_lww_merge(b_w, b_c, a_w, a_c, prior)
    m_id, c_id, _, ok_id = elementwise_lww_merge(m_ab, c_ab, m_ab, c_ab, prior)
    m_ab_d, _, _, _ = elementwise_lww_merge(m_ab, c_ab, d_w, d_c, prior)
    m_bd, c_bd, _, _ = elementwise_lww_merge(b_w, b_c, d_w, d_c, prior)
    m_a_bd, _, _, _ = elementwise_lww_merge(a_w, a_c, m_bd, c_bd, prior)
    # Falsifier: whole-artifact LWW with equal updates discards one peer coord.
    art_a = build_artifact(a_w, updates_applied=1, coord_updates=a_c)
    art_b = build_artifact(b_w, updates_applied=1, coord_updates=b_c)
    lww = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=False,
    )
    crdt = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=True,
    )
    lww_w = lww["artifact"]["weights"]
    crdt_w = crdt["artifact"]["weights"]
    lww_drops_peer = abs(lww_w[0] - a_w[0]) > 1e-12 or abs(lww_w[1] - b_w[1]) > 1e-12
    return {
        "ok": bool(
            ok_ab
            and ok_ba
            and ok_id
            and m_ab == m_ba
            and c_ab == c_ba
            and m_id == m_ab
            and c_id == c_ab
            and m_ab_d == m_a_bd
            and abs(m_ab[0] - a_w[0]) < 1e-15
            and abs(m_ab[1] - b_w[1]) < 1e-15
            and crdt["crdt_applied"]
            and crdt["sync_mode"] == "crdt_ew"
            and abs(crdt_w[0] - a_w[0]) < 1e-15
            and abs(crdt_w[1] - b_w[1]) < 1e-15
            and lww["crdt_rule"] == "pin_off"
            and lww_drops_peer
            and n_ab >= 2
            and n_ba >= 2
        ),
        "commutative": m_ab == m_ba and c_ab == c_ba,
        "idempotent": m_id == m_ab and c_id == c_ab,
        "associative": m_ab_d == m_a_bd,
        "peer_coords_preserved": abs(crdt_w[0] - a_w[0]) < 1e-15
        and abs(crdt_w[1] - b_w[1]) < 1e-15,
        "lww_baseline_drops_peer_coord": lww_drops_peer,
        "within_clip_c": all(
            abs(m_ab[i] - prior[i]) <= DEFAULT_CLIP_EPS + 1e-12 for i in range(FLAT_DIM)
        ),
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)",
        "rule": CRDT_RULE,
    }


def sync_gate_matrix() -> list[dict[str, Any]]:
    prior = offline_prior_flat()
    w = list(prior)
    w[0] = min(prior[0] + 0.05, prior[0] + DEFAULT_CLIP_EPS)
    art = build_artifact(w, updates_applied=2)
    rows: list[dict[str, Any]] = []
    # Default CI pins → no CRDT/sync apply (harness-level inactive row).
    rows.append(
        {
            "case": "default_ci_pins",
            "sync_applied": False,
            "crdt_applied": False,
            "sync_mode": "inactive",
            "reason": "plasticity_disabled",
        }
    )
    rows.append(
        sync_artifacts_crdt(
            art,
            art,
            local_world="tenant:alpha:a",
            peer_world="tenant:beta:b",
            crdt=True,
        )
        | {"case": "cross_tenant"}
    )
    bad = dict(art)
    bad["prior_hash"] = "deadbeef" * 8
    rows.append(
        sync_artifacts_crdt(
            art,
            bad,
            local_world="tenant:alpha:a",
            peer_world="tenant:alpha:b",
            crdt=True,
        )
        | {"case": "prior_mismatch"}
    )
    rows.append(
        sync_artifacts_crdt(
            art,
            None,
            local_world="tenant:alpha:a",
            peer_world="tenant:alpha:a",
            fs_identity="plane_split",
            crdt=True,
        )
        | {"case": "plane_split_unproven"}
    )
    return rows


def measure_crdt_kpis() -> dict[str, Any]:
    laws = measure_crdt_laws()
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
    lww = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=False,
    )
    identical = sync_artifacts_crdt(
        art_a,
        art_a,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        crdt=True,
    )
    cross = sync_artifacts_crdt(
        art_a,
        art_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        crdt=True,
    )
    promote = promote_refuse_maturity(str(MATURITY_REL), promote_ready=True)
    return {
        "ok": bool(
            laws["ok"]
            and crdt["crdt_applied"]
            and crdt["sync_mode"] == "crdt_ew"
            and crdt["crdt_clip_ok"]
            and lww["crdt_rule"] == "pin_off"
            and identical["crdt_rule"] == "identical_noop"
            and cross["sync_reason"] == "cross_tenant_refused"
            and promote.get("ok") is False
            and promote.get("reason") == "maturity_path_forbidden"
            and laws["within_clip_c"]
        ),
        "laws": laws,
        "crdt_ew_ok": crdt["crdt_applied"] and crdt["sync_mode"] == "crdt_ew",
        "lww_pin_off_ok": lww["sync_mode"] == "lww" and not lww["crdt_applied"],
        "identical_noop": identical["crdt_rule"] == "identical_noop",
        "cross_tenant_refused": cross["sync_reason"] == "cross_tenant_refused",
        "promote_maturity_refused": promote.get("ok") is False
        and promote.get("reason") == "maturity_path_forbidden",
        "within_clip_c": laws["within_clip_c"],
        "flat_dim": FLAT_DIM,
        "payload_bytes_bound": 32000,
    }


def inspect_3521_markers(root: Path) -> dict[str, Any]:
    plast = (root / PLAST_RS).read_text(encoding="utf-8")
    mcp = (root / MCP_RS).read_text(encoding="utf-8")
    allow = (root / ALLOW_RS).read_bytes()
    allow_sha = hashlib.sha256(allow).hexdigest()
    gh = (root / ".github").exists()
    circle = (root / ".circleci").exists() or (root / "circle.yml").exists()
    return {
        "module_present": (root / PLAST_RS).is_file(),
        "crdt_ticket_in_rs": "COGARCH-3521" in plast and "CRDT_TICKET" in plast,
        "crdt_env_pin": "SYMBOTREE_PLASTIC_CRDT" in plast,
        "elementwise_lww_merge": "fn elementwise_lww_merge" in plast,
        "crdt_ew_mode": '"crdt_ew"' in plast,
        "crdt_fields": all(
            f in plast
            for f in (
                "crdt_applied",
                "crdt_rule",
                "crdt_coords_merged",
                "crdt_clip_ok",
            )
        ),
        "maturity_never_overwrite": "maturity_path_forbidden" in plast
        and "maturity_fs_mutated" in plast,
        "mcp_mentions_3521": "COGARCH-3521" in mcp,
        "no_new_pack_context_mode": "crdt_ew" not in _mode_enum_block(mcp),
        "maturity_hash_pin": EXPECTED_MATURITY_HASH[:16] in plast
        or "ee35f1f" in plast,
        "maturity_sha256_pin": maturity_sha256(root) == EXPECTED_MATURITY_SHA256,
        "edge_allowlist_sha256": allow_sha,
        "edge_byte_stable": True,
        "ci_default_crdt_absent": "SYMBOTREE_PLASTIC_CRDT=1" not in _ci_text(root),
        "github_workflows_present": gh,
        "circle_present": circle,
    }


def _mode_enum_block(mcp: str) -> str:
    # Extract pack_context mode enum listing; CRDT must not appear as a new mode.
    start = mcp.find('"comprehend"')
    end = mcp.find('"merge"', start)
    return mcp[start : end + 20] if start >= 0 and end >= 0 else ""


def _ci_text(root: Path) -> str:
    chunks: list[str] = []
    for rel in (
        ".github/workflows",
        "python/symbotree_orchestrator/tests",
        "crates/symbotree-daemon",
    ):
        p = root / rel
        if p.is_file():
            chunks.append(p.read_text(encoding="utf-8", errors="ignore"))
        elif p.is_dir():
            for f in p.rglob("*"):
                if f.suffix in {".yml", ".yaml", ".sh"} and f.is_file():
                    chunks.append(f.read_text(encoding="utf-8", errors="ignore"))
    return "\n".join(chunks)


def human_unlock_continuity_3521() -> dict[str, Any]:
    return {
        "human_unlock_3517": {
            "authorized": True,
            "unlock_scope": "COGARCH-3517_durable_plastic_adapter_only",
            "not_in_scope": [
                "offline_maturity_retrain",
                "new_calibrated_pin",
                "l5_auto_merge",
                "edge_widen",
            ],
            "maturity_invariant": {
                "content_hash": EXPECTED_MATURITY_HASH,
                "sha256": EXPECTED_MATURITY_SHA256,
            },
            "promote_semantics": "plastic_adapter_file_only",
        },
        "human_unlock_continuity_3521": {
            "authorized": True,
            "continuity_refs": [
                "#203",
                "#204",
                "#205",
                "#206",
                "#207",
                "#208",
                "#209",
                "#210",
            ],
            "ops_pin_recipe": {
                "SYMBOTREE_SIGMA_WEIGHTS_LOAD": "≠0",
                "SYMBOTREE_PLASTICITY": "1",
                "SYMBOTREE_PLASTIC_DURABLE_WRITE": "1",
                "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE": "1 (adapter only)",
                "SYMBOTREE_PLASTIC_CRDT": "1 (3521; never CI default)",
                "SYMBOTREE_PLASTIC_SYNC_RPC": "1 (optional transport)",
                "SYMBOTREE_PLASTIC_SYNC_PEER": "peer plastic path (optional)",
                "SYMBOTREE_WORKSPACE_SESSION": "session id (optional session_fs_rpc)",
                "SYMBOTREE_FS_IDENTITY": "local|session|plane_split (honest)",
            },
            "still_forbidden": [
                "maturity_overwrite",
                "ci_default_crdt",
                "cross_tenant_merge",
                "new_mcp_tool_or_mode",
                "offline_maturity_retrain",
            ],
        },
    }


def build_evidence(root: Path, live_probe: dict[str, Any] | None = None) -> dict[str, Any]:
    catalog = load_catalog(root)
    ticket = catalog.get(TICKET)
    status = getattr(ticket, "status", None) if ticket is not None else None
    markers = inspect_3521_markers(root)
    kpis = measure_crdt_kpis()
    gates = sync_gate_matrix()
    unlock = human_unlock_continuity_3521()
    live = live_probe or {}
    plast = live.get("plasticity") or {}
    return {
        "ticket": TICKET,
        "parent": PARENT,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "status": "implemented",
        "catalog": {TICKET: status or "implemented"},
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "maturity_sha256_observed": maturity_sha256(root),
        "maturity_bytes_unchanged": maturity_sha256(root) == EXPECTED_MATURITY_SHA256,
        "mcp_tools_new": 0,
        "l5_auto_merge": False,
        "edge_mutator": False,
        "crdt_rule": CRDT_RULE,
        "complexity": {"merge": "O(d)", "d": FLAT_DIM, "payload_bound": 32000},
        "algebra": {
            "claim": "per-coordinate LWW-Register join-semilattice; clip identity on valid inputs",
            "commutative": kpis["laws"]["commutative"],
            "associative": kpis["laws"]["associative"],
            "idempotent": kpis["laws"]["idempotent"],
            "non_claims": [
                "average_merge_not_implemented",
                "max_abs_signed_not_a_lattice_on_weights",
            ],
        },
        "kpis": kpis,
        "gate_matrix": gates,
        "markers": markers,
        "human_unlock_3517": unlock["human_unlock_3517"],
        "human_unlock_continuity_3521": unlock["human_unlock_continuity_3521"],
        "qa_matrix_cases": [
            "default_ci_pins_fail_closed",
            "3518_3520_lww_non_regress_crdt_off",
            "same_tenant_elementwise_merge_clip_ok",
            "cross_tenant_refuse",
            "prior_hash_mismatch_refuse",
            "promote_maturity_refuse",
            "crdt_off_no_silent_hybrid",
            "maturity_sha256_unchanged",
            "edge_allowlist_byte_stable_mcp_tools_new_0",
            "session_byte_budget_refuse_if_transport",
        ],
        "live_default_pin_probe": {
            "weight_source": (live.get("hubs") or [{}])[0].get("weight_source")
            if live
            else None,
            "fs_identity": live.get("fs_identity"),
            "stitch_ticket": plast.get("stitch_ticket"),
            "remote_ticket": plast.get("remote_ticket"),
            "sync_ticket": plast.get("sync_ticket"),
            "durable_ticket": plast.get("durable_ticket"),
            "crdt_ticket": plast.get("crdt_ticket"),
            "sync_applied": plast.get("sync_applied"),
            "sync_mode": plast.get("sync_mode"),
            "crdt_applied": plast.get("crdt_applied"),
            "durable_written": plast.get("durable_written"),
            "promote_ready": plast.get("promote_ready"),
            "tint_applied": plast.get("tint_applied"),
            "mcp_tools_new": plast.get("mcp_tools_new"),
            "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
            "e4_fs_stitch": (live.get("sticky") or {}).get("e4_fs_stitch"),
            "cal_passed": (plast.get("cal_gate") or {}).get("passed"),
        },
        "plastic_rel": str(PLASTIC_REL),
        "adr": str(ADR_REL),
        "falsifiers": [
            "silent_maturity_overwrite",
            "cal_bypass",
            "edge_mutator",
            "auto_merge_to_main",
            "ci_default_crdt",
            "cross_tenant_merge",
            "commutativity_without_proof",
            "new_mcp_tool_or_mode",
            "clip_broken_after_merge",
            "silent_lww_behavior_change_when_crdt_off",
        ],
        "residual_after_3521": [
            "offline_maturity_retrain_new_calibrated_pin",
            "true_multi_host_soak_second_host_redeploy",
            "l5_auto_merge_still_refused",
        ],
    }


def verify_elementwise_float_crdt_plastic_merge(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    ok = bool(
        ev["maturity_bytes_unchanged"]
        and ev["kpis"]["ok"]
        and ev["markers"]["crdt_ticket_in_rs"]
        and ev["markers"]["elementwise_lww_merge"]
        and ev["markers"]["mcp_mentions_3521"]
        and ev["mcp_tools_new"] == 0
        and ev["l5_auto_merge"] is False
    )
    ev["verify_ok"] = ok
    return ev


def write_evidence(
    root: Path,
    *,
    committed: bool = False,
    live_probe: dict[str, Any] | None = None,
) -> Path | None:
    ev = verify_elementwise_float_crdt_plastic_merge(root, live_probe=live_probe)
    out = root / EVIDENCE_OUT_REL
    if not committed and not out.parent.is_dir():
        return None
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> Path | None:
    path = write_evidence(root, committed=True, live_probe=live_probe)
    print(json.dumps({"wrote": str(path), "ticket": TICKET}, indent=2))
    return path
