"""TINF-3100 LangGraph validation chunks for live bpftime on tinf.

Mirrors MCPOPS-3005: phase-scoped evidence gate. Phase 20 / TINF-310x only;
MCPOPS-3000 phase 19 stays closed independently.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog

LIVEBPF_TICKETS = {
    "TINF-3101",
    "TINF-3102",
    "TINF-3103",
    "TINF-3104",
}

IMPLEMENTED_LIVEBPF = {"TINF-3101", "TINF-3102", "TINF-3103", "TINF-3104"}

EPIC_REL = Path("docs/project-files/12-livebpf/TINF-3100-live-bpftime-on-tinf.md")
TICKET_3101_REL = Path(
    "docs/project-files/12-livebpf/TINF-3101-host-bpftime-bootstrap.md"
)
TICKET_3102_REL = Path(
    "docs/project-files/12-livebpf/TINF-3102-daemon-env-boot-smoke.md"
)
TICKET_3103_REL = Path(
    "docs/project-files/12-livebpf/TINF-3103-mcp-live-probe-attestation.md"
)
EVIDENCE_3103_REL = Path(
    "docs/project-files/12-livebpf/TINF-3103-tinf-evidence.json"
)
TICKET_3104_REL = Path(
    "docs/project-files/12-livebpf/TINF-3104-catalog-evidence-gate.md"
)
N1_REL = Path("docs/project-files/09-tinf/n1.yml")
BOOTSTRAP_REL = Path("scripts/bootstrap_bpftime.sh")
VERIFY_ENV_REL = Path("scripts/verify_bpftime_env.sh")
TICKETS_REL = Path("agents/tickets.yaml")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def _ticket_status_block(tickets: str, ticket_id: str, window: int = 500) -> str:
    needle = f"id: {ticket_id}"
    if needle not in tickets:
        return ""
    start = tickets.index(needle)
    return tickets[start : start + window]


def check_host_bootstrap(root: Path) -> dict[str, Any]:
    """Prove TINF-3101 n1.yml + bootstrap install path."""
    missing_files = [
        p.as_posix()
        for p in (TICKET_3101_REL, N1_REL, BOOTSTRAP_REL, EPIC_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    ticket_doc = (
        _read(root, TICKET_3101_REL) if (root / TICKET_3101_REL).is_file() else ""
    )
    n1 = _read(root, N1_REL) if (root / N1_REL).is_file() else ""
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "bootstrap_bpftime"),
        ("n1", n1, "bootstrap_bpftime.sh"),
        ("n1", n1, "SYMBOTREE_BPFTIME_STRICT"),
        ("n1", n1, "SYMBOTREE_BPFTIME_HOME"),
        ("n1", n1, "submodules"),
        ("epic", epic, "TINF-3101"),
        ("tickets", tickets, "id: TINF-3101"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3101")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3101 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": N1_REL.as_posix(),
    }


def check_daemon_env_smoke(root: Path) -> dict[str, Any]:
    """Prove TINF-3102 PATH / SYMBOTREE_BPFTIME_HOME wiring + boot smoke."""
    missing_files = [
        p.as_posix()
        for p in (
            TICKET_3102_REL,
            N1_REL,
            VERIFY_ENV_REL,
            EPIC_REL,
            TICKETS_REL,
        )
        if not (root / p).is_file()
    ]
    ticket_doc = (
        _read(root, TICKET_3102_REL) if (root / TICKET_3102_REL).is_file() else ""
    )
    n1 = _read(root, N1_REL) if (root / N1_REL).is_file() else ""
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "GITHUB_PATH"),
        ("ticket", ticket_doc, "SYMBOTREE_BPFTIME_HOME"),
        ("n1", n1, "Wire bpftime PATH"),
        ("n1", n1, "GITHUB_PATH"),
        ("n1", n1, "verify_bpftime_env.sh"),
        ("n1", n1, "SYMBOTREE_BPFTIME_HOME"),
        ("epic", epic, "TINF-3102"),
        ("tickets", tickets, "id: TINF-3102"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3102")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3102 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": N1_REL.as_posix(),
    }


def check_live_probe_attested(root: Path) -> dict[str, Any]:
    """Prove TINF-3103 live MCP attestation evidence (inverse of MCPOPS-3004)."""
    missing_files = [
        p.as_posix()
        for p in (
            TICKET_3103_REL,
            EVIDENCE_3103_REL,
            EPIC_REL,
            TICKETS_REL,
            N1_REL,
        )
        if not (root / p).is_file()
    ]
    ticket_doc = (
        _read(root, TICKET_3103_REL) if (root / TICKET_3103_REL).is_file() else ""
    )
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    n1 = _read(root, N1_REL) if (root / N1_REL).is_file() else ""

    evidence_issues: list[str] = []
    evidence: dict[str, Any] = {}
    if (root / EVIDENCE_3103_REL).is_file():
        try:
            evidence = json.loads(_read(root, EVIDENCE_3103_REL))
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
            if probes.get("live") is not True and session.get("live") is not True:
                evidence_issues.append("list_probe_targets.live!=true")
            if (
                probes.get("bpftime_available") is not True
                and session.get("bpftime_available") is not True
            ):
                evidence_issues.append("list_probe_targets.bpftime_available!=true")
            attach = measured.get("attach_bpftime_probes") or {}
            if attach.get("ok") is not True:
                evidence_issues.append("attach_bpftime_probes.ok!=true")
            if attach.get("live") is not True:
                evidence_issues.append("attach_bpftime_probes.live!=true")
            if attach.get("bpftime_available") is not True:
                evidence_issues.append("attach_bpftime_probes.bpftime_available!=true")
            contract = evidence.get("contract") or {}
            when_true = contract.get("when_bpftime_available_true") or {}
            if when_true.get("live") is not True:
                evidence_issues.append("contract.live!=true")
            if when_true.get("bpftime_available") is not True:
                evidence_issues.append("contract.bpftime_available!=true")
            gha = evidence.get("gha_runner_attestation") or {}
            if gha and gha.get("ok") is not True:
                evidence_issues.append("gha_runner_attestation.ok!=true")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "live=true"),
        ("ticket", ticket_doc, "bpftime_available"),
        ("ticket", ticket_doc, "tinf"),
        ("epic", epic, "TINF-3103"),
        ("n1", n1, "TINF-3103"),
        ("n1", n1, "tinf-3103-tinf-evidence"),
        ("tickets", tickets, "id: TINF-3103"),
        ("tickets", tickets, "TINF-3103-tinf-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3103")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3103 status: implemented")

    session = (
        ((evidence.get("tinf_measured") or {}).get("list_probe_targets") or {}).get(
            "session"
        )
        or {}
    )
    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": EVIDENCE_3103_REL.as_posix(),
        "live": session.get("live")
        or ((evidence.get("tinf_measured") or {}).get("list_probe_targets") or {}).get(
            "live"
        ),
        "bpftime_available": session.get("bpftime_available")
        or ((evidence.get("tinf_measured") or {}).get("list_probe_targets") or {}).get(
            "bpftime_available"
        ),
    }


def check_epic_closed(root: Path) -> dict[str, Any]:
    """TINF-3104: all livebpf tickets done and phase 20 next_open is None.

    Phase 19 / MCPOPS-3000 must remain closed; global next_open may later
    point at a successor epic outside phase 20.
    """
    missing_files = [
        p.as_posix()
        for p in (EPIC_REL, TICKET_3104_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    ticket_doc = (
        _read(root, TICKET_3104_REL) if (root / TICKET_3104_REL).is_file() else ""
    )
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    catalog = load_catalog(root)
    next_open = catalog.next_open()
    next_open_id = None if next_open is None else next_open.id
    phase20 = catalog.next_open(20)
    phase20_id = None if phase20 is None else phase20.id
    phase19 = catalog.next_open(19)
    phase19_id = None if phase19 is None else phase19.id

    status_issues: list[str] = []
    statuses: dict[str, str | None] = {}
    for tid in sorted(LIVEBPF_TICKETS):
        ticket = catalog.get(tid)
        status = None if ticket is None else ticket.status
        statuses[tid] = status
        if ticket is None:
            status_issues.append(f"missing:{tid}")
            continue
        if tid in IMPLEMENTED_LIVEBPF and status != "implemented":
            status_issues.append(f"{tid}:expected implemented got {status}")

    required = [
        ("epic", epic, "Complete"),
        ("epic", epic, "TINF-3104"),
        ("epic", epic, "implemented"),
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "next_open"),
        ("ticket", ticket_doc, "host_bootstrap"),
        ("ticket", ticket_doc, "daemon_env_smoke"),
        ("ticket", ticket_doc, "live_probe_attested"),
        ("ticket", ticket_doc, "epic_closed"),
        ("tickets", tickets, "id: TINF-3104"),
        ("tickets", tickets, "livebpf_validate"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3104")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3104 status: implemented")

    if phase20_id is not None:
        status_issues.append(f"catalog.next_open(20)={phase20_id}")
    if phase19_id is not None:
        status_issues.append(f"catalog.next_open(19)={phase19_id}")

    return {
        "ok": not missing_files
        and not missing_symbols
        and not status_issues
        and phase20_id is None
        and phase19_id is None,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "status_issues": status_issues,
        "statuses": statuses,
        "catalog_next_open": next_open_id,
        "catalog_next_open_phase19": phase19_id,
        "catalog_next_open_phase20": phase20_id,
        "path": EPIC_REL.as_posix(),
    }


async def verify_livebpf(root: Path, ticket_id: str | None = None) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in LIVEBPF_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {}
    if tid in ("", "TINF-3101", "TINF-3104"):
        chunks["host_bootstrap"] = check_host_bootstrap(root)

    if tid in ("", "TINF-3102", "TINF-3104"):
        chunks["daemon_env_smoke"] = check_daemon_env_smoke(root)

    if tid in ("", "TINF-3103", "TINF-3104"):
        chunks["live_probe_attested"] = check_live_probe_attested(root)

    if tid in ("", "TINF-3104"):
        chunks["epic_closed"] = check_epic_closed(root)

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
