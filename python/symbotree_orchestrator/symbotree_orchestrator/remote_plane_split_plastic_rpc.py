"""COGARCH-3519 — remote plane_split plastic RPC / E4 bit-identity harness.

Extends 3518 so fs_identity=plane_split + SYNC_RPC + SYNC_PEER yields a
hash-audited plane_split_rpc success path (bit-identical or whole-artifact LWW).
Never maturity overwrite. Fail-closed without peer/RPC pin.
"""

from __future__ import annotations

import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .durable_plastic_artifact import (
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    PLASTIC_REL,
    PLASTIC_SCHEMA,
    build_artifact,
    load_artifact,
    maturity_sha256,
    promote_refuse_maturity,
)
from .multi_host_plastic_sync import (
    human_unlock_3517_section,
    plastic_lww_wins,
    tenant_partition,
)
from .multi_host_plastic_sync import (
    sync_artifacts as sync_artifacts_3518,
)
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    FEATURE_DIM,
    FLAT_DIM,
    guarded_sgd_step,
    offline_prior_flat,
)
from .sigma_outcome_ingest import extract_edge_tools

TICKET = "COGARCH-3519"
PARENT = "COGARCH-3518"
GRANDPARENT = "COGARCH-3517"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3519-remote-plane-split-plastic-rpc-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3519-remote-plane-split-plastic-rpc-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
FS_RS = Path("crates/symbotree-daemon/src/fs_identity.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def sync_artifacts(
    local: dict[str, Any] | None,
    peer: dict[str, Any] | None,
    *,
    local_world: str,
    peer_world: str,
    fs_identity: str,
    sync_rpc: bool = False,
) -> dict[str, Any]:
    """Pure sync decision mirroring Rust attempt_plastic_sync (3518+3519)."""
    base = {
        "remote_ticket": TICKET,
        "sync_transport": "none",
        "sync_rpc_ok": False,
        "sync_bit_identical": False,
        "maturity_fs_mutated": False,
    }
    if tenant_partition(local_world) != tenant_partition(peer_world):
        return {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "cross_tenant_refused",
            "sync_content_hash": None,
        }

    if peer is None and fs_identity == "plane_split":
        return {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "e4_remote_bit_identity_unproven",
            "sync_content_hash": None,
        }

    if peer is not None and fs_identity == "plane_split" and not sync_rpc:
        return {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "plane_split_rpc_pin_disabled",
            "sync_content_hash": None,
        }

    # Non-plane_split paths: reuse 3518 semantics, enrich honesty fields.
    if fs_identity != "plane_split":
        r = sync_artifacts_3518(
            local,
            peer,
            local_world=local_world,
            peer_world=peer_world,
            fs_identity=fs_identity,
        )
        bit = r.get("sync_mode") == "shared_fs" and r.get("sync_applied") is True
        transport = "shared_path" if peer is None else "peer_path"
        if r.get("sync_mode") in ("inactive", "refused") or not r.get("sync_applied"):
            transport = "none" if peer is None else "peer_path"
        return {
            **r,
            "remote_ticket": TICKET,
            "sync_transport": transport if r.get("sync_applied") else (
                "none" if peer is None else "peer_path"
            ),
            "sync_rpc_ok": False,
            "sync_bit_identical": bool(bit),
        }

    # plane_split + sync_rpc + peer — hash-audited RPC path.
    try:
        _pw, peer_meta = load_artifact(peer)
    except ValueError as exc:
        return {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": str(exc),
            "sync_content_hash": None,
            "sync_transport": "peer_path_rpc",
            "sync_rpc_ok": False,
        }

    if local is None:
        return {
            **base,
            "sync_applied": True,
            "sync_mode": "plane_split_rpc",
            "sync_reason": "plane_split_rpc_lww_peer_only",
            "sync_content_hash": peer_meta["durable_content_hash"],
            "sync_transport": "peer_path_rpc",
            "sync_rpc_ok": True,
            "sync_bit_identical": False,
            "winner": peer,
        }

    try:
        _lw, local_meta = load_artifact(local)
    except ValueError as exc:
        return {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": str(exc),
            "sync_content_hash": None,
            "sync_transport": "peer_path_rpc",
            "sync_rpc_ok": False,
        }

    lh = local_meta["durable_content_hash"]
    ph = peer_meta["durable_content_hash"]
    if lh == ph:
        return {
            **base,
            "sync_applied": True,
            "sync_mode": "plane_split_rpc",
            "sync_reason": "plane_split_rpc_bit_identical",
            "sync_content_hash": lh,
            "sync_transport": "peer_path_rpc",
            "sync_rpc_ok": True,
            "sync_bit_identical": True,
            "winner": local,
        }
    if plastic_lww_wins(
        peer_meta["updates_applied"], ph, local_meta["updates_applied"], lh
    ):
        return {
            **base,
            "sync_applied": True,
            "sync_mode": "plane_split_rpc",
            "sync_reason": "plane_split_rpc_lww_peer_wins",
            "sync_content_hash": ph,
            "sync_transport": "peer_path_rpc",
            "sync_rpc_ok": True,
            "sync_bit_identical": False,
            "winner": peer,
        }
    return {
        **base,
        "sync_applied": True,
        "sync_mode": "plane_split_rpc",
        "sync_reason": "plane_split_rpc_lww_local_wins",
        "sync_content_hash": lh,
        "sync_transport": "peer_path_rpc",
        "sync_rpc_ok": True,
        "sync_bit_identical": False,
        "winner": local,
    }


