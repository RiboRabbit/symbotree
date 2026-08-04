"""MCPOPS-3000 LangGraph validation chunks (noop for other tickets)."""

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

HEAL_QUEUE_REL = Path("crates/symbotree-bootstrap/src/heal_queue.rs")
LOCAL_CI_REL = Path("crates/symbotree-daemon/src/local_ci.rs")
PLATFORM_REL = Path("crates/symbotree-daemon/src/platform.rs")
MCP_REL = Path("crates/symbotree-daemon/src/mcp.rs")
EPIC_REL = Path("docs/project-files/11-mcpops/MCPOPS-3000-mcp-native-find-heal-verify.md")
TICKET_REL = Path("docs/project-files/11-mcpops/MCPOPS-3001-local-ci-heal-ingest.md")
SAMPLE_REL = Path("samples/heal-queue/local_ci_failure_report.json")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def check_local_ci_heal_ingest(root: Path) -> dict[str, Any]:
    """MCPOPS-3001: local CI failure → heal queue bridge."""
    missing_files = [
        p.as_posix()
        for p in (HEAL_QUEUE_REL, LOCAL_CI_REL, PLATFORM_REL, MCP_REL, EPIC_REL, TICKET_REL, SAMPLE_REL)
        if not (root / p).is_file()
    ]
    heal = _read(root, HEAL_QUEUE_REL) if (root / HEAL_QUEUE_REL).is_file() else ""
    local_ci = _read(root, LOCAL_CI_REL) if (root / LOCAL_CI_REL).is_file() else ""
    platform = _read(root, PLATFORM_REL) if (root / PLATFORM_REL).is_file() else ""
    mcp = _read(root, MCP_REL) if (root / MCP_REL).is_file() else ""
    required = [
        ("heal_queue", heal, "fn ingest_local_ci_failure"),
        ("heal_queue", heal, "fn build_local_ci_failure_report"),
        ("heal_queue", heal, "struct LocalCiFailureInput"),
        ("heal_queue", heal, "LOCAL_CI_FAILURE_REPORT_NAME"),
        ("heal_queue", heal, "local_ci_report"),
        ("local_ci", local_ci, "fn ensure_local_ci_failure_report"),
        ("local_ci", local_ci, "fn write_failure_report"),
        ("local_ci", local_ci, "LOCAL_CI_FAILURE_REPORT_NAME"),
        ("platform", platform, "local_ci_run_id"),
        ("platform", platform, "local_ci_report"),
        ("platform", platform, "ensure_local_ci_failure_report"),
        ("mcp", mcp, "local_ci_run_id"),
        ("mcp", mcp, "local_ci_report"),
        ("mcp", mcp, "MCPOPS-3001"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": HEAL_QUEUE_REL.as_posix(),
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

    chunks: dict[str, Any] = {}
    if tid in ("", "MCPOPS-3001"):
        chunks["local_ci_heal_ingest"] = check_local_ci_heal_ingest(root)

    # Later tickets add chunks here; until then only 3001 is active.
    if tid and tid != "MCPOPS-3001" and tid in MCPOPS_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"chunk not opened yet for {tid}",
            "chunk_count": 0,
            "chunks": {},
            "ticket_id": tid,
        }

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
