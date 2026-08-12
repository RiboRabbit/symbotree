"""AGENT-3712 — Multi-host fluency soak (mission + WorldCommit).

Thin honesty wrapper over multi_host_soak mirroring
crates/symbotree-daemon/src/fluency_multi_host_soak.rs.
No new MCP tool. Fixture unlock ≠ live_multi_host_claimed.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

from .multi_host_soak import (
    CLAIM_BOUND as WORLD_CLAIM_BOUND,
)
from .multi_host_soak import (
    E4_ABSENT,
    E4_TWO_HOST,
    MATURITY_SHA256_PIN,
    TRANSPORTS,
    UNLOCK_ENV,
    UNLOCK_ID,
    resolve_unlock,
    run_two_host_soak,
    unlock_absent_honesty,
)

TICKET = "AGENT-3712"
EPIC = "AGENT-3700"
CLAIM_BOUND = (
    "same_tenant_mission_and_worldcommit_bit_identical_or_documented_lww_"
    "cross_tenant_leakage_eq_0_maturity_fs_mutated_eq_0_mcp_tools_new_eq_0"
)


def _measurement_kind(kind: str) -> str:
    if kind in {"live", "documented_non_fixture", "fixture_only"}:
        return kind
    return "fixture_only"


def _mission_select_identical(local: dict[str, Any], peer: dict[str, Any]) -> bool:
    la = local.get("mission_playbook_id")
    lb = peer.get("mission_playbook_id")
    ga = local.get("mission_goal")
    gb = peer.get("mission_goal")
    if la is None and lb is None:
        return True
    if la is None or lb is None:
        return False
    if ga is not None and gb is not None:
        return la == lb and ga == gb
    if ga is None and gb is None:
        return la == lb
    return False


def _job_a_non_steal(local: dict[str, Any], peer: dict[str, Any] | None) -> bool:
    def check(p: dict[str, Any]) -> bool:
        if p.get("mission_playbook_id") == "locate_edit_known_symbol":
            if p.get("mission_land_emitted") is True:
                return False
            j = p.get("mission_j_estimate")
            if j is not None and abs(float(j) - 220.0) > 1e-9:
                return False
        return True

    return check(local) and (peer is None or check(peer))


def _world_peer(p: dict[str, Any]) -> dict[str, Any]:
    """Strip fluency fields for WORLD-3607 soak input."""
    keys = {
        "host_id",
        "world_id",
        "git_sha",
        "H(S)",
        "sticky_e4_fs_stitch",
        "plastic_content_hash",
        "plastic_updates_applied",
        "present",
    }
    out = {k: p[k] for k in keys if k in p}
    if "H(S)" not in out and "h_s" in p:
        out["H(S)"] = p["h_s"]
    out.setdefault("present", True)
    return out


def fluency_unlock_absent_honesty(root: Path | str) -> dict[str, Any]:
    base = unlock_absent_honesty(root)
    base.update(
        {
            "ticket": TICKET,
            "epic": EPIC,
            "claim_bound": CLAIM_BOUND,
            "world_claim_bound": WORLD_CLAIM_BOUND,
            "live_multi_host_claimed": False,
            "mission_select_bit_identical": False,
            "world_commit_bit_identical": False,
            "measurement_kind": "fixture_only",
            "job_a_non_steal": True,
            "mcp_tools_new": 0,
        }
    )
    return base


def run_fluency_two_host_soak(
    root: Path | str,
    local: dict[str, Any],
    peer: dict[str, Any] | None,
    transport: str,
    measurement: str = "fixture_only",
) -> dict[str, Any]:
    kind = _measurement_kind(measurement)
    world = run_two_host_soak(
        root,
        _world_peer(local),
        None if peer is None else _world_peer(peer),
        transport,
    )
    job_a = _job_a_non_steal(local, peer)
    unlock = resolve_unlock(root)
    present = unlock["status"] == "present"

    def base(**extra: Any) -> dict[str, Any]:
        multi = bool(world.get("multi_host_claimed"))
        live = multi and kind == "live"
        out = {
            "ok": bool(world.get("ok")) and job_a,
            "ticket": TICKET,
            "epic": EPIC,
            "unlock_present": present,
            "multi_host_claimed": multi,
            "live_multi_host_claimed": live,
            "status": world.get("status"),
            "sync_bit_identical": bool(world.get("sync_bit_identical")),
            "mission_select_bit_identical": False,
            "world_commit_bit_identical": False,
            "sync_mode": world.get("sync_mode", "refused"),
            "sync_transport": world.get("sync_transport", transport),
            "e4_fs_stitch": world.get("e4_fs_stitch", E4_ABSENT),
            "cross_tenant_leakage": int(world.get("cross_tenant_leakage") or 0),
            "maturity_fs_mutated": False,
            "maturity_sha256_pin": MATURITY_SHA256_PIN,
            "mcp_tools_new": 0,
            "measurement_kind": kind,
            "job_a_non_steal": job_a,
            "fixture_cannot_set_live_multi_host_claimed": True,
            "allowed_transports": list(TRANSPORTS),
            "claim_bound": CLAIM_BOUND,
            "unlock_id": UNLOCK_ID,
            "unlock_env": UNLOCK_ENV,
        }
        out.update(extra)
        return out

    refuse_statuses = {
        "unlock_absent",
        "peer_absent_refused",
        "cross_tenant_refused",
        "transport_refused",
        "unlock_present_soak_not_run",
    }
    if not present or not world.get("ok") or world.get("status") in refuse_statuses:
        return base(sync_mode="refused" if present else "inactive")

    if peer is None or not peer.get("present", True):
        return base(
            ok=False,
            multi_host_claimed=False,
            live_multi_host_claimed=False,
            status="peer_absent_refused",
            sync_mode="refused",
            e4_fs_stitch=E4_ABSENT,
        )

    world_bit = bool(world.get("sync_bit_identical"))
    mission_bit = _mission_select_identical(local, peer)

    if world_bit and mission_bit:
        return base(
            ok=True and job_a,
            status="sync_bit_identical",
            sync_bit_identical=True,
            mission_select_bit_identical=True,
            world_commit_bit_identical=True,
            sync_mode="bit_identical",
            e4_fs_stitch=world.get("e4_fs_stitch", E4_TWO_HOST),
        )

    if world_bit and not mission_bit:
        la = str(local.get("mission_playbook_id") or "")
        lb = str(peer.get("mission_playbook_id") or "")
        winner = "local" if la >= lb else "peer"
        return base(
            ok=True and job_a,
            multi_host_claimed=True,
            live_multi_host_claimed=(kind == "live"),
            status="mission_lww_documented",
            sync_bit_identical=False,
            mission_select_bit_identical=False,
            world_commit_bit_identical=True,
            sync_mode="lww",
            e4_fs_stitch=world.get("e4_fs_stitch", E4_TWO_HOST),
            lww_domain="mission_playbook_id",
            lww_winner=winner,
        )

    return base(
        ok=True and job_a,
        status=world.get("status", "lww_documented"),
        sync_bit_identical=False,
        mission_select_bit_identical=mission_bit,
        world_commit_bit_identical=False,
        sync_mode="lww",
        e4_fs_stitch=world.get("e4_fs_stitch", E4_TWO_HOST),
    )


def ci_gate_report(root: Path | str) -> dict[str, Any]:
    unlock = resolve_unlock(root)
    absent = fluency_unlock_absent_honesty(root)
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "unlock_id": UNLOCK_ID,
        "unlock_status": unlock["status"],
        "unlock_present": unlock["status"] == "present",
        "default_path": absent,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
        "live_multi_host_claimed_default": False,
        "e4_fs_stitch_default": E4_ABSENT,
        "ok": bool(absent.get("ok"))
        and not absent.get("multi_host_claimed")
        and not absent.get("live_multi_host_claimed"),
    }