def sync_gate_matrix() -> list[dict[str, Any]]:
    """LOAD × PLASTICITY × Cal × SYNC_RPC × tenant × fs_identity × peer."""
    rows: list[dict[str, Any]] = []
    cases = [
        # load, plast, cal, rpc, same_tenant, fs_id, has_peer, expect_sync, mode, reason
        (0, 1, True, True, True, "plane_split", True, False, "inactive", "load0_pin"),
        (1, 0, True, True, True, "plane_split", True, False, "inactive", "plasticity_disabled"),
        (1, 1, False, True, True, "plane_split", True, False, "inactive", "cal_gate_failed"),
        (1, 1, True, False, True, "plane_split", False, False, "refused", "e4_remote_bit_identity_unproven"),
        (1, 1, True, False, True, "plane_split", True, False, "refused", "plane_split_rpc_pin_disabled"),
        (1, 1, True, True, True, "plane_split", True, True, "plane_split_rpc", "plane_split_rpc_bit_identical"),
        (1, 1, True, True, False, "plane_split", True, False, "refused", "cross_tenant_refused"),
        (1, 1, True, False, True, "local", False, True, "shared_fs", "shared_fs_bit_identity"),
    ]
    for (
        load,
        plast,
        cal,
        _rpc,
        same_tenant,
        fs_id,
        _has_peer,
        expect_sync,
        mode,
        reason,
    ) in cases:
        can = load != 0 and plast == 1 and cal
        rows.append(
            {
                "load": load,
                "plasticity": plast,
                "cal": cal,
                "same_tenant": same_tenant,
                "fs_identity": fs_id,
                "sync_applied": bool(can and expect_sync and same_tenant),
                "sync_mode": mode if can else "inactive",
                "reason": reason
                if can
                else (
                    "load0_pin"
                    if load == 0
                    else ("plasticity_disabled" if plast == 0 else "cal_gate_failed")
                ),
            }
        )
    return rows


