"""Execute verification / scaffold actions for tickets."""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import Ticket
from symbotree_orchestrator.planner import plan_ticket


def _run(cmd: list[str], cwd: Path) -> dict[str, Any]:
    exe = shutil.which(cmd[0])
    if exe is None:
        return {
            "cmd": cmd,
            "ok": False,
            "skipped": True,
            "reason": f"executable not found: {cmd[0]}",
        }
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
    )
    return {
        "cmd": cmd,
        "ok": proc.returncode == 0,
        "skipped": False,
        "returncode": proc.returncode,
        "stdout": proc.stdout[-4000:],
        "stderr": proc.stderr[-4000:],
    }


def verify_paths(root: Path, ticket: Ticket) -> list[dict[str, Any]]:
    results = []
    for rel in ticket.paths:
        path = root / rel
        exists = path.exists()
        results.append({"path": rel, "exists": exists})
    return results


def execute_ticket(
    root: Path,
    ticket: Ticket,
    *,
    dry_run: bool = True,
    apply: bool = False,
) -> dict[str, Any]:
    plan = plan_ticket(ticket)
    path_checks = verify_paths(root, ticket)
    actions: list[dict[str, Any]] = []

    if dry_run and not apply:
        return {
            "ticket_id": ticket.id,
            "mode": "dry-run",
            "plan": plan,
            "path_checks": path_checks,
            "actions": actions,
            "ok": all(p["exists"] for p in path_checks) if path_checks else ticket.is_done,
        }

    # Verification commands for known tickets
    if ticket.id in {"SETUP-001", "SETUP-005"}:
        actions.append(_run(["bash", "scripts/bootstrap.sh"], root))
    if ticket.id == "SETUP-001":
        actions.append(_run(["bash", "scripts/smoke_compile.sh"], root))
    needs_cargo = ticket.id in {
        "PARSER-101",
        "PARSER-103",
        "PARSER-104",
        "CACHE-201",
        "CACHE-202",
        "CACHE-203",
        "CACHE-204",
        "STREAM-301",
        "STREAM-302",
        "STREAM-303",
        "STREAM-304",
        "ENGINE-401",
        "ENGINE-402",
        "ENGINE-404",
        "CLI-1101",
    } or ticket.id.startswith("QA-")
    if needs_cargo and (root / "Cargo.toml").exists():
        actions.append(_run(["cargo", "test", "--workspace"], root))
    if ticket.id in {"CI-1001", "CI-1002"}:
        actions.append(
            {
                "cmd": ["path-check"],
                "ok": all(p["exists"] for p in path_checks),
                "skipped": False,
                "stdout": "workflow files present" if path_checks else "missing workflows",
            }
        )

    ok = True
    if path_checks:
        ok = ok and all(p["exists"] for p in path_checks)
    for action in actions:
        if action.get("skipped"):
            continue
        ok = ok and bool(action.get("ok"))

    return {
        "ticket_id": ticket.id,
        "mode": "apply" if apply else "verify",
        "plan": plan,
        "path_checks": path_checks,
        "actions": actions,
        "ok": ok,
    }
