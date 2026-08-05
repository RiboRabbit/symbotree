"""Async BOOTSTRAP-701 Stage 1 host-parse verification (LangGraph node helper).

Fans concurrent self-ingest / parity fixture checks through cargo tests and
`symbotree host-parse --parity` without blocking the event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

HOST_PARSE_CHUNKS: list[str] = [
    "host_parse_cli",
    "host_parse_unit",
    "host_parse_parity_script",
]


def _cargo_available() -> bool:
    return cargo_available()


async def _run_cmd(
    root: Path,
    args: list[str],
    *,
    timeout_s: float,
) -> dict[str, Any]:
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {
            "ok": False,
            "skipped": False,
            "reason": str(exc),
            "cmd": args,
        }

    return {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": args,
        "returncode": proc.returncode,
        "stdout": stdout.decode("utf-8", "replace"),
        "stderr": stderr.decode("utf-8", "replace")[-6000:],
    }


def _symbotree_cmd(root: Path) -> list[str] | None:
    binary = locate_symbotree_binary(root)
    if binary is not None:
        return [binary]
    if _cargo_available():
        return [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    return None


async def dispatch_host_parse_cli(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path: host-parse --parity self-ingests without ERROR nodes."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    cache = root / ".symbotree" / "host-parse-orchestrator.db"
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "host-parse",
        "--root",
        str(root),
        "--parity",
        "true",
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    error_free = False
    parity_ok = False
    functions_mapped = 0
    try:
        doc = json.loads(stdout)
        report = doc.get("report") or doc
        error_free = bool(report.get("error_free"))
        parity_ok = bool(report.get("parity_ok"))
        functions_mapped = int(report.get("functions_mapped") or 0)
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and error_free and parity_ok and functions_mapped > 0
    result["ok"] = ok
    result["error_free"] = error_free
    result["parity_ok"] = parity_ok
    result["functions_mapped"] = functions_mapped
    return result


async def dispatch_host_parse_unit(
    root: Path,
    *,
    timeout_s: float = 1200.0,
) -> dict[str, Any]:
    """Fan the BOOTSTRAP-701 integration suite via cargo test."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available",
        }
    args = [
        "cargo",
        "test",
        "-p",
        "symbotree-bootstrap",
        "--test",
        "host_parse",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def dispatch_host_parse_parity_script(
    root: Path,
    *,
    timeout_s: float = 1200.0,
) -> dict[str, Any]:
    """Execute scripts/host_parse_parity.sh (DoD parity script)."""
    script = root / "scripts" / "host_parse_parity.sh"
    if not script.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing parity script: {script}",
        }
    # The shell script falls back to cargo / a built binary; if neither is
    # available, skip rather than fail the LangGraph fan-out.
    release = root / "target" / "release" / "symbotree"
    debug = root / "target" / "debug" / "symbotree"
    if (
        locate_symbotree_binary(root) is None
        and not release.is_file()
        and not debug.is_file()
        and not _cargo_available()
    ):
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }
    args = ["bash", str(script)]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def verify_host_parse(root: Path) -> dict[str, Any]:
    """Concurrently verify BOOTSTRAP-701 self-ingest/parity without blocking."""
    cli_task = asyncio.create_task(dispatch_host_parse_cli(root))
    unit_task = asyncio.create_task(dispatch_host_parse_unit(root))
    parity_task = asyncio.create_task(dispatch_host_parse_parity_script(root))
    cli, unit, parity = await asyncio.gather(cli_task, unit_task, parity_task)

    chunks = {
        "host_parse_cli": cli,
        "host_parse_unit": unit,
        "host_parse_parity_script": parity,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    if skipped:
        ok = False
    else:
        ok = all(bool(c.get("ok")) for c in chunks.values() if not c.get("skipped"))

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "error_free": bool(cli.get("error_free")),
        "parity_ok": bool(cli.get("parity_ok")),
        "functions_mapped": int(cli.get("functions_mapped") or 0),
    }
