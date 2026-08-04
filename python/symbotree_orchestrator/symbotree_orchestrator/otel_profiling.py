"""Async OBS-1301 OpenTelemetry / performance-profiling verification.

Fans concurrent parse-and-patch tracing checks without blocking the
LangGraph event loop.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Chunk labels used when fanning concurrent verification work.
OTEL_PROFILING_CHUNKS: list[str] = [
    "cli_json_spans",
    "cli_unit",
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

async def dispatch_cli_json_spans(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the OBS-1301 parse-and-patch JSON span parent/child e2e test."""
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
            "symbotree-cli",
            "--test",
            "cli",
            "obs_1301_json_spans_track_parse_patch_parent_child",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def dispatch_cli_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the broader CLI test suite (preserves CLI-1101/1102 invariants)."""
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
            "symbotree-cli",
            "--test",
            "cli",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def verify_otel_profiling(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan OBS-1301 JSON-span + CLI suite checks concurrently (async)."""
    spans_task = asyncio.create_task(dispatch_cli_json_spans(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_cli_unit(root, timeout_s=timeout_s))
    spans, unit = await asyncio.gather(spans_task, unit_task)

    chunks = {
        "cli_json_spans": spans,
        "cli_unit": unit,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = (not skipped) and all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