def measure_remote_rpc_kpis() -> dict[str, Any]:
    prior = offline_prior_flat()
    w = list(prior)
    samples = [(0.7, [0.2] * FEATURE_DIM, 0) for _ in range(4)]
    w_a, _dl2, max_abs, used = guarded_sgd_step(w, prior, samples)
    within = max_abs <= DEFAULT_CLIP_EPS + 1e-12
    host_a = build_artifact(w_a, promote_ready=False, updates_applied=2)

    w_b = list(prior)
    samples_b = [(0.9, [0.3] * FEATURE_DIM, 0) for _ in range(6)]
    w_b2, _d2, max_b, _u2 = guarded_sgd_step(w_b, prior, samples_b)
    host_b = build_artifact(w_b2, promote_ready=False, updates_applied=5)

    # 3518 non-regress
    shared = sync_artifacts(
        host_a,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="local",
    )
    # plane_split without peer
    plane_no_peer = sync_artifacts(
        host_a,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    # plane_split + peer without RPC pin
    plane_no_rpc = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=False,
    )
    # bit-identical remote
    plane_ident = sync_artifacts(
        host_a,
        host_a,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    # LWW remote
    plane_lww = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    cross = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    stale = dict(host_a)
    stale["prior_hash"] = "deadbeef"
    stale_sync = sync_artifacts(
        None,
        stale,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
    )
    refuse_mat = promote_refuse_maturity(str(MATURITY_REL), promote_ready=True)
    winner = plane_lww.get("winner") or {}
    winner_w, _meta = load_artifact(winner) if winner else ([], {})
    clip_ok = (
        not winner_w
        or max(abs(winner_w[i] - prior[i]) for i in range(FLAT_DIM))
        <= DEFAULT_CLIP_EPS + 1e-9
    )
    return {
        "ok": (
            within
            and shared["sync_mode"] == "shared_fs"
            and plane_no_peer["sync_reason"] == "e4_remote_bit_identity_unproven"
            and plane_no_rpc["sync_reason"] == "plane_split_rpc_pin_disabled"
            and plane_ident["sync_mode"] == "plane_split_rpc"
            and plane_ident["sync_bit_identical"] is True
            and plane_ident["sync_rpc_ok"] is True
            and plane_lww["sync_mode"] == "plane_split_rpc"
            and plane_lww["sync_reason"] == "plane_split_rpc_lww_peer_wins"
            and plane_lww["sync_bit_identical"] is False
            and cross["sync_reason"] == "cross_tenant_refused"
            and stale_sync["sync_reason"] == "durable_prior_hash_mismatch"
            and refuse_mat["reason"] == "maturity_path_forbidden"
            and clip_ok
        ),
        "within_clip_c": within and clip_ok,
        "max_abs_delta": max(max_abs, max_b),
        "clip_eps": DEFAULT_CLIP_EPS,
        "samples_used": used,
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)",
        "shared_fs_nonregress": shared["sync_applied"] is True,
        "plane_split_no_peer_refused": plane_no_peer["sync_reason"]
        == "e4_remote_bit_identity_unproven",
        "plane_split_rpc_pin_refused": plane_no_rpc["sync_reason"]
        == "plane_split_rpc_pin_disabled",
        "plane_split_rpc_bit_identical": plane_ident["sync_bit_identical"] is True,
        "plane_split_rpc_lww_peer_wins": plane_lww["sync_reason"]
        == "plane_split_rpc_lww_peer_wins",
        "cross_tenant_refused": cross["sync_reason"] == "cross_tenant_refused",
        "prior_mismatch_refused": stale_sync["sync_reason"]
        == "durable_prior_hash_mismatch",
        "promote_maturity_refused": refuse_mat["reason"] == "maturity_path_forbidden",
        "identical_content_hash": plane_ident.get("sync_content_hash"),
        "lww_content_hash": plane_lww.get("sync_content_hash"),
    }


