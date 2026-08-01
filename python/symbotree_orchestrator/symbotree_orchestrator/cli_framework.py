"""Async CLI-1101 unified-framework verification.

Fans `--help`, parse-latency, and invalid-argument fixtures through the
compiled `symbotree` binary without blocking the LangGraph event loop.
Asserts the public subcommand surface (parse / hash / stream / patch / scan)
and the <50ms parse budget from the CLI's own `elapsed_ms` telemetry.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

#: Tiny fixture used for the CLI-1101 parse-latency DoD.
PARSE_LATENCY_FIXTURE = "samples/hello/hello.py"

#: Subcommands that must appear in `symbotree --help` (CLI-1101 DoD).
REQUIRED_HELP_SUBCOMMANDS: list[str] = [
    "parse",
    "hash",
    "stream",
    "patch",
    "scan",
]


def _base_command(binary: str | None) -> list[str] | None:
    if binary is not None:
        return [binary]
    if shutil.which("cargo") is not None:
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


async def _run_cli(
    root: Path,
    args: list[str],
    *,
    timeout_s: float,
) -> dict[str, Any]:
    binary = locate_symbotree_binary(root)
    base = _base_command(binary)
    if base is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
            "args": args,
        }

    cmd = [*base, *args]
    try:
        proc = await asyncio.create_subprocess_exec(
            *cmd,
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
            "cmd": cmd,
            "args": args,
        }

    return {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": cmd,
        "args": args,
        "returncode": proc.returncode,
        "stdout": stdout.decode("utf-8", "replace"),
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
    }


async def dispatch_cli_help(root: Path, *, timeout_s: float = 120.0) -> dict[str, Any]:
    """Await `symbotree --help` and assert the CLI-1101 subcommand surface."""
    result = await _run_cli(root, ["--help"], timeout_s=timeout_s)
    if result.get("skipped"):
        return result

    stdout = result.get("stdout") or ""
    missing = [name for name in REQUIRED_HELP_SUBCOMMANDS if name not in stdout]
    result["missing_subcommands"] = missing
    result["ok"] = bool(result.get("ok")) and not missing
    return result


async def dispatch_cli_parse_latency(
    root: Path,
    *,
    fixture: str = PARSE_LATENCY_FIXTURE,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    """Await `symbotree parse` and assert reported elapsed_ms < 50."""
    # Warm-up invocation (discarded) so cold-start does not dominate.
    await _run_cli(root, ["--format", "json", "parse", fixture], timeout_s=timeout_s)
    result = await _run_cli(
        root, ["--format", "json", "parse", fixture], timeout_s=timeout_s
    )
    if result.get("skipped"):
        return result

    payload: dict[str, Any] = {}
    try:
        payload = json.loads(result.get("stdout") or "")
    except json.JSONDecodeError as exc:
        result["ok"] = False
        result["reason"] = f"parse stdout was not JSON: {exc}"
        return result

    elapsed_ms = payload.get("elapsed_ms")
    result["elapsed_ms"] = elapsed_ms
    result["has_root"] = isinstance(payload.get("root"), dict)
    result["ok"] = (
        bool(result.get("ok"))
        and result["has_root"]
        and isinstance(elapsed_ms, (int, float))
        and float(elapsed_ms) < 50.0
    )
    return result


async def dispatch_cli_invalid_args(
    root: Path, *, timeout_s: float = 60.0
) -> dict[str, Any]:
    """Await an invalid invocation and assert a descriptive non-zero exit."""
    result = await _run_cli(root, ["not-a-real-command"], timeout_s=timeout_s)
    if result.get("skipped"):
        return result

    stderr = (result.get("stderr") or "").lower()
    descriptive = (
        "unrecognized subcommand" in stderr
        or "unexpected argument" in stderr
        or "error" in stderr
    )
    result["descriptive"] = descriptive
    result["ok"] = (result.get("returncode") not in (None, 0)) and descriptive
    return result


async def verify_cli_framework(
    root: Path,
    *,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan CLI-1101 help / parse-latency / invalid-arg checks concurrently."""
    help_task = asyncio.create_task(dispatch_cli_help(root, timeout_s=timeout_s))
    parse_task = asyncio.create_task(
        dispatch_cli_parse_latency(root, timeout_s=timeout_s)
    )
    invalid_task = asyncio.create_task(
        dispatch_cli_invalid_args(root, timeout_s=timeout_s)
    )
    help_r, parse_r, invalid_r = await asyncio.gather(
        help_task, parse_task, invalid_task
    )

    skipped = all(
        bool(r.get("skipped")) for r in (help_r, parse_r, invalid_r) if r is not None
    )
    ok = all(bool(r.get("ok") or r.get("skipped")) for r in (help_r, parse_r, invalid_r))
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": 3,
        "help": help_r,
        "parse_latency": parse_r,
        "invalid_args": invalid_r,
    }
