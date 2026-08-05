"""MCPOPS-3000 LangGraph validation chunks (noop for other tickets).

cinf / local act CI (MCPOPS-3001/3002) is discontinued. Open work is
tinf-only (3003+).
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

MCPOPS_TICKETS = {
    "MCPOPS-3001",
    "MCPOPS-3002",
    "MCPOPS-3003",
    "MCPOPS-3004",
    "MCPOPS-3005",
}

CANCELLED_MCPOPS = {"MCPOPS-3001", "MCPOPS-3002"}

EPIC_REL = Path("docs/project-files/11-mcpops/MCPOPS-3000-mcp-native-find-heal-verify.md")
TICKET_3003_REL = Path(
    "docs/project-files/11-mcpops/MCPOPS-3003-closed-loop-dry-run-tinf.md"
)
EVIDENCE_3003_REL = Path(
    "docs/project-files/11-mcpops/MCPOPS-3003-tinf-evidence.json"
)
TICKET_3004_REL = Path(
    "docs/project-files/11-mcpops/MCPOPS-3004-probe-telemetry-honesty-tinf.md"
)
EVIDENCE_3004_REL = Path(
    "docs/project-files/11-mcpops/MCPOPS-3004-tinf-evidence.json"
)
PLATFORM_REL = Path("crates/symbotree-daemon/src/platform.rs")
DISCONTINUED_REL = Path("docs/project-files/10-ciops/DISCONTINUED.md")
TICKETS_REL = Path("agents/tickets.yaml")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def check_cinf_discontinued(root: Path) -> dict[str, Any]:
    """Prove cinf/local-CI retirement is documented and catalogued."""
    missing_files = [
        p.as_posix()
        for p in (EPIC_REL, DISCONTINUED_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    disc = _read(root, DISCONTINUED_REL) if (root / DISCONTINUED_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    required = [
        ("epic", epic, "tinf"),
        ("epic", epic, "MCPOPS-3003"),
        ("epic", epic, "cancelled"),
        ("discontinued", disc, "DISCONTINUED"),
        ("discontinued", disc, "tinf"),
        ("tickets", tickets, "status: cancelled"),
        ("tickets", tickets, "MCPOPS-3003"),
        ("tickets", tickets, "MCP-native find heal verify on tinf"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": DISCONTINUED_REL.as_posix(),
    }


def check_closed_loop_attested(root: Path) -> dict[str, Any]:
    """Prove MCPOPS-3003 tinf dry_run → list_promote_status attestation."""
    missing_files = [
        p.as_posix()
        for p in (TICKET_3003_REL, EVIDENCE_3003_REL, EPIC_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    ticket_doc = (
        _read(root, TICKET_3003_REL) if (root / TICKET_3003_REL).is_file() else ""
    )
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    evidence_issues: list[str] = []
    evidence: dict[str, Any] = {}
    if (root / EVIDENCE_3003_REL).is_file():
        try:
            evidence = json.loads(_read(root, EVIDENCE_3003_REL))
        except json.JSONDecodeError as exc:
            evidence_issues.append(f"json:{exc}")
        else:
            if evidence.get("ok") is not True:
                evidence_issues.append("evidence.ok!=true")
            if evidence.get("plane") != "tinf":
                evidence_issues.append("evidence.plane!=tinf")
            promote = evidence.get("list_promote_status") or {}
            if promote.get("ok") is not True:
                evidence_issues.append("list_promote_status.ok!=true")
            if promote.get("mode") != "dry-run":
                evidence_issues.append("list_promote_status.mode!=dry-run")
            if promote.get("main_untouched") is not True:
                evidence_issues.append("list_promote_status.main_untouched!=true")
            loop = evidence.get("run_closed_loop") or {}
            if loop.get("ok") is not True:
                evidence_issues.append("run_closed_loop.ok!=true")
            stages = loop.get("stages") or []
            stage_names = {s.get("name") for s in stages if isinstance(s, dict)}
            for required_stage in (
                "analyze",
                "queue",
                "heal",
                "verify",
                "promote",
            ):
                if required_stage not in stage_names:
                    evidence_issues.append(f"missing_stage:{required_stage}")
            if not all(
                isinstance(s, dict) and s.get("ok") is True for s in stages
            ):
                evidence_issues.append("stages_not_all_ok")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "list_promote_status"),
        ("ticket", ticket_doc, "run_closed_loop"),
        ("ticket", ticket_doc, "tinf"),
        ("ticket", ticket_doc, "main_untouched"),
        ("epic", epic, "implemented"),
        ("epic", epic, "MCPOPS-3004"),
        ("tickets", tickets, "id: MCPOPS-3003"),
        ("tickets", tickets, "MCPOPS-3003-tinf-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    # Catalog must mark 3003 implemented (status line near the ticket id).
    if "id: MCPOPS-3003" in tickets:
        block_start = tickets.index("id: MCPOPS-3003")
        block = tickets[block_start : block_start + 400]
        if "status: implemented" not in block:
            missing_symbols.append("tickets:MCPOPS-3003 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": EVIDENCE_3003_REL.as_posix(),
        "promote_mode": (evidence.get("list_promote_status") or {}).get("mode"),
        "main_untouched": (evidence.get("list_promote_status") or {}).get(
            "main_untouched"
        ),
    }


def check_probe_honesty_attested(root: Path) -> dict[str, Any]:
    """Prove MCPOPS-3004 probe/telemetry honesty contract + tinf evidence."""
    missing_files = [
        p.as_posix()
        for p in (
            TICKET_3004_REL,
            EVIDENCE_3004_REL,
            EPIC_REL,
            TICKETS_REL,
            PLATFORM_REL,
        )
        if not (root / p).is_file()
    ]
    ticket_doc = (
        _read(root, TICKET_3004_REL) if (root / TICKET_3004_REL).is_file() else ""
    )
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    platform = _read(root, PLATFORM_REL) if (root / PLATFORM_REL).is_file() else ""

    evidence_issues: list[str] = []
    evidence: dict[str, Any] = {}
    if (root / EVIDENCE_3004_REL).is_file():
        try:
            evidence = json.loads(_read(root, EVIDENCE_3004_REL))
        except json.JSONDecodeError as exc:
            evidence_issues.append(f"json:{exc}")
        else:
            if evidence.get("ok") is not True:
                evidence_issues.append("evidence.ok!=true")
            if evidence.get("plane") != "tinf":
                evidence_issues.append("evidence.plane!=tinf")
            measured = evidence.get("tinf_measured") or {}
            probes = measured.get("list_probe_targets") or {}
            session = probes.get("session") or {}
            if session.get("bpftime_available") is not False:
                evidence_issues.append("tinf session.bpftime_available!=false")
            contract = evidence.get("contract") or {}
            when_false = contract.get("when_bpftime_available_false") or {}
            if when_false.get("live") is not False:
                evidence_issues.append("contract.live!=false")
            if when_false.get("unavailable") is not True:
                evidence_issues.append("contract.unavailable!=true")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "live=false"),
        ("ticket", ticket_doc, "bpftime_available"),
        ("ticket", ticket_doc, "with_probe_honesty"),
        ("ticket", ticket_doc, "tinf"),
        ("epic", epic, "MCPOPS-3005"),
        ("platform", platform, "with_probe_honesty"),
        ("platform", platform, "MCPOPS-3004"),
        ("platform", platform, "bpftime_available"),
        ("tickets", tickets, "id: MCPOPS-3004"),
        ("tickets", tickets, "MCPOPS-3004-tinf-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    if "id: MCPOPS-3004" in tickets:
        block_start = tickets.index("id: MCPOPS-3004")
        block = tickets[block_start : block_start + 500]
        if "status: implemented" not in block:
            missing_symbols.append("tickets:MCPOPS-3004 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": EVIDENCE_3004_REL.as_posix(),
        "bpftime_available": (
            ((evidence.get("tinf_measured") or {}).get("list_probe_targets") or {})
            .get("session")
            or {}
        ).get("bpftime_available"),
        "contract_live": (
            (evidence.get("contract") or {}).get("when_bpftime_available_false") or {}
        ).get("live"),
    }


async def verify_mcpops(root: Path, ticket_id: str | None = None) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in MCPOPS_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    if tid in CANCELLED_MCPOPS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"{tid} cancelled — cinf / local act CI discontinued",
            "chunk_count": 0,
            "chunks": {},
            "ticket_id": tid,
        }

    chunks: dict[str, Any] = {}
    # Always assert retirement docs when validating the epic broadly.
    if tid in ("", "MCPOPS-3003", "MCPOPS-3004", "MCPOPS-3005"):
        chunks["cinf_discontinued"] = check_cinf_discontinued(root)

    if tid in ("", "MCPOPS-3003", "MCPOPS-3005"):
        chunks["closed_loop_attested"] = check_closed_loop_attested(root)

    if tid in ("", "MCPOPS-3004", "MCPOPS-3005"):
        chunks["probe_honesty_attested"] = check_probe_honesty_attested(root)

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