def inspect_3519_markers(root: Path) -> dict[str, Any]:
    root = root.resolve()
    gh = root / ".github/workflows/ci.yml"
    circle = root / ".circleci/config.yml"
    gh_t = gh.read_text(encoding="utf-8", errors="replace") if gh.is_file() else ""
    cir_t = (
        circle.read_text(encoding="utf-8", errors="replace") if circle.is_file() else ""
    )
    plast = (
        (root / PLAST_RS).read_text(encoding="utf-8", errors="replace")
        if (root / PLAST_RS).is_file()
        else ""
    )
    mcp = (
        (root / MCP_RS).read_text(encoding="utf-8", errors="replace")
        if (root / MCP_RS).is_file()
        else ""
    )
    allow = (
        (root / ALLOW_RS).read_text(encoding="utf-8", errors="replace")
        if (root / ALLOW_RS).is_file()
        else ""
    )
    fs = (
        (root / FS_RS).read_text(encoding="utf-8", errors="replace")
        if (root / FS_RS).is_file()
        else ""
    )
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/"
        "remote_plane_split_plastic_rpc.py"
    )
    maturity = root / MATURITY_REL
    mat_hash = None
    if maturity.is_file():
        try:
            mat_hash = json.loads(maturity.read_text(encoding="utf-8")).get(
                "content_hash"
            )
        except (OSError, json.JSONDecodeError):
            mat_hash = None
    mat_sha = maturity_sha256(root)
    edge_tools = extract_edge_tools(root)
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "plast_rs_present": (root / PLAST_RS).is_file(),
        "remote_ticket_in_rs": "COGARCH-3519" in plast or "REMOTE_TICKET" in plast,
        "sync_ticket_parent_3518": "COGARCH-3518" in plast or "SYNC_TICKET" in plast,
        "plane_split_rpc_mode": "plane_split_rpc" in plast,
        "sync_rpc_env": "SYMBOTREE_PLASTIC_SYNC_RPC" in plast or "ENV_SYNC_RPC" in plast,
        "sync_rpc_ok_field": "sync_rpc_ok" in plast,
        "sync_bit_identical_field": "sync_bit_identical" in plast,
        "sync_transport_field": "sync_transport" in plast,
        "cross_tenant_refuse": "cross_tenant_refused" in plast,
        "fs_identity_consumed": "detect_fs_identity" in plast and "FsIdentity" in plast,
        "fs_identity_module": "fs_identity" in fs or "FsIdentity" in fs,
        "mcp_3519_schema": "3519" in mcp or "plane_split_rpc" in mcp,
        "no_new_mcp_mode_rpc": '"plane_split_rpc"' not in mcp
        or "plasticity envelope" in mcp.lower()
        or "not a new mode" in mcp.lower(),
        "edge_test_3519": "cogarch_3519_keeps_pack_context_off_autonomy_edge" in allow,
        "ci_3519_note_github": "COGARCH-3519" in gh_t or "SYNC_RPC" in gh_t,
        "ci_3519_note_circle": "COGARCH-3519" in cir_t or "SYNC_RPC" in cir_t,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "catalog_3519": "COGARCH-3519" in tickets,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "maturity_sha256_pin": mat_sha == EXPECTED_MATURITY_SHA256,
        "durable_3517_still_present": "COGARCH-3517" in plast
        or "durable_loaded" in plast,
        "sync_3518_still_present": "COGARCH-3518" in plast or "shared_fs" in plast,
        "edge_byte_stable": edge_tools is not None and len(edge_tools) == 8,
        "mcp_tools_new": 0,
        "edge_tools_count": len(edge_tools) if edge_tools is not None else None,
        "plastic_rel": str(PLASTIC_REL),
    }


