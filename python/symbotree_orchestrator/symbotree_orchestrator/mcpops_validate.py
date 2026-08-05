"""MCPOPS-3000 LangGraph validation chunks (noop for other tickets).

cinf / local act CI (MCPOPS-3001/3002) is discontinued. Open work is
tinf-only (3003+).
"""

from __future__ import annotations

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

    # 3003/3004 implementation chunks land with those tickets; until then
    # retirement proof is the active gate.
    if tid in ("MCPOPS-3003", "MCPOPS-3004") and tid not in ("",):
        # Keep skipped=False once retirement chunk exists; ticket-specific
        # chunks open when those tickets are implemented.
        pass

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
