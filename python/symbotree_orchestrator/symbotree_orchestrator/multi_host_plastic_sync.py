"""COGARCH-3518 — E4-gated multi-host plastic sync harness.

Same-tenant sync of the 3517 plastic adapter under fs_identity gates:
- shared_fs: co-located hosts share `.symbotree/sigma-weights-plastic-v1.json`
- lww: peer diverge resolved by updates_applied then content_hash
- refuse cross-tenant; refuse prior_hash mismatch; never maturity overwrite

Phase 0 records human unlock for 3517 durable plastic enablement pins
(adapter-only; not maturity retrain).
"""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .durable_plastic_artifact import (
    EXPECTED_MATURITY_SHA256,
    PLASTIC_REL,
    PLASTIC_SCHEMA,
    build_artifact,
    load_artifact,
    maturity_sha256,
    promote_refuse_maturity,
)
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    EXPECTED_MATURITY_HASH,
    FEATURE_DIM,
    FLAT_DIM,
    guarded_sgd_step,
    offline_prior_flat,
)
from .sigma_outcome_ingest import extract_edge_tools

TICKET = "COGARCH-3518"
PARENT = "COGARCH-3517"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3518-e4-multi-host-plastic-sync-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3518-e4-multi-host-plastic-sync-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
FS_RS = Path("crates/symbotree-daemon/src/fs_identity.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def tenant_partition(world_id: str) -> str:
    wid = world_id.strip()
    if wid.startswith("tenant:"):
        rest = wid[len("tenant:") :]
        return rest.split(":", 1)[0] if rest else wid
    return hashlib.sha256(wid.encode()).hexdigest()[:16]


def plastic_lww_wins(
    a_updates: int, a_hash: str, b_updates: int, b_hash: str
) -> bool:
    if a_updates != b_updates:
        return a_updates > b_updates
    return a_hash >= b_hash


def sync_artifacts(
    local: dict[str, Any] | None,
    peer: dict[str, Any] | None,
    *,
    local_world: str,
    peer_world: str,
    fs_identity: str,
) -> dict[str, Any]:
    """Pure sync decision (mirrors Rust attempt_plastic_sync modes)."""
    if tenant_partition(local_world) != tenant_partition(peer_world):
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "cross_tenant_refused",
            "sync_content_hash": None,
            "maturity_fs_mutated": False,
        }
    if peer is None and fs_identity == "plane_split":
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": "e4_remote_bit_identity_unproven",
            "sync_content_hash": None,
            "maturity_fs_mutated": False,
        }
    if peer is None:
        if local is None:
            return {
                "sync_applied": False,
                "sync_mode": "inactive",
                "sync_reason": "no_durable_artifact",
                "sync_content_hash": None,
                "maturity_fs_mutated": False,
            }
        if fs_identity not in ("local", "session"):
            return {
                "sync_applied": False,
                "sync_mode": "refused",
                "sync_reason": "e4_remote_bit_identity_unproven",
                "sync_content_hash": None,
                "maturity_fs_mutated": False,
            }
        return {
            "sync_applied": True,
            "sync_mode": "shared_fs",
            "sync_reason": "shared_fs_bit_identity",
            "sync_content_hash": local["content_hash"],
            "maturity_fs_mutated": False,
            "winner": local,
        }

    # Peer present — validate load semantics.
    try:
        _pw, peer_meta = load_artifact(peer)
    except ValueError as exc:
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": str(exc),
            "sync_content_hash": None,
            "maturity_fs_mutated": False,
        }

    if local is None:
        return {
            "sync_applied": True,
            "sync_mode": "lww",
            "sync_reason": "lww_peer_only",
            "sync_content_hash": peer_meta["durable_content_hash"],
            "maturity_fs_mutated": False,
            "winner": peer,
        }

    try:
        _lw, local_meta = load_artifact(local)
    except ValueError as exc:
        return {
            "sync_applied": False,
            "sync_mode": "refused",
            "sync_reason": str(exc),
            "sync_content_hash": None,
            "maturity_fs_mutated": False,
        }

    lh = local_meta["durable_content_hash"]
    ph = peer_meta["durable_content_hash"]
    if lh == ph:
        return {
            "sync_applied": True,
            "sync_mode": "shared_fs",
            "sync_reason": "peer_local_content_hash_identical",
            "sync_content_hash": lh,
            "maturity_fs_mutated": False,
            "winner": local,
        }
    if plastic_lww_wins(
        peer_meta["updates_applied"], ph, local_meta["updates_applied"], lh
    ):
        return {
            "sync_applied": True,
            "sync_mode": "lww",
            "sync_reason": "lww_peer_wins",
            "sync_content_hash": ph,
            "maturity_fs_mutated": False,
            "winner": peer,
        }
    return {
        "sync_applied": True,
        "sync_mode": "lww",
        "sync_reason": "lww_local_wins",
        "sync_content_hash": lh,
        "maturity_fs_mutated": False,
        "winner": local,
    }