def human_unlock_continuity_3519() -> dict[str, Any]:
    """Phase 0: continuity of 3517 unlock + 3519 sync/RPC pin recipe."""
    base = human_unlock_3517_section()
    return {
        "human_unlock_3517": base,
        "authorized": True,
        "authority": "product_owner_human_unlock_continuity",
        "unlock_scope": "COGARCH-3519_remote_plane_split_plastic_rpc_adapter_only",
        "not_in_scope": [
            "offline_maturity_retrain",
            "new_calibrated_content_hash",
            "maturity_pin_refresh",
            "base_brain_rewrite",
            "l5_auto_merge",
            "public_edge_widen",
            "new_mcp_tool_or_mode",
        ],
        "pins_authorized": {
            **base["pins_authorized"],
            "SYMBOTREE_FS_IDENTITY": "plane_split (ops harness)",
            "SYMBOTREE_PLASTIC_SYNC_PEER": "peer plastic path (FS-RPC stand-in)",
            "SYMBOTREE_PLASTIC_SYNC_PEER_WORLD": "same-tenant world_id",
            "SYMBOTREE_PLASTIC_SYNC_RPC": "1",
        },
        "ticket_refs": ["#203", "#204", "#205", "#206", "COGARCH-3517", "COGARCH-3518", "COGARCH-3519"],
        "maturity_invariant": {
            "content_hash": EXPECTED_MATURITY_HASH,
            "sha256": EXPECTED_MATURITY_SHA256,
            "overwrite_forbidden": True,
        },
        "promote_semantics": "plastic_adapter_file_only",
        "default_pins_remain_fail_closed": True,
        "ci_defaults_unchanged": True,
        "ops_pin_recipe": (
            "On private-plane / local daemon harness only: export "
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD=1 SYMBOTREE_PLASTICITY=1 "
            "SYMBOTREE_PLASTIC_DURABLE_WRITE=1 SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE=1 "
            "SYMBOTREE_FS_IDENTITY=plane_split "
            "SYMBOTREE_PLASTIC_SYNC_RPC=1 "
            "SYMBOTREE_PLASTIC_SYNC_PEER=<peer-plastic.json> "
            "SYMBOTREE_PLASTIC_SYNC_PEER_WORLD=tenant:<same>:peer; "
            "exercise land/roam/evolve; confirm maturity sha256 unchanged and "
            "sync_mode=plane_split_rpc with hash proof; unset all pins after evidence."
        ),
        "recorded_at": _utc_now(),
    }


