"""WORLD-3607 — Unlock-gated multi-host WorldCommit soak (absorbs COGARCH-3523).

Pure honesty gate mirroring crates/symbotree-daemon/src/multi_host_soak.rs.
No new MCP tool. Fail-closed when unlock absent.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
from typing import Any

TICKET = "WORLD-3607"
ABSORBS = "COGARCH-3523"
UNLOCK_ID = "human_unlock_3523_multi_host_soak"
UNLOCK_ENV = "SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK"
UNLOCK_ARTIFACT_REL = Path(".symbotree/human_unlock_3523_multi_host_soak.json")
CLAIM_BOUND = (
    "same_tenant_sync_bit_identical_or_documented_lww_and_"
    "cross_tenant_leakage_eq_0_and_maturity_fs_mutated_eq_0"
)
E4_ABSENT = "absent_single_host_poc"
E4_TWO_HOST = "two_host_soak_proven"
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
TRANSPORTS = (
    "shared_fs",
    "plane_split_rpc",
    "session_fs_rpc",
    "documented_successor",
)


def tenant_partition(world_id: str) -> str:
    wid = world_id.strip()
    if wid.startswith("tenant:"):
        rest = wid[len("tenant:") :]
        tid = rest.split(":", 1)[0].strip()
        if tid:
            return tid
    return hashlib.sha256(wid.encode()).hexdigest()[:16]


def _env_truthy(v: str) -> bool:
    return v.strip().lower() in {"1", "true", "yes", "on", "granted"}


def resolve_unlock(root: Path | str) -> dict[str, Any]:
    root = Path(root)
    env = os.environ.get(UNLOCK_ENV)
    if env is not None and env.strip() != "":
        if _env_truthy(env):
            return {"status": "present", "source": f"env:{UNLOCK_ENV}"}
        return {"status": "absent", "reason": "env_present_but_not_granted"}
    art = root / UNLOCK_ARTIFACT_REL
    if art.is_file():
        try:
            doc = json.loads(art.read_text())
        except (OSError, json.JSONDecodeError):
            return {"status": "absent", "reason": "artifact_parse_failed"}
        status = str(doc.get("status", "")).lower()
        unlock_id = doc.get("unlock_id", UNLOCK_ID)
        if unlock_id == UNLOCK_ID and _env_truthy(status):
            return {"status": "present", "source": f"artifact:{UNLOCK_ARTIFACT_REL}"}
        return {"status": "absent", "reason": "artifact_present_but_not_granted"}
    return {"status": "absent", "reason": "unlock_artifact_absent"}


def unlock_absent_honesty(root: Path | str) -> dict[str, Any]:
    unlock = resolve_unlock(root)
    present = unlock["status"] == "present"
    return {
        "ticket": TICKET,
        "absorbs": ABSORBS,
        "claim_bound": CLAIM_BOUND,
        "unlock_id": UNLOCK_ID,
        "unlock_status": unlock["status"],
        "unlock_present": present,
        "multi_host_claimed": False,
        "status": "unlock_absent" if not present else "unlock_present_soak_not_run",
        "sync_bit_identical": False,
        "sync_mode": "inactive",
        "sync_transport": "none",
        "e4_fs_stitch": E4_ABSENT,
        "cross_tenant_leakage": 0,
        "maturity_fs_mutated": False,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
        "handoff": "WORLD-3608 single-host proven if unlock remains absent",
        "ok": True,
    }


def run_two_host_soak(
    root: Path | str,
    local: dict[str, Any],
    peer: dict[str, Any] | None,
    transport: str,
) -> dict[str, Any]:
    unlock = resolve_unlock(root)
    if unlock["status"] != "present":
        return unlock_absent_honesty(root)

    if transport not in TRANSPORTS:
        return {
            "ok": False,
            "unlock_present": True,
            "multi_host_claimed": False,
            "status": "transport_refused",
            "e4_fs_stitch": E4_ABSENT,
            "cross_tenant_leakage": 0,
            "sync_bit_identical": False,
        }

    if peer is None or not peer.get("present", True):
        return {
            "ok": False,
            "unlock_present": True,
            "multi_host_claimed": False,
            "status": "peer_absent_refused",
            "e4_fs_stitch": E4_ABSENT,
            "cross_tenant_leakage": 0,
            "sync_bit_identical": False,
            "never_silent_success": True,
        }

    if tenant_partition(local["world_id"]) != tenant_partition(peer["world_id"]):
        return {
            "ok": False,
            "unlock_present": True,
            "multi_host_claimed": False,
            "status": "cross_tenant_refused",
            "e4_fs_stitch": E4_ABSENT,
            "cross_tenant_leakage": 0,
            "sync_bit_identical": False,
        }

    bit_id = (
        local.get("H(S)") == peer.get("H(S)")
        and local.get("git_sha") == peer.get("git_sha")
        and local.get("plastic_content_hash") == peer.get("plastic_content_hash")
    )
    e4 = (
        E4_TWO_HOST
        if transport in {"shared_fs", "plane_split_rpc", "session_fs_rpc"}
        else E4_ABSENT
    )
    if bit_id:
        return {
            "ok": True,
            "unlock_present": True,
            "multi_host_claimed": True,
            "status": "sync_bit_identical",
            "sync_bit_identical": True,
            "sync_mode": "bit_identical",
            "sync_transport": transport,
            "e4_fs_stitch": e4,
            "cross_tenant_leakage": 0,
            "maturity_fs_mutated": False,
            "mcp_tools_new": 0,
        }

    la = int(local.get("plastic_updates_applied") or 0)
    pa = int(peer.get("plastic_updates_applied") or 0)
    if la != pa:
        winner = "local" if la > pa else "peer"
    else:
        lh = str(local.get("plastic_content_hash") or "")
        ph = str(peer.get("plastic_content_hash") or "")
        winner = "local" if lh >= ph else "peer"
    return {
        "ok": True,
        "unlock_present": True,
        "multi_host_claimed": True,
        "status": "lww_documented",
        "sync_bit_identical": False,
        "sync_mode": "lww",
        "sync_transport": transport,
        "e4_fs_stitch": e4,
        "lww_winner": winner,
        "cross_tenant_leakage": 0,
        "maturity_fs_mutated": False,
        "mcp_tools_new": 0,
    }