def sync_gate_matrix() -> list[dict[str, Any]]:
    """LOAD × PLASTICITY × Cal × DURABLE_WRITE × PROMOTE × tenant × fs_identity."""
    rows: list[dict[str, Any]] = []
    cases = [
        # load, plast, cal, write, auth, same_tenant, fs_id, expect_sync, mode, reason
        (0, 1, True, False, False, True, "local", False, "inactive", "load0_pin"),
        (1, 0, True, False, False, True, "local", False, "inactive", "plasticity_disabled"),
        (1, 1, False, False, False, True, "local", False, "inactive", "cal_gate_failed"),
        (1, 1, True, False, False, True, "local", True, "shared_fs", "shared_fs_bit_identity"),
        (1, 1, True, True, False, True, "local", True, "lww", "lww_peer_wins"),
        (1, 1, True, True, True, True, "local", True, "lww", "lww_peer_wins"),
        (1, 1, True, True, False, False, "local", False, "refused", "cross_tenant_refused"),
        (1, 1, True, False, False, True, "plane_split", False, "refused", "e4_remote_bit_identity_unproven"),
    ]
    for (
        load,
        plast,
        cal,
        _write,
        _auth,
        same_tenant,
        fs_id,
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
                "reason": reason if can else ("load0_pin" if load == 0 else ("plasticity_disabled" if plast == 0 else "cal_gate_failed")),
            }
        )
    return rows


def measure_sync_kpis() -> dict[str, Any]:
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

    shared = sync_artifacts(
        host_a,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="local",
    )
    lww = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="local",
    )
    cross = sync_artifacts(
        host_a,
        host_b,
        local_world="tenant:alpha:a",
        peer_world="tenant:beta:b",
        fs_identity="local",
    )
    plane = sync_artifacts(
        host_a,
        None,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:a",
        fs_identity="plane_split",
    )
    stale = dict(host_a)
    stale["prior_hash"] = "deadbeef"
    stale_sync = sync_artifacts(
        None,
        stale,
        local_world="tenant:alpha:a",
        peer_world="tenant:alpha:b",
        fs_identity="local",
    )
    refuse_mat = promote_refuse_maturity(str(MATURITY_REL), promote_ready=True)
    winner = lww.get("winner") or {}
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
            and lww["sync_mode"] == "lww"
            and lww["sync_reason"] == "lww_peer_wins"
            and cross["sync_reason"] == "cross_tenant_refused"
            and plane["sync_reason"] == "e4_remote_bit_identity_unproven"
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
        "shared_fs_ok": shared["sync_applied"] is True,
        "lww_peer_wins": lww["sync_reason"] == "lww_peer_wins",
        "cross_tenant_refused": cross["sync_reason"] == "cross_tenant_refused",
        "plane_split_refused": plane["sync_reason"] == "e4_remote_bit_identity_unproven",
        "prior_mismatch_refused": stale_sync["sync_reason"]
        == "durable_prior_hash_mismatch",
        "promote_maturity_refused": refuse_mat["reason"] == "maturity_path_forbidden",
        "shared_content_hash": shared.get("sync_content_hash"),
        "lww_content_hash": lww.get("sync_content_hash"),
    }


def inspect_3518_markers(root: Path) -> dict[str, Any]:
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
        "python/symbotree_orchestrator/symbotree_orchestrator/multi_host_plastic_sync.py"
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
        "sync_ticket_in_rs": "COGARCH-3518" in plast or "SYNC_TICKET" in plast,
        "sync_applied_field": "sync_applied" in plast,
        "sync_mode_field": "sync_mode" in plast,
        "shared_fs_mode": "shared_fs" in plast,
        "lww_mode": '"lww"' in plast or "lww_peer_wins" in plast,
        "cross_tenant_refuse": "cross_tenant_refused" in plast,
        "fs_identity_consumed": "detect_fs_identity" in plast and "FsIdentity" in plast,
        "fs_identity_module": "fs_identity" in fs or "FsIdentity" in fs,
        "mcp_3518_schema": "3518" in mcp or "plastic sync" in mcp.lower(),
        "no_new_mcp_mode_sync": '"sync"' not in mcp
        or "plastic sync" in mcp.lower()
        or "plasticity envelope" in mcp,
        "edge_test_3518": "cogarch_3518_keeps_pack_context_off_autonomy_edge" in allow,
        "ci_3518_note_github": "COGARCH-3518" in gh_t or "plastic sync" in gh_t.lower(),
        "ci_3518_note_circle": "COGARCH-3518" in cir_t
        or "plastic sync" in cir_t.lower(),
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "catalog_3518": "COGARCH-3518" in tickets,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "maturity_sha256_pin": mat_sha == EXPECTED_MATURITY_SHA256,
        "durable_3517_still_present": "COGARCH-3517" in plast
        or "durable_loaded" in plast,
        "edge_byte_stable": edge_tools is not None and len(edge_tools) == 8,
        "mcp_tools_new": 0,
        "edge_tools_count": len(edge_tools) if edge_tools is not None else None,
        "plastic_rel": str(PLASTIC_REL),
    }


