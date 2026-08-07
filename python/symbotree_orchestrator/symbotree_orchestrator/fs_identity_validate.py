"""CLOUD-1607 LangGraph validation chunks for workspace FS identity (E4).

Mirrors platopt_validate / world_validate cadence. Phase 28 / CLOUD-1607..1610.
CLOUD-1609 session RPC is implemented (Option B); public edge stays frozen.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.platopt_policy import (
    POLICY_REL,
    check_policy_artifact,
    evaluate_apply,
    load_platopt_policy,
    record_fs_identity_evidence,
)

FS_IDENTITY_TICKETS = {
    "CLOUD-1607",
    "CLOUD-1608",
    "CLOUD-1609",
    "CLOUD-1610",
}

IMPLEMENTED_FS = {"CLOUD-1607", "CLOUD-1608", "CLOUD-1609", "CLOUD-1610"}

ADR_REL = Path("docs/project-files/06-cloud-hosted/CLOUD-1607-workspace-fs-bridge-adr.md")
EPIC_REL = Path("docs/project-files/06-cloud-hosted/CLOUD-1600-e4-workspace-fs-identity.md")
TICKET_REL = Path("docs/project-files/06-cloud-hosted/CLOUD-1607-phase0-fs-identity.md")
EVIDENCE_REL = Path("docs/project-files/06-cloud-hosted/CLOUD-1607-fs-identity-evidence.json")
TICKET_1608_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1608-colocate-local-identity.md"
)
EVIDENCE_1608_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1608-colocate-evidence.json"
)
TICKET_1610_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1610-refuse-on-split.md"
)
EVIDENCE_1610_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1610-refuse-on-split-evidence.json"
)
TICKET_1609_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-rpc.md"
)
EVIDENCE_1609_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-evidence.json"
)
CAMPAIGN_EVIDENCE_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3204-campaign-evidence.json"
)
POLICY_PY_REL = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/platopt_policy.py"
)
ENSURE_REL = Path("scripts/ensure_symbotreed.sh")
ENV_INSTALL_REL = Path(
    "docs/project-files/06-cloud-hosted/CLOUD-1608-environment-install.md"
)
FS_RS_REL = Path("crates/symbotree-daemon/src/fs_identity.rs")
WORKSPACE_FS_REL = Path("crates/symbotree-daemon/src/workspace_fs.rs")
PLATFORM_REL = Path("crates/symbotree-daemon/src/platform.rs")
LOCAL_MCP_REL = Path("scripts/cursor_local_mcp.py")
REMOTE_MCP_REL = Path("scripts/cursor_remote_mcp.py")
VALIDATE_REL = Path("scripts/validate_cloud_1607_fs_identity.sh")
VALIDATE_1609_REL = Path("scripts/validate_cloud_1609_session_fs.sh")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
ENTRY_REL = Path("scripts/cloud_run_entrypoint.sh")
TICKETS_REL = Path("agents/tickets.yaml")

#: Phase 28 closed when CLOUD-1609 lands.
NEXT_OPEN_28 = None

FROZEN_EDGE = (
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_probe_targets",
    "list_promote_status",
    "list_stale_objects",
    "list_telemetry_events",
    "query_ast_node",
    "run_sast_scan",
)


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def _ticket_status_block(tickets: str, ticket_id: str, window: int = 600) -> str:
    needle = f"id: {ticket_id}"
    idx = tickets.find(needle)
    if idx < 0:
        return ""
    return tickets[idx : idx + window]


def _edge_tools(allow_src: str) -> list[str]:
    m = re.search(
        r"pub const AUTONOMY_EDGE_TOOLS: &\[&str\] = &\[(.*?)\];",
        allow_src,
        re.DOTALL,
    )
    if not m:
        return []
    return sorted(re.findall(r'"([^"]+)"', m.group(1)))


def check_adr_accepted(root: Path) -> dict[str, Any]:
    missing_files = [
        p.as_posix()
        for p in (ADR_REL, EPIC_REL, TICKET_REL, EVIDENCE_REL)
        if not (root / p).is_file()
    ]
    adr = _read(root, ADR_REL) if (root / ADR_REL).is_file() else ""
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    missing_symbols: list[str] = []
    if "Accepted" not in adr:
        missing_symbols.append("adr:Accepted")
    for sym in ("Option A", "Option B", "fs_identity", "plane_split", "session"):
        if sym not in adr:
            missing_symbols.append(f"adr:{sym}")
    for sym in ("CLOUD-1607", "CLOUD-1608", "CLOUD-1609", "CLOUD-1610", "E4"):
        if sym not in epic:
            missing_symbols.append(f"epic:{sym}")
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": ADR_REL.as_posix(),
    }


def check_daemon_stamp(root: Path) -> dict[str, Any]:
    missing_files = [
        p.as_posix()
        for p in (FS_RS_REL, PLATFORM_REL, LOCAL_MCP_REL)
        if not (root / p).is_file()
    ]
    fs_rs = _read(root, FS_RS_REL) if (root / FS_RS_REL).is_file() else ""
    platform = _read(root, PLATFORM_REL) if (root / PLATFORM_REL).is_file() else ""
    local = _read(root, LOCAL_MCP_REL) if (root / LOCAL_MCP_REL).is_file() else ""
    missing_symbols: list[str] = []
    for label, text, sym in (
        ("fs_rs", fs_rs, "attach_fs_identity"),
        ("fs_rs", fs_rs, "plane_split"),
        ("fs_rs", fs_rs, "SYMBOTREE_FS_IDENTITY"),
        ("platform", platform, "attach_fs_identity"),
        ("local_mcp", local, "SYMBOTREE_FS_IDENTITY"),
        ("local_mcp", local, "SYMBOTREE_AGENT_WORKSPACE"),
    ):
        if sym not in text:
            missing_symbols.append(f"{label}:{sym}")
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": FS_RS_REL.as_posix(),
    }


def check_edge_unchanged(root: Path) -> dict[str, Any]:
    missing_files = [
        p.as_posix() for p in (ENTRY_REL, ALLOW_REL) if not (root / p).is_file()
    ]
    entry = _read(root, ENTRY_REL) if (root / ENTRY_REL).is_file() else ""
    allow = _read(root, ALLOW_REL) if (root / ALLOW_REL).is_file() else ""
    missing_symbols: list[str] = []
    if "autonomy-edge" not in entry:
        missing_symbols.append("entry:autonomy-edge")
    if "ALLOW_TOOLS=all" in entry or "allow-tools all" in entry:
        missing_symbols.append("entry:must-not-allow-tools-all")
    edge = _edge_tools(allow)
    if edge != sorted(FROZEN_EDGE):
        missing_symbols.append(f"allow:EDGE_TOOLS_drift actual={edge}")
    if "pack_context" in edge:
        missing_symbols.append("allow:pack_context_on_edge")
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "edge_tools": edge,
        "path": ALLOW_REL.as_posix(),
    }


def check_catalog(root: Path) -> dict[str, Any]:
    missing_files = [TICKETS_REL.as_posix()] if not (root / TICKETS_REL).is_file() else []
    tickets = _read(root, TICKETS_REL) if not missing_files else ""
    catalog = load_catalog(root)
    status_issues: list[str] = []
    statuses: dict[str, str | None] = {}
    for tid in sorted(FS_IDENTITY_TICKETS):
        t = catalog.get(tid)
        statuses[tid] = None if t is None else t.status
        if t is None:
            status_issues.append(f"missing:{tid}")
            continue
        if tid in IMPLEMENTED_FS and t.status != "implemented":
            status_issues.append(f"{tid}:expected implemented got {t.status}")
    phase28 = catalog.next_open(28)
    phase28_id = None if phase28 is None else phase28.id
    if phase28_id != NEXT_OPEN_28:
        status_issues.append(f"next_open(28)={phase28_id} expected {NEXT_OPEN_28}")
    missing_symbols: list[str] = []
    for tid in ("CLOUD-1607", "CLOUD-1608", "CLOUD-1609", "CLOUD-1610"):
        block = _ticket_status_block(tickets, tid)
        if block and "status: implemented" not in block:
            missing_symbols.append(f"tickets:{tid} status: implemented")
    if not re.search(r"- id: 28\b", tickets):
        missing_symbols.append("tickets:phase 28")
    return {
        "ok": not missing_files and not missing_symbols and not status_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "status_issues": status_issues,
        "statuses": statuses,
        "catalog_next_open_phase28": phase28_id,
        "path": TICKETS_REL.as_posix(),
    }


def check_evidence(root: Path) -> dict[str, Any]:
    if not (root / EVIDENCE_REL).is_file():
        return {"ok": False, "missing_files": [EVIDENCE_REL.as_posix()], "issues": []}
    try:
        data = json.loads(_read(root, EVIDENCE_REL))
    except json.JSONDecodeError as exc:
        return {"ok": False, "missing_files": [], "issues": [f"json:{exc}"]}
    issues: list[str] = []
    if data.get("ticket") != "CLOUD-1607":
        issues.append("ticket!=CLOUD-1607")
    if data.get("adr_status") != "Accepted":
        issues.append("adr_status!=Accepted")
    fi = data.get("fs_identity") if isinstance(data.get("fs_identity"), dict) else {}
    if "local" not in (fi.get("wire_values") or []):
        issues.append("wire_values missing local")
    if not fi.get("stamped_at"):
        issues.append("stamped_at missing")
    allow = data.get("allowlist") if isinstance(data.get("allowlist"), dict) else {}
    if allow.get("autonomy_edge_allows_pack_context") is not False:
        issues.append("edge must deny pack_context")
    catalog = data.get("catalog") if isinstance(data.get("catalog"), dict) else {}
    if catalog.get("next_open_28") is not None:
        issues.append(f"catalog.next_open_28!={NEXT_OPEN_28}")
    if catalog.get("CLOUD-1610") != "implemented":
        issues.append("catalog.CLOUD-1610!=implemented")
    if catalog.get("CLOUD-1609") != "implemented":
        issues.append("catalog.CLOUD-1609!=implemented")
    return {
        "ok": not issues,
        "missing_files": [],
        "issues": issues,
        "path": EVIDENCE_REL.as_posix(),
    }


def check_colocate_1608(root: Path) -> dict[str, Any]:
    missing_files = [
        p.as_posix()
        for p in (TICKET_1608_REL, EVIDENCE_1608_REL, ENSURE_REL, ENV_INSTALL_REL, LOCAL_MCP_REL)
        if not (root / p).is_file()
    ]
    ensure = _read(root, ENSURE_REL) if (root / ENSURE_REL).is_file() else ""
    local = _read(root, LOCAL_MCP_REL) if (root / LOCAL_MCP_REL).is_file() else ""
    ticket = _read(root, TICKET_1608_REL) if (root / TICKET_1608_REL).is_file() else ""
    missing_symbols: list[str] = []
    for label, text, sym in (
        ("ensure", ensure, ".symbotree/bin"),
        ("ensure", ensure, "cargo build --release"),
        ("local_mcp", local, '.symbotree" / "bin" / "symbotreed"'),
        ("ticket", ticket, "Implemented"),
        ("ticket", ticket, "ensure_symbotreed"),
    ):
        if sym not in text:
            missing_symbols.append(f"{label}:{sym}")
    try:
        data = (
            json.loads(_read(root, EVIDENCE_1608_REL))
            if (root / EVIDENCE_1608_REL).is_file()
            else {}
        )
    except json.JSONDecodeError as exc:
        return {
            "ok": False,
            "missing_files": missing_files,
            "missing_symbols": [f"evidence_json:{exc}"],
            "path": EVIDENCE_1608_REL.as_posix(),
        }
    if data.get("ticket") != "CLOUD-1608":
        missing_symbols.append("evidence:ticket!=CLOUD-1608")
    if (data.get("catalog") or {}).get("next_open_28") is not None:
        missing_symbols.append(f"evidence:next_open_28!={NEXT_OPEN_28}")
    if (data.get("catalog") or {}).get("CLOUD-1610") != "implemented":
        missing_symbols.append("evidence:CLOUD-1610!=implemented")
    if (data.get("catalog") or {}).get("CLOUD-1609") != "implemented":
        missing_symbols.append("evidence:CLOUD-1609!=implemented")
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": ENSURE_REL.as_posix(),
    }


def check_refuse_on_split_1610(root: Path) -> dict[str, Any]:
    """Prove CLOUD-1610 policy refuse-on-split + evidence recording."""
    missing_files = [
        p.as_posix()
        for p in (
            TICKET_1610_REL,
            EVIDENCE_1610_REL,
            POLICY_REL,
            POLICY_PY_REL,
            CAMPAIGN_EVIDENCE_REL,
        )
        if not (root / p).is_file()
    ]
    ticket = _read(root, TICKET_1610_REL) if (root / TICKET_1610_REL).is_file() else ""
    policy_py = _read(root, POLICY_PY_REL) if (root / POLICY_PY_REL).is_file() else ""
    missing_symbols: list[str] = []
    for label, text, sym in (
        ("ticket", ticket, "Implemented"),
        ("ticket", ticket, "plane_split"),
        ("ticket", ticket, "record_fs_identity_evidence"),
        ("policy_py", policy_py, "fs_identity_plane_split_apply"),
        ("policy_py", policy_py, "record_fs_identity_evidence"),
        ("policy_py", policy_py, "extract_fs_identity_from_mcp_reply"),
    ):
        if sym not in text:
            missing_symbols.append(f"{label}:{sym}")

    evidence_issues: list[str] = []
    artifact = check_policy_artifact(root)
    if not artifact.get("ok"):
        evidence_issues.append(f"policy_artifact:{artifact.get('detail')}")

    try:
        policy = load_platopt_policy(root)
        split = evaluate_apply(
            policy,
            files=["crates/symbotree-parser/src/lib.rs"],
            intents=["i1"],
            components=["parser"],
            classification="bug_fix",
            fs_identity="plane_split",
        )
        if split.get("allowed") is not False:
            evidence_issues.append("evaluate_apply must refuse plane_split")
        elif "hard_deny:fs_identity_plane_split_apply" not in (split.get("reasons") or []):
            evidence_issues.append("missing hard_deny:fs_identity_plane_split_apply")

        missing = evaluate_apply(
            policy,
            files=["crates/symbotree-parser/src/lib.rs"],
            intents=["i1"],
            components=["parser"],
            classification="bug_fix",
        )
        if missing.get("allowed") is not False:
            evidence_issues.append("evaluate_apply must refuse missing fs_identity")

        local_ok = evaluate_apply(
            policy,
            files=["crates/symbotree-parser/src/lib.rs"],
            intents=["i1"],
            components=["parser"],
            classification="bug_fix",
            fs_identity="local",
        )
        if local_ok.get("allowed") is not True:
            evidence_issues.append(f"local apply refused: {local_ok}")
    except (OSError, TypeError, ValueError, json.JSONDecodeError) as exc:
        evidence_issues.append(f"policy_eval:{exc}")

    try:
        ev1610 = (
            json.loads(_read(root, EVIDENCE_1610_REL))
            if (root / EVIDENCE_1610_REL).is_file()
            else {}
        )
    except json.JSONDecodeError as exc:
        return {
            "ok": False,
            "missing_files": missing_files,
            "missing_symbols": missing_symbols,
            "evidence_issues": [f"evidence_json:{exc}"],
            "path": EVIDENCE_1610_REL.as_posix(),
        }
    if ev1610.get("ticket") != "CLOUD-1610":
        evidence_issues.append("evidence:ticket!=CLOUD-1610")
    if (ev1610.get("catalog") or {}).get("next_open_28") is not None:
        evidence_issues.append(f"evidence:next_open_28!={NEXT_OPEN_28}")
    if (ev1610.get("catalog") or {}).get("CLOUD-1609") != "implemented":
        evidence_issues.append("evidence:CLOUD-1609!=implemented")
    fi = ev1610.get("fs_identity") if isinstance(ev1610.get("fs_identity"), dict) else {}
    if "fs_identity" not in fi:
        evidence_issues.append("evidence missing fs_identity block")

    try:
        campaign = (
            json.loads(_read(root, CAMPAIGN_EVIDENCE_REL))
            if (root / CAMPAIGN_EVIDENCE_REL).is_file()
            else {}
        )
    except json.JSONDecodeError as exc:
        evidence_issues.append(f"campaign_json:{exc}")
        campaign = {}
    camp_fi = campaign.get("fs_identity")
    if not isinstance(camp_fi, dict) or "fs_identity" not in camp_fi:
        evidence_issues.append("campaign evidence missing fs_identity")
    if "plane_root_redacted" not in campaign and not (
        isinstance(camp_fi, dict) and camp_fi.get("plane_root_redacted")
    ):
        evidence_issues.append("campaign evidence missing plane_root_redacted")

    # Helper smoke: record_fs_identity_evidence always stamps the block.
    recorded = record_fs_identity_evidence(
        {"ticket": "CLOUD-1610"},
        mcp_reply={
            "fs_identity": "local",
            "plane_root_redacted": "…/workspace",
        },
    )
    if recorded.get("fs_identity", {}).get("fs_identity") != "local":
        evidence_issues.append("record_fs_identity_evidence failed")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": TICKET_1610_REL.as_posix(),
    }


def check_session_1609(root: Path) -> dict[str, Any]:
    """Prove CLOUD-1609 session FS-RPC wiring + evidence."""
    missing_files = [
        p.as_posix()
        for p in (
            TICKET_1609_REL,
            EVIDENCE_1609_REL,
            WORKSPACE_FS_REL,
            REMOTE_MCP_REL,
            VALIDATE_1609_REL,
        )
        if not (root / p).is_file()
    ]
    ticket = _read(root, TICKET_1609_REL) if (root / TICKET_1609_REL).is_file() else ""
    ws_fs = _read(root, WORKSPACE_FS_REL) if (root / WORKSPACE_FS_REL).is_file() else ""
    remote = _read(root, REMOTE_MCP_REL) if (root / REMOTE_MCP_REL).is_file() else ""
    identity = _read(root, FS_RS_REL) if (root / FS_RS_REL).is_file() else ""
    missing_symbols: list[str] = []
    for label, text, sym in (
        ("ticket", ticket, "Implemented"),
        ("ticket", ticket, "workspace.fs"),
        ("ticket", ticket, "SYMBOTREE_WORKSPACE_SESSION"),
        ("workspace_fs", ws_fs, "PathResolver"),
        ("workspace_fs", ws_fs, "write_allowed"),
        ("workspace_fs", ws_fs, "handle_workspace_fs_rpc"),
        ("remote", remote, "tools_call_with_workspace_session"),
        ("remote", remote, "workspace.fs.read"),
        ("identity", identity, "workspace_session"),
    ):
        if sym not in text:
            missing_symbols.append(f"{label}:{sym}")
    evidence_issues: list[str] = []
    try:
        ev = (
            json.loads(_read(root, EVIDENCE_1609_REL))
            if (root / EVIDENCE_1609_REL).is_file()
            else {}
        )
    except json.JSONDecodeError as exc:
        return {
            "ok": False,
            "missing_files": missing_files,
            "missing_symbols": missing_symbols,
            "evidence_issues": [f"evidence_json:{exc}"],
            "path": EVIDENCE_1609_REL.as_posix(),
        }
    if ev.get("ticket") != "CLOUD-1609":
        evidence_issues.append("evidence:ticket!=CLOUD-1609")
    if (ev.get("catalog") or {}).get("CLOUD-1609") != "implemented":
        evidence_issues.append("evidence:CLOUD-1609!=implemented")
    if (ev.get("catalog") or {}).get("next_open_28") is not None:
        evidence_issues.append("evidence:next_open_28!=null")
    if not (ev.get("cloud_1610_policy_intact") is True):
        evidence_issues.append("evidence must keep CLOUD-1610 intact")
    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": TICKET_1609_REL.as_posix(),
    }


async def verify_fs_identity(
    root: Path, ticket_id: str | None = None
) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in FS_IDENTITY_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {
        "adr_accepted": check_adr_accepted(root),
        "daemon_stamp": check_daemon_stamp(root),
        "edge_unchanged": check_edge_unchanged(root),
        "catalog": check_catalog(root),
        "evidence": check_evidence(root),
        "colocate_1608": check_colocate_1608(root),
        "refuse_on_split_1610": check_refuse_on_split_1610(root),
        "session_1609": check_session_1609(root),
    }

    ticket_label = tid or "CLOUD-1609"
    ok = all(bool(c.get("ok")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "ticket": ticket_label,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
