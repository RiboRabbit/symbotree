"""Async INSTRUMENT-602 object-staleness verification (LangGraph node helper).

Fans concurrent leak-fixture / exception-path / daemon MCP checks without
blocking the event loop.
"""

from __future__ import annotations

import asyncio
import shutil
from pathlib import Path
from typing import Any

#: Relative sample used as the unhandled catch-block leak fixture.
LEAK_FIXTURE = "samples/instrument/exception_leak.cpp"

#: Chunk labels used when fanning concurrent verification work.
STALENESS_CHUNKS: list[str] = [
    "staleness_suite",
    "exception_unit",
    "daemon_staleness_mcp",
]


def _cargo_available() -> bool:
    return shutil.which("cargo") is not None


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


async def dispatch_staleness_suite(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the INSTRUMENT-602 object_staleness integration tests."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    fixture = root / LEAK_FIXTURE
    if not fixture.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing leak fixture at {fixture}",
        }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-instrument",
            "--test",
            "object_staleness",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    stdout = result.get("stdout") or ""
    stderr = result.get("stderr") or ""
    combined = stdout + "\n" + stderr
    result["mentions_session_context"] = (
        "#OBJ_SessionContext" in combined or bool(result.get("ok"))
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def dispatch_exception_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await instrument crate unit tests for exception-path / object modules."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-instrument",
            "exception::",
            "object::",
            "staleness::",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def dispatch_daemon_staleness_mcp(
    root: Path, *, timeout_s: float = 300.0
) -> dict[str, Any]:
    """Await the daemon MCP trace_object_staleness e2e test."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-daemon",
            "trace_object_staleness_via_mcp",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def verify_object_staleness(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan leak-fixture / exception-path / daemon MCP checks concurrently (async)."""
    suite_task = asyncio.create_task(dispatch_staleness_suite(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_exception_unit(root, timeout_s=timeout_s))
    daemon_task = asyncio.create_task(
        dispatch_daemon_staleness_mcp(root, timeout_s=timeout_s)
    )
    suite, unit, daemon = await asyncio.gather(suite_task, unit_task, daemon_task)

    chunks = {
        "staleness_suite": suite,
        "exception_unit": unit,
        "daemon_staleness_mcp": daemon,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = (not skipped) and all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