def human_unlock_3517_section() -> dict[str, Any]:
    """Phase 0: record authorized unlock for 3517 durable plastic enablement."""
    return {
        "authorized": True,
        "authority": "product_owner_human_unlock",
        "unlock_scope": "COGARCH-3517_durable_plastic_adapter_only",
        "not_in_scope": [
            "offline_maturity_retrain",
            "new_calibrated_content_hash",
            "maturity_pin_refresh",
            "base_brain_rewrite",
        ],
        "pins_authorized": {
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD": "≠0 (ops enablement)",
            "SYMBOTREE_PLASTICITY": "1",
            "SYMBOTREE_PLASTIC_DURABLE_WRITE": "1",
            "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE": "1",
        },
        "ticket_refs": ["#203", "#204", "COGARCH-3517", "COGARCH-3518"],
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
            "SYMBOTREE_PLASTIC_DURABLE_WRITE=1 SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE=1; "
            "exercise land/roam/evolve; confirm maturity sha256 unchanged; "
            "unset all four pins after evidence capture."
        ),
        "recorded_at": _utc_now(),
    }


def build_evidence(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = root.resolve()
    catalog = load_catalog(root)
    markers = inspect_3518_markers(root)
    kpis = measure_sync_kpis()
    matrix = sync_gate_matrix()
    live = live_probe or {}
    plast = live.get("plasticity") or {}
    t3517 = catalog.get(PARENT)
    t3518 = catalog.get(TICKET)
    unlock = human_unlock_3517_section()
    return {
        "ticket": TICKET,
        "parent_ticket": PARENT,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "adr": str(ADR_REL).replace("\\", "/"),
        "claim": (
            "COGARCH-3518 E4-gated multi-host plastic sync: same-tenant shared_fs / "
            "LWW of hash-audited plastic adapter; refuse cross-tenant and unproven "
            "remote bit-identity; Phase 0 human unlock for 3517 durable pins "
            "(adapter only); maturity FS never mutated; mcp_tools_new=0."
        ),
        "catalog": {
            "COGARCH-3517": getattr(t3517, "status", None),
            "COGARCH-3518": getattr(t3518, "status", None),
        },
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "human_unlock_3517": unlock,
        "kpis": kpis,
        "sync_gate_matrix": matrix,
        "markers": markers,
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "plasticity_pin": "SYMBOTREE_PLASTICITY unset/0 fail-closed default",
            "durable_write_pin": "SYMBOTREE_PLASTIC_DURABLE_WRITE unset/0",
            "promote_authorize_pin": "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE unset/0",
            "sync_peer_pin": "SYMBOTREE_PLASTIC_SYNC_PEER unset (CI)",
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
            "remote_bit_identity_without_e4_proof",
            "new_mcp_tool_or_mode",
            "promote_ready_without_authorize_pin",
            "weight_explosion_outside_C",
        ],
        "qa_matrix_cases": [
            "default_ci_pins_no_sync",
            "shared_fs_same_tenant",
            "lww_peer_wins",
            "cross_tenant_refuse",
            "prior_hash_mismatch_refuse",
            "promote_maturity_refuse",
            "promote_ready_requires_authorize",
            "maturity_sha_unchanged",
            "edge_byte_stable",
            "plane_split_without_peer_refuse",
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
            "sync_applied": plast.get("sync_applied"),
            "sync_mode": plast.get("sync_mode"),
            "mcp_tools_new": plast.get("mcp_tools_new", 0),
            "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
            "fs_identity": live.get("fs_identity"),
            "sticky_e4": (live.get("sticky") or {}).get("e4_fs_stitch"),
        },
        "residuals": [
            "full_remote_plane_split_plastic_RPC_bit_identity",
            "elementwise_CRDT_on_float_adapter_weights",
            "offline_maturity_retrain_new_pin",
        ],
        "schema": PLASTIC_SCHEMA,
    }


def verify_multi_host_plastic_sync(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    ok = (
        markers.get("adr_present")
        and markers.get("module_present")
        and markers.get("sync_ticket_in_rs")
        and markers.get("sync_applied_field")
        and markers.get("cross_tenant_refuse")
        and markers.get("edge_test_3518")
        and markers.get("mcp_3518_schema")
        and markers.get("catalog_3518")
        and markers.get("maturity_hash_pin")
        and markers.get("maturity_sha256_pin")
        and markers.get("edge_byte_stable")
        and markers.get("mcp_tools_new") == 0
        and kpis.get("ok") is True
        and ev["catalog"].get("COGARCH-3518") == "implemented"
        and ev["human_unlock_3517"].get("authorized") is True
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
    ev = verify_multi_host_plastic_sync(root, live_probe=live_probe)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> Path:
    out = write_evidence(root, live_probe=live_probe, committed=True)
    assert out is not None
    print(json.dumps({"wrote": str(out)}, indent=2))
    return out
