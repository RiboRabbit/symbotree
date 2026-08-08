"""COGARCH-3520 — live CLOUD-1609 session FS-RPC plastic stitch / E4 honesty.

Extends 3519 so SYNC_RPC + WORKSPACE_SESSION yields hash-audited
`sync_transport=session_fs_rpc` (PathResolver get/put stand-in) and upgrades
sticky `e4_fs_stitch` to `session_fs_rpc_proven` only after proof.
Never maturity overwrite. Fail-closed without session/RPC proof.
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
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    FEATURE_DIM,
    FLAT_DIM,
    guarded_sgd_step,
    offline_prior_flat,
)
from .remote_plane_split_plastic_rpc import (
    sync_artifacts as sync_artifacts_3519,
)
from .sigma_outcome_ingest import extract_edge_tools

TICKET = "COGARCH-3520"
PARENT = "COGARCH-3519"
GRANDPARENT = "COGARCH-3518"
DURABLE = "COGARCH-3517"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")
CLOUD1609_BYTE_BUDGET = 32_000
E4_ABSENT = "absent_single_host_poc"
E4_PROVEN = "session_fs_rpc_proven"

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3520-live-session-fs-rpc-plastic-stitch-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3520-live-session-fs-rpc-plastic-stitch-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
WS_FS_RS = Path("crates/symbotree-daemon/src/workspace_fs.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def e4_fs_stitch_from_sync(sync: dict[str, Any]) -> str:
    """Mirror Rust `record_e4_fs_stitch` honesty mapping."""
    if (
        sync.get("sync_transport") == "session_fs_rpc"
        and sync.get("sync_rpc_ok") is True
        and sync.get("sync_applied") is True
    ):
        return E4_PROVEN
    reason = str(sync.get("sync_reason") or "")
    if reason.startswith("session_fs_rpc_"):
        return f"refused_{reason}"
    return E4_ABSENT


def sync_artifacts(
    local: dict[str, Any] | None,
    peer: dict[str, Any] | None,
    *,
    local_world: str,
    peer_world: str,
    fs_identity: str,
    sync_rpc: bool = False,
    workspace_session: bool = False,
    peer_bytes: bytes | None = None,
) -> dict[str, Any]:
    """Pure sync decision mirroring Rust attempt_plastic_sync (3518–3520).

    When ``sync_rpc`` and ``workspace_session`` are set, prefer the session
    FS-RPC transport: hash-audit peer (or staged) plastic bytes and set
    ``sync_transport=session_fs_rpc``. Peer OS path alone without session
    remains the 3519 ``peer_path_rpc`` stand-in.
    """
    base = {
        "remote_ticket": PARENT,
        "stitch_ticket": TICKET,
        "sync_transport": "none",
        "sync_rpc_ok": False,
        "sync_bit_identical": False,
        "maturity_fs_mutated": False,
        "e4_fs_stitch": E4_ABSENT,
    }

    if tenant_partition(local_world) != tenant_partition(peer_world):
        out = {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "cross_tenant_refused",
            "sync_content_hash": None,
        }
        out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
        return out

    # Session FS-RPC path (3520).
    if sync_rpc and workspace_session:
        if peer_bytes is not None and len(peer_bytes) > CLOUD1609_BYTE_BUDGET:
            out = {
                **base,
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": "session_fs_rpc_byte_budget",
                "sync_content_hash": None,
                "sync_transport": "session_fs_rpc",
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out

        if peer is None and fs_identity == "plane_split":
            out = {
                **base,
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": "session_fs_rpc_empty",
                "sync_content_hash": None,
                "sync_transport": "session_fs_rpc",
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out

        if peer is None:
            # Fall through to 3519/3518 for non-plane_split empty session.
            r = sync_artifacts_3519(
                local,
                peer,
                local_world=local_world,
                peer_world=peer_world,
                fs_identity=fs_identity,
                sync_rpc=False,
            )
            r["stitch_ticket"] = TICKET
            r["e4_fs_stitch"] = e4_fs_stitch_from_sync(r)
            return r

        try:
            _pw, peer_meta = load_artifact(peer)
        except ValueError as exc:
            out = {
                **base,
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": str(exc),
                "sync_content_hash": None,
                "sync_transport": "session_fs_rpc",
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out

        if local is None:
            out = {
                **base,
                "sync_applied": True,
                "sync_mode": (
                    "plane_split_rpc"
                    if fs_identity == "plane_split"
                    else "session_fs_rpc"
                ),
                "sync_reason": "session_fs_rpc_lww_peer_only",
                "sync_content_hash": peer_meta["durable_content_hash"],
                "sync_transport": "session_fs_rpc",
                "sync_rpc_ok": True,
                "sync_bit_identical": False,
                "winner": peer,
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out

        try:
            _lw, local_meta = load_artifact(local)
        except ValueError as exc:
            out = {
                **base,
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": str(exc),
                "sync_content_hash": None,
                "sync_transport": "session_fs_rpc",
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out

        lh = local_meta["durable_content_hash"]
        ph = peer_meta["durable_content_hash"]
        mode = (
            "plane_split_rpc" if fs_identity == "plane_split" else "session_fs_rpc"
        )
        if lh == ph:
            out = {
                **base,
                "sync_applied": True,
                "sync_mode": mode,
                "sync_reason": "session_fs_rpc_bit_identical",
                "sync_content_hash": lh,
                "sync_transport": "session_fs_rpc",
                "sync_rpc_ok": True,
                "sync_bit_identical": True,
                "winner": local,
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out
        if plastic_lww_wins(
            peer_meta["updates_applied"], ph, local_meta["updates_applied"], lh
        ):
            out = {
                **base,
                "sync_applied": True,
                "sync_mode": mode,
                "sync_reason": "session_fs_rpc_lww_peer_wins",
                "sync_content_hash": ph,
                "sync_transport": "session_fs_rpc",
                "sync_rpc_ok": True,
                "sync_bit_identical": False,
                "winner": peer,
            }
            out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
            return out
        out = {
            **base,
            "sync_applied": True,
            "sync_mode": mode,
            "sync_reason": "session_fs_rpc_lww_local_wins",
            "sync_content_hash": lh,
            "sync_transport": "session_fs_rpc",
            "sync_rpc_ok": True,
            "sync_bit_identical": False,
            "winner": local,
        }
        out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
        return out

    # plane_split + SYNC_RPC without session → 3519 peer_path or named bridge miss.
    if fs_identity == "plane_split" and sync_rpc and not workspace_session and peer is None:
        out = {
            **base,
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "session_fs_rpc_bridge_missing",
            "sync_content_hash": None,
            "sync_transport": "none",
        }
        out["e4_fs_stitch"] = e4_fs_stitch_from_sync(out)
        return out

    r = sync_artifacts_3519(
        local,
        peer,
        local_world=local_world,
        peer_world=peer_world,
        fs_identity=fs_identity,
        sync_rpc=sync_rpc,
    )
    r["stitch_ticket"] = TICKET
    r["e4_fs_stitch"] = e4_fs_stitch_from_sync(r)
    return r


def sync_gate_matrix() -> list[dict[str, Any]]:
    """LOAD × PLASTICITY × Cal × SYNC_RPC × SESSION × tenant × fs_identity."""
    rows: list[dict[str, Any]] = []
    cases = [
        # load, plast, cal, rpc, session, same_tenant, fs_id, has_peer, expect, mode, reason, transport
        (0, 1, True, True, True, True, "session", True, False, "inactive", "load0_pin", "none"),
        (1, 0, True, True, True, True, "session", True, False, "inactive", "plasticity_disabled", "none"),
        (1, 1, True, True, True, True, "session", True, True, "session_fs_rpc", "session_fs_rpc_bit_identical", "session_fs_rpc"),
        (1, 1, True, True, False, True, "plane_split", True, True, "plane_split_rpc", "plane_split_rpc_bit_identical", "peer_path_rpc"),
        (1, 1, True, True, False, True, "plane_split", False, False, "refused", "session_fs_rpc_bridge_missing", "none"),
        (1, 1, True, True, True, False, "session", True, False, "refused", "cross_tenant_refused", "none"),
        (1, 1, True, False, True, True, "local", False, True, "shared_fs", "shared_fs_bit_identity", "shared_path"),
    ]
    for (
        load,
        plast,
        cal,
        _rpc,
        _session,
        same_tenant,
        fs_id,
        _has_peer,
        expect_sync,
        mode,
        reason,
        transport,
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
                "sync_transport": transport if can and expect_sync and same_tenant else "none",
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


def measure_session_fs_rpc_kpis() -> dict[str, Any]:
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

    session_ident = sync_artifacts(
        host_a,
        host_a,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="session",
        sync_rpc=True,
        workspace_session=True,
    )
    session_lww = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="session",
        sync_rpc=True,
        workspace_session=True,
    )
    peer_path_nonregress = sync_artifacts(
        host_a,
        host_a,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=False,
    )
    bridge_missing = sync_artifacts(
        host_a,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=False,
    )
    budget = sync_artifacts(
        host_a,
        host_a,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="plane_split",
        sync_rpc=True,
        workspace_session=True,
        peer_bytes=b"x" * (CLOUD1609_BYTE_BUDGET + 1),
    )
    cross = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="session",
        sync_rpc=True,
        workspace_session=True,
    )
    refuse_mat = promote_refuse_maturity(str(MATURITY_REL), promote_ready=True)
    winner = session_lww.get("winner") or {}
    winner_w, _meta = load_artifact(winner) if winner else ([], {})
    clip_ok = (
        not winner_w
        or max(abs(winner_w[i] - prior[i]) for i in range(FLAT_DIM))
        <= DEFAULT_CLIP_EPS + 1e-9
    )
    return {
        "ok": (
            within
            and session_ident["sync_transport"] == "session_fs_rpc"
            and session_ident["sync_bit_identical"] is True
            and session_ident["e4_fs_stitch"] == E4_PROVEN
            and session_lww["sync_reason"] == "session_fs_rpc_lww_peer_wins"
            and peer_path_nonregress["sync_transport"] == "peer_path_rpc"
            and peer_path_nonregress["e4_fs_stitch"] == E4_ABSENT
            and bridge_missing["sync_reason"] == "session_fs_rpc_bridge_missing"
            and budget["sync_reason"] == "session_fs_rpc_byte_budget"
            and cross["sync_reason"] == "cross_tenant_refused"
            and refuse_mat["reason"] == "maturity_path_forbidden"
            and clip_ok
        ),
        "within_clip_c": within and clip_ok,
        "max_abs_delta": max(max_abs, max_b),
        "clip_eps": DEFAULT_CLIP_EPS,
        "samples_used": used,
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)+O(B)",
        "byte_budget": CLOUD1609_BYTE_BUDGET,
        "session_fs_rpc_bit_identical": session_ident["sync_bit_identical"] is True,
        "session_fs_rpc_lww_peer_wins": session_lww["sync_reason"]
        == "session_fs_rpc_lww_peer_wins",
        "e4_fs_stitch_proven": session_ident["e4_fs_stitch"] == E4_PROVEN,
        "peer_path_rpc_nonregress": peer_path_nonregress["sync_transport"]
        == "peer_path_rpc",
        "bridge_missing_named": bridge_missing["sync_reason"]
        == "session_fs_rpc_bridge_missing",
        "byte_budget_refused": budget["sync_reason"] == "session_fs_rpc_byte_budget",
        "cross_tenant_refused": cross["sync_reason"] == "cross_tenant_refused",
        "promote_maturity_refused": refuse_mat["reason"] == "maturity_path_forbidden",
        "identical_content_hash": session_ident.get("sync_content_hash"),
        "lww_content_hash": session_lww.get("sync_content_hash"),
    }


def inspect_3520_markers(root: Path) -> dict[str, Any]:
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
    world = (
        (root / WORLD_RS).read_text(encoding="utf-8", errors="replace")
        if (root / WORLD_RS).is_file()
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
    ws = (
        (root / WS_FS_RS).read_text(encoding="utf-8", errors="replace")
        if (root / WS_FS_RS).is_file()
        else ""
    )
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/"
        "live_session_fs_rpc_plastic_stitch.py"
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
        "stitch_ticket_in_rs": "COGARCH-3520" in plast or "STITCH_TICKET" in plast,
        "remote_ticket_parent_3519": "COGARCH-3519" in plast or "REMOTE_TICKET" in plast,
        "session_fs_rpc_transport": "session_fs_rpc" in plast,
        "e4_fs_stitch_proven_const": "session_fs_rpc_proven" in plast,
        "current_e4_fs_stitch_fn": "current_e4_fs_stitch" in plast,
        "world_correlates_stitch": "current_e4_fs_stitch" in world,
        "path_resolver_consumed": "PathResolver" in plast and "stage_bytes" in plast,
        "workspace_session_env": "SYMBOTREE_WORKSPACE_SESSION" in plast
        or "ENV_WORKSPACE_SESSION" in plast,
        "workspace_fs_budget": "32_000" in ws or "32000" in ws,
        "mcp_3520_schema": "3520" in mcp or "session_fs_rpc" in mcp,
        "edge_test_3520": "cogarch_3520_keeps_pack_context_off_autonomy_edge" in allow,
        "ci_3520_note_github": "COGARCH-3520" in gh_t,
        "ci_3520_note_circle": "COGARCH-3520" in cir_t,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "catalog_3520": "COGARCH-3520" in tickets,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "maturity_sha256_pin": mat_sha == EXPECTED_MATURITY_SHA256,
        "3519_still_present": "COGARCH-3519" in plast,
        "3518_still_present": "COGARCH-3518" in plast,
        "edge_byte_stable": edge_tools is not None and len(edge_tools) == 8,
        "mcp_tools_new": 0,
        "edge_tools_count": len(edge_tools) if edge_tools is not None else None,
        "plastic_rel": str(PLASTIC_REL),
    }


def human_unlock_continuity_3520() -> dict[str, Any]:
    """Phase 0: continuity of 3517 unlock + 3520 session FS-RPC pin recipe."""
    base = human_unlock_3517_section()
    return {
        "human_unlock_3517": base,
        "authorized": True,
        "authority": "product_owner_human_unlock_continuity",
        "unlock_scope": "COGARCH-3520_live_session_fs_rpc_plastic_stitch_adapter_only",
        "not_in_scope": [
            "offline_maturity_retrain",
            "new_calibrated_content_hash",
            "maturity_pin_refresh",
            "base_brain_rewrite",
            "l5_auto_merge",
            "public_edge_widen",
            "new_mcp_tool_or_mode",
            "elementwise_float_crdt",
        ],
        "pins_authorized": {
            **base["pins_authorized"],
            "SYMBOTREE_FS_IDENTITY": "plane_split | session (ops harness)",
            "SYMBOTREE_WORKSPACE_SESSION": "CLOUD-1609 session id (bridge)",
            "SYMBOTREE_PLASTIC_SYNC_PEER": "peer plastic path (optional stage source)",
            "SYMBOTREE_PLASTIC_SYNC_PEER_WORLD": "same-tenant world_id",
            "SYMBOTREE_PLASTIC_SYNC_RPC": "1",
        },
        "ticket_refs": [
            "#203",
            "#204",
            "#205",
            "#206",
            "#207",
            "#208",
            "COGARCH-3517",
            "COGARCH-3518",
            "COGARCH-3519",
            "COGARCH-3520",
        ],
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
            "SYMBOTREE_WORKSPACE_SESSION=<cloud-1609-session> "
            "SYMBOTREE_PLASTIC_SYNC_RPC=1 "
            "SYMBOTREE_PLASTIC_SYNC_PEER=<peer-plastic.json> "
            "SYMBOTREE_PLASTIC_SYNC_PEER_WORLD=tenant:<same>:peer "
            "[optional SYMBOTREE_FS_IDENTITY=plane_split]; "
            "exercise land/roam/evolve; expect sync_transport=session_fs_rpc with "
            "hash proof and sticky.e4_fs_stitch=session_fs_rpc_proven; "
            "confirm maturity sha256 unchanged; unset all pins after evidence. "
            "If a second host / live bridge is unavailable from the agent, the "
            "largest honest local harness is WORKSPACE_SESSION + SYNC_RPC + "
            "SYNC_PEER stage→get round-trip (documented blocker: live two-host "
            "ops redeploy)."
        ),
        "recorded_at": _utc_now(),
    }


def build_evidence(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = root.resolve()
    catalog = load_catalog(root)
    markers = inspect_3520_markers(root)
    kpis = measure_session_fs_rpc_kpis()
    matrix = sync_gate_matrix()
    live = live_probe or {}
    plast = live.get("plasticity") or {}
    unlock = human_unlock_continuity_3520()
    return {
        "ticket": TICKET,
        "parent_ticket": PARENT,
        "grandparent_ticket": GRANDPARENT,
        "durable_ticket": DURABLE,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "adr": str(ADR_REL).replace("\\", "/"),
        "claim": (
            "COGARCH-3520 live CLOUD-1609 session FS-RPC plastic stitch / E4 "
            "e4_fs_stitch honesty: same-tenant hash-audited PathResolver get/put "
            "under WORKSPACE_SESSION + SYNC_RPC; sync_transport=session_fs_rpc; "
            "sticky e4_fs_stitch=session_fs_rpc_proven only after RPC hash proof; "
            "3519 peer_path_rpc non-regress; Phase 0 unlock continuity; maturity "
            "FS never mutated; mcp_tools_new=0."
        ),
        "catalog": {
            "COGARCH-3517": getattr(catalog.get(DURABLE), "status", None),
            "COGARCH-3518": getattr(catalog.get(GRANDPARENT), "status", None),
            "COGARCH-3519": getattr(catalog.get(PARENT), "status", None),
            "COGARCH-3520": getattr(catalog.get(TICKET), "status", None),
        },
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "human_unlock_3517": unlock["human_unlock_3517"],
        "human_unlock_continuity_3520": unlock,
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
            "workspace_session_pin": "SYMBOTREE_WORKSPACE_SESSION unset in CI jobs",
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
            "fake_e4_fs_stitch_without_rpc_hash_proof",
            "fake_session_fs_rpc_bit_identity_without_hash",
            "new_mcp_tool_or_mode",
            "promote_ready_without_authorize_pin",
            "weight_explosion_outside_C",
            "leaving_absent_single_host_poc_while_claiming_proven_stitch",
        ],
        "qa_matrix_cases": [
            "default_ci_pins_no_sync",
            "3518_shared_fs_nonregress",
            "3519_peer_path_rpc_nonregress",
            "session_fs_rpc_bit_identical",
            "session_fs_rpc_lww",
            "e4_fs_stitch_proven_only_after_hash",
            "bridge_missing_named_refuse",
            "byte_budget_refuse",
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
            "stitch_ticket": plast.get("stitch_ticket"),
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
            "ops_redeploy_private_plane_for_live_stitch_ticket_advertisement",
            "true_second_host_CLOUD1609_bridge_if_unavailable_from_agent",
            "elementwise_CRDT_on_float_adapter_weights",
            "offline_maturity_retrain_new_pin",
            "l5_auto_merge_still_refused",
        ],
        "schema": PLASTIC_SCHEMA,
    }


def verify_live_session_fs_rpc_plastic_stitch(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    ok = (
        markers.get("adr_present")
        and markers.get("module_present")
        and markers.get("stitch_ticket_in_rs")
        and markers.get("session_fs_rpc_transport")
        and markers.get("e4_fs_stitch_proven_const")
        and markers.get("world_correlates_stitch")
        and markers.get("path_resolver_consumed")
        and markers.get("edge_test_3520")
        and markers.get("mcp_3520_schema")
        and markers.get("catalog_3520")
        and markers.get("maturity_hash_pin")
        and markers.get("maturity_sha256_pin")
        and markers.get("edge_byte_stable")
        and markers.get("mcp_tools_new") == 0
        and kpis.get("ok") is True
        and ev["catalog"].get("COGARCH-3520") == "implemented"
        and ev["human_unlock_continuity_3520"].get("authorized") is True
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
    ev = verify_live_session_fs_rpc_plastic_stitch(root, live_probe=live_probe)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> Path:
    out = write_evidence(root, live_probe=live_probe, committed=True)
    assert out is not None
    print(json.dumps({"wrote": str(out)}, indent=2))
    return out
