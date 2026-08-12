"""TINF-3200 LangGraph validation chunks for warm sticky private-plane host.

Phase 26 / TINF-320x only. After PLATOPT-3206, Phase 25 may also be empty —
this gate only requires next_open(26) None and does not reopen Phase 25.
Mirrors livebpf_validate / mcpops_validate epic-gate pattern.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog

WARM_STICKY_TICKETS = {
    "TINF-3201",
    "TINF-3202",
    "TINF-3203",
    "TINF-3204",
    "TINF-3205",
}

IMPLEMENTED_WARM_STICKY = {
    "TINF-3201",
    "TINF-3202",
    "TINF-3203",
    "TINF-3204",
    "TINF-3205",
}

EPIC_REL = Path("docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md")
ADR_REL = Path("docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md")
BOOT_DOC_REL = Path("docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md")
REFRESH_DOC_REL = Path(
    "docs/project-files/09-tinf/TINF-3203-refresh-private-plane-host.md"
)
RUNBOOK_REL = Path("docs/project-files/09-tinf/TINF-3204-sticky-host-runbook.md")
GATE_REL = Path("docs/project-files/09-tinf/TINF-3205-warm-host-catalog-gate.md")
EXAMPLE_REL = Path(
    "docs/project-files/09-tinf/cursor-mcp-sticky-private-plane.json.example"
)
EVIDENCE_REL = Path(
    "docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json"
)
N1_REL = Path("docs/project-files/09-tinf/n1.yml")
BOOT_REL = Path("scripts/bootstrap_sticky_private_plane_host.sh")
REFRESH_REL = Path("scripts/refresh_private_plane_host.sh")
UNIT_REL = Path("deploy/private-plane/symbotreed.service.in")
VALIDATE_BOOT_REL = Path("scripts/validate_sticky_host_bootstrap.sh")
VALIDATE_REFRESH_REL = Path("scripts/validate_refresh_private_plane_host.sh")
VALIDATE_RUNBOOK_REL = Path("scripts/validate_sticky_host_runbook.sh")
VALIDATE_GATE_REL = Path("scripts/validate_warm_sticky_private_plane_host.sh")
ENTRY_REL = Path("scripts/cloud_run_entrypoint.sh")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
TICKETS_REL = Path("agents/tickets.yaml")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def _ticket_status_block(tickets: str, ticket_id: str, window: int = 500) -> str:
    needle = f"id: {ticket_id}"
    if needle not in tickets:
        return ""
    start = tickets.index(needle)
    return tickets[start : start + window]


def check_adr_option_a(root: Path) -> dict[str, Any]:
    """Prove TINF-3201 ADR Option A ratified."""
    missing_files = [
        p.as_posix()
        for p in (ADR_REL, EPIC_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    adr = _read(root, ADR_REL) if (root / ADR_REL).is_file() else ""
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("adr", adr, "Option A"),
        ("adr", adr, "Implemented"),
        ("adr", adr, "GCE"),
        ("adr", adr, "n1"),
        ("epic", epic, "TINF-3201"),
        ("tickets", tickets, "id: TINF-3201"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3201")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3201 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": ADR_REL.as_posix(),
    }


def check_bootstrap_once(root: Path) -> dict[str, Any]:
    """Prove TINF-3202 bootstrap + unit + structural validate."""
    paths = (
        BOOT_DOC_REL,
        BOOT_REL,
        UNIT_REL,
        VALIDATE_BOOT_REL,
        EPIC_REL,
        TICKETS_REL,
    )
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    doc = _read(root, BOOT_DOC_REL) if (root / BOOT_DOC_REL).is_file() else ""
    boot = _read(root, BOOT_REL) if (root / BOOT_REL).is_file() else ""
    unit = _read(root, UNIT_REL) if (root / UNIT_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("doc", doc, "Implemented"),
        ("doc", doc, "bootstrap_sticky_private_plane_host"),
        ("boot", boot, "i-accept-private-all"),
        ("boot", boot, "bootstrap_bpftime"),
        ("boot", boot, "TINF-3202"),
        ("unit", unit, "allow-tools all"),
        ("unit", unit, "SYMBOTREE_BPFTIME_HOME"),
        ("tickets", tickets, "id: TINF-3202"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3202")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3202 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": BOOT_REL.as_posix(),
    }


def check_refresh_path(root: Path) -> dict[str, Any]:
    """Prove TINF-3203 refresh script + evidence schema."""
    paths = (
        REFRESH_DOC_REL,
        REFRESH_REL,
        EVIDENCE_REL,
        VALIDATE_REFRESH_REL,
        EPIC_REL,
        TICKETS_REL,
    )
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    doc = (
        _read(root, REFRESH_DOC_REL) if (root / REFRESH_DOC_REL).is_file() else ""
    )
    refresh = _read(root, REFRESH_REL) if (root / REFRESH_REL).is_file() else ""
    evidence = _read(root, EVIDENCE_REL) if (root / EVIDENCE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("doc", doc, "Implemented"),
        ("doc", doc, "refresh_private_plane_host"),
        ("refresh", refresh, "git fetch"),
        ("refresh", refresh, "cargo build --release"),
        ("refresh", refresh, "bpftime_rebuilt"),
        ("refresh", refresh, "TINF-3203"),
        ("evidence", evidence, "before_sha"),
        ("evidence", evidence, "after_sha"),
        ("evidence", evidence, "refresh_minutes"),
        ("evidence", evidence, "cold_n1_minutes"),
        ("tickets", tickets, "id: TINF-3203"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3203")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3203 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": REFRESH_REL.as_posix(),
    }


def check_runbook_url(root: Path) -> dict[str, Any]:
    """Prove TINF-3204 runbook + MagicDNS + Cursor example."""
    paths = (
        RUNBOOK_REL,
        EXAMPLE_REL,
        VALIDATE_RUNBOOK_REL,
        EPIC_REL,
        TICKETS_REL,
    )
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    runbook = _read(root, RUNBOOK_REL) if (root / RUNBOOK_REL).is_file() else ""
    example = _read(root, EXAMPLE_REL) if (root / EXAMPLE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("runbook", runbook, "Implemented"),
        ("runbook", runbook, "MagicDNS"),
        ("runbook", runbook, "symbotree-sticky"),
        ("runbook", runbook, "8741"),
        ("runbook", runbook, "n1.yml"),
        ("example", example, "symbotree-sticky"),
        ("example", example, "8741"),
        ("example", example, "SYMBOTREE_RPC_TOKEN"),
        ("tickets", tickets, "id: TINF-3204"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3204")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3204 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": RUNBOOK_REL.as_posix(),
    }


def check_n1_escape_hatch(root: Path) -> dict[str, Any]:
    """Prove ephemeral n1.yml mirror retained as cold escape hatch."""
    missing_files = [
        p.as_posix() for p in (N1_REL, EPIC_REL) if not (root / p).is_file()
    ]
    n1 = _read(root, N1_REL) if (root / N1_REL).is_file() else ""
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    gate = _read(root, GATE_REL) if (root / GATE_REL).is_file() else ""

    required = [
        ("n1", n1, "Tailscale"),
        ("n1", n1, "bootstrap_bpftime"),
        ("n1", n1, "8741"),
        ("epic", epic, "n1.yml"),
        ("epic", epic, "escape"),
        ("gate", gate, "n1.yml"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": N1_REL.as_posix(),
    }


def check_edge_unchanged(root: Path) -> dict[str, Any]:
    """Prove public Cloud Run autonomy-edge allowlist unchanged."""
    missing_files = [
        p.as_posix()
        for p in (ENTRY_REL, ALLOW_REL)
        if not (root / p).is_file()
    ]
    entry = _read(root, ENTRY_REL) if (root / ENTRY_REL).is_file() else ""
    allow = _read(root, ALLOW_REL) if (root / ALLOW_REL).is_file() else ""

    missing_symbols: list[str] = []
    if "autonomy-edge" not in entry:
        missing_symbols.append("entry:autonomy-edge")
    if "ALLOW_TOOLS=all" in entry or "allow-tools all" in entry:
        missing_symbols.append("entry:must-not-allow-tools-all")
    if "AUTONOMY_EDGE_TOOLS" not in allow:
        missing_symbols.append("allow:AUTONOMY_EDGE_TOOLS")
    if "EDGE_MUTATOR_DENYLIST" not in allow:
        missing_symbols.append("allow:EDGE_MUTATOR_DENYLIST")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": ENTRY_REL.as_posix(),
    }


def check_epic_closed(root: Path) -> dict[str, Any]:
    """TINF-3205: all warm-sticky tickets done; phase 26 next_open None.

    Phase 25 may be empty after PLATOPT-3206 (L4 epic close). This gate must
    not reopen Phase 25 or Phase 26 — only require Phase 26 closed. Phase 27
    WORLD-3300 / Phase 28 CLOUD-1607 E4 / Phase 47 AGENT-3700 may be open by
    product ask (global next_open WORLD-330* / CLOUD-16* / AGENT-370*).
    """
    missing_files = [
        p.as_posix()
        for p in (EPIC_REL, GATE_REL, VALIDATE_GATE_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    gate = _read(root, GATE_REL) if (root / GATE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    catalog = load_catalog(root)
    next_open = catalog.next_open()
    next_open_id = None if next_open is None else next_open.id
    phase26 = catalog.next_open(26)
    phase26_id = None if phase26 is None else phase26.id
    phase25 = catalog.next_open(25)
    phase25_id = None if phase25 is None else phase25.id

    status_issues: list[str] = []
    statuses: dict[str, str | None] = {}
    for tid in sorted(WARM_STICKY_TICKETS):
        ticket = catalog.get(tid)
        status = None if ticket is None else ticket.status
        statuses[tid] = status
        if ticket is None:
            status_issues.append(f"missing:{tid}")
            continue
        if tid in IMPLEMENTED_WARM_STICKY and status != "implemented":
            status_issues.append(f"{tid}:expected implemented got {status}")

    required = [
        ("epic", epic, "Complete"),
        ("epic", epic, "TINF-3205"),
        ("gate", gate, "Implemented"),
        ("gate", gate, "next_open(26)"),
        ("gate", gate, "adr_option_a"),
        ("gate", gate, "bootstrap_once"),
        ("gate", gate, "refresh_path"),
        ("gate", gate, "runbook_url"),
        ("gate", gate, "n1_escape_hatch"),
        ("gate", gate, "edge_unchanged"),
        ("gate", gate, "epic_closed"),
        ("tickets", tickets, "id: TINF-3205"),
        ("tickets", tickets, "warm_sticky_validate"),
        ("tickets", tickets, "validate_warm_sticky_private_plane_host"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "TINF-3205")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:TINF-3205 status: implemented")

    # Phase 26 must stay closed. Phase 25 is emptied by PLATOPT-3206 (do not
    # require a frozen Phase 25 ticket). Global next_open may be None once
    # Phase 25 is also complete.
    if phase26_id is not None:
        status_issues.append(f"catalog.next_open(26)={phase26_id}")
    # Reject any attempt to reopen Phase 26 work under a new id.
    if phase25_id is not None and str(phase25_id).startswith("TINF-"):
        status_issues.append(
            f"catalog.next_open(25)={phase25_id} (must not reopen TINF in Phase 25)"
        )

    return {
        "ok": not missing_files
        and not missing_symbols
        and not status_issues
        and phase26_id is None,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "status_issues": status_issues,
        "statuses": statuses,
        "catalog_next_open": next_open_id,
        "catalog_next_open_phase25": phase25_id,
        "catalog_next_open_phase26": phase26_id,
        "path": EPIC_REL.as_posix(),
    }


async def verify_warm_sticky(
    root: Path, ticket_id: str | None = None
) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in WARM_STICKY_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {}
    if tid in ("", "TINF-3201", "TINF-3205"):
        chunks["adr_option_a"] = check_adr_option_a(root)

    if tid in ("", "TINF-3202", "TINF-3205"):
        chunks["bootstrap_once"] = check_bootstrap_once(root)

    if tid in ("", "TINF-3203", "TINF-3205"):
        chunks["refresh_path"] = check_refresh_path(root)

    if tid in ("", "TINF-3204", "TINF-3205"):
        chunks["runbook_url"] = check_runbook_url(root)

    if tid in ("", "TINF-3205"):
        chunks["n1_escape_hatch"] = check_n1_escape_hatch(root)
        chunks["edge_unchanged"] = check_edge_unchanged(root)
        chunks["epic_closed"] = check_epic_closed(root)

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