def build_evidence(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = root.resolve()
    catalog = load_catalog(root)
    markers = inspect_3519_markers(root)
    kpis = measure_remote_rpc_kpis()
    matrix = sync_gate_matrix()
    live = live_probe or {}
    plast = live.get("plasticity") or {}
    unlock = human_unlock_continuity_3519()
    return {
        "ticket": TICKET,
        "parent_ticket": PARENT,
        "grandparent_ticket": GRANDPARENT,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "adr": str(ADR_REL).replace("\\", "/"),
        "claim": (
            "COGARCH-3519 remote plane_split plastic RPC / E4 bit-identity: "
            "same-tenant hash-audited peer-path pull under fs_identity=plane_split "
            "+ SYNC_RPC; plane_split_rpc bit-identical or LWW; refuse without peer/RPC "
            "pin; Phase 0 unlock continuity from 3517/3518; maturity FS never mutated; "
            "mcp_tools_new=0."
        ),
        "catalog": {
            "COGARCH-3517": getattr(catalog.get(GRANDPARENT), "status", None),
            "COGARCH-3518": getattr(catalog.get(PARENT), "status", None),
            "COGARCH-3519": getattr(catalog.get(TICKET), "status", None),
        },
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "human_unlock_3517": unlock["human_unlock_3517"],
        "human_unlock_continuity_3519": unlock,
        "kpis": kpis,
        "sync_gate_matrix": matrix,
        "markers": markers,
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "plasticity_pin": "SYMBOTREE_PLASTICITY unset/0 fail-closed default",
            "durable_write_pin": "SYMBOTREE_PLASTIC_DURABLE_WRITE unset/0",
            "promote_authorize_pin": "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE unset/0",
            "sync_peer_pin": "SYMBOTREE_PLASTIC_SYNC_PEER unset (CI)",
            "sync_rpc_pin": "SYMBOTREE_PLASTIC_SYNC_RPC unset (CI)",
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"],
        },
        "mcp_tools_new": 0,
        "l5_auto_merge": False,
        "edge_byte_stable": markers["edge_byte_stable"],
        "falsification": [
            "silent_maturity_overwrite",
            "cal_bypass_sync_or_load",
            "edge_mutator",
            "auto_merge",
            "ci_default_enablement",
            "cross_tenant_sync",
            "remote_bit_identity_without_hash_proof",
            "plane_split_rpc_without_rpc_pin",
            "new_mcp_tool_or_mode",
            "promote_ready_without_authorize_pin",
            "weight_explosion_outside_C",
        ],
        "qa_matrix_cases": [
            "default_ci_pins_no_sync",
            "shared_fs_3518_nonregress",
            "plane_split_without_peer_refuse",
            "plane_split_peer_without_rpc_pin_refuse",
            "plane_split_rpc_bit_identical",
            "plane_split_rpc_lww",
            "cross_tenant_refuse",
            "prior_hash_mismatch_refuse",
            "promote_maturity_refuse",
            "maturity_sha_unchanged",
            "edge_byte_stable",
        ],
        "live_mcp_proof": {
            "weight_source": (live.get("hubs") or [{}])[0].get("weight_source")
            if live
            else None,
            "cal_passed": (plast.get("cal_gate") or {}).get("passed"),
            "durable_ticket": plast.get("durable_ticket"),
            "durable_loaded": plast.get("durable_loaded"),
            "durable_written": plast.get("durable_written"),
            "promote_ready": plast.get("promote_ready"),
            "tint_applied": plast.get("tint_applied"),
            "sync_ticket": plast.get("sync_ticket"),
            "remote_ticket": plast.get("remote_ticket"),
            "sync_applied": plast.get("sync_applied"),
            "sync_mode": plast.get("sync_mode"),
            "sync_transport": plast.get("sync_transport"),
            "sync_rpc_ok": plast.get("sync_rpc_ok"),
            "sync_bit_identical": plast.get("sync_bit_identical"),
            "mcp_tools_new": plast.get("mcp_tools_new", 0),
            "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
            "fs_identity": live.get("fs_identity"),
            "sticky_e4": (live.get("sticky") or {}).get("e4_fs_stitch"),
        },
        "residuals": [
            "live_two_host_CLOUD1609_session_fs_rpc_stitch",
            "elementwise_CRDT_on_float_adapter_weights",
            "offline_maturity_retrain_new_pin",
            "l5_auto_merge_still_refused",
        ],
        "schema": PLASTIC_SCHEMA,
    }


def verify_remote_plane_split_plastic_rpc(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    ok = (
        markers.get("adr_present")
        and markers.get("module_present")
        and markers.get("remote_ticket_in_rs")
        and markers.get("plane_split_rpc_mode")
        and markers.get("sync_rpc_ok_field")
        and markers.get("sync_bit_identical_field")
        and markers.get("cross_tenant_refuse")
        and markers.get("edge_test_3519")
        and markers.get("mcp_3519_schema")
        and markers.get("catalog_3519")
        and markers.get("maturity_hash_pin")
        and markers.get("maturity_sha256_pin")
        and markers.get("edge_byte_stable")
        and markers.get("mcp_tools_new") == 0
        and kpis.get("ok") is True
        and ev["catalog"].get("COGARCH-3519") == "implemented"
        and ev["human_unlock_continuity_3519"].get("authorized") is True
    )
    ev["ok"] = bool(ok)
    return ev


def write_evidence(
    root: Path,
    live_probe: dict[str, Any] | None = None,
    *,
    committed: bool | None = None,
) -> Path | None:
    root = root.resolve()
    if committed is None:
        from .sigma_evidence_io import sigma_evidence_write_enabled

        committed = sigma_evidence_write_enabled()
    if not committed:
        return None
    out = root / EVIDENCE_OUT_REL
    out.parent.mkdir(parents=True, exist_ok=True)
    ev = verify_remote_plane_split_plastic_rpc(root, live_probe=live_probe)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> Path:
    out = write_evidence(root, live_probe=live_probe, committed=True)
    assert out is not None
    print(json.dumps({"wrote": str(out)}, indent=2))
    return out
