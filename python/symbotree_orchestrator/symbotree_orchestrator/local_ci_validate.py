"""CIOPS local-CI LangGraph validation — discontinued with cinf.

Historical CIOPS-2700..2900 tickets now assert that local-act / ci-ops
sources are gone from the daemon (tinf-only plane).
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

LOCAL_CI_TICKETS = {
    "CIOPS-2701",
    "CIOPS-2702",
    "CIOPS-2703",
    "CIOPS-2704",
    "CIOPS-2705",
    "CIOPS-2706",
    "CIOPS-2801",
    "CIOPS-2901",
    "CIOPS-2902",
}

REMOVED_PATHS = [
    Path("crates/symbotree-daemon/src/local_ci.rs"),
    Path("crates/symbotree-daemon/src/local_ci_capacity.rs"),
    Path("crates/symbotree-daemon/src/local_ci_runner.rs"),
    Path("crates/symbotree-daemon/src/local_ci_workspace.rs"),
    Path("crates/symbotree-daemon/src/ci_ops.rs"),
    Path("scripts/smoke_local_ci_mcp.py"),
    Path("scripts/smoke_ciops_mcp.py"),
]

DISCONTINUED_REL = Path("docs/project-files/10-ciops/DISCONTINUED.md")


def check_local_ci_removed(root: Path) -> dict[str, Any]:
    still_present = [p.as_posix() for p in REMOVED_PATHS if (root / p).exists()]
    disc = root / DISCONTINUED_REL
    disc_ok = disc.is_file() and "DISCONTINUED" in disc.read_text(encoding="utf-8", errors="replace")
    allowlist = root / "crates/symbotree-daemon/src/allowlist.rs"
    allow_text = allowlist.read_text(encoding="utf-8", errors="replace") if allowlist.is_file() else ""
    mcp = root / "crates/symbotree-daemon/src/mcp.rs"
    mcp_text = mcp.read_text(encoding="utf-8", errors="replace") if mcp.is_file() else ""
    leaked_tools = [
        name
        for name in (
            "run_local_ci",
            "dispatch_workflow",
            "get_local_ci_capacity",
            "list_workflow_runs",
        )
        if name in mcp_text
    ]
    return {
        "ok": not still_present and disc_ok and "ci-ops" in allow_text and not leaked_tools,
        "still_present": still_present,
        "discontinued_doc": disc_ok,
        "leaked_mcp_tools": leaked_tools,
        "path": DISCONTINUED_REL.as_posix(),
    }


async def verify_local_ci(root: Path, ticket_id: str | None = None) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in LOCAL_CI_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunk = check_local_ci_removed(root)
    return {
        "ok": bool(chunk.get("ok")),
        "skipped": False,
        "ticket_id": tid or None,
        "reason": "cinf / local act CI discontinued — assert sources removed",
        "chunk_count": 1,
        "chunks": {"local_ci_removed": chunk},
    }
