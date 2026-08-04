"""Async INSTRUMENT-604 lock-free ring-buffer verification (LangGraph node).

Fans concurrent ring-buffer stress / drain / daemon MCP checks without
blocking the event loop.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Chunk labels used when fanning concurrent verification work.
RING_BUFFER_CHUNKS: list[str] = [
    "ring_stress",
    "ring_unit",
    "daemon_ring_mcp",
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

async def dispatch_ring_stress(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the 100k leaks/sec ring-buffer stress test."""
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
            "--test",
            "ring_buffer_telemetry",
            "stress_100k_leaks_per_second_async_drain",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def dispatch_ring_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await ringbuf + Stage4 / staleness wiring unit tests."""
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
            "--test",
            "ring_buffer_telemetry",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def dispatch_daemon_ring_mcp(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the daemon MCP drain_probe_telemetry e2e test."""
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
            "drain_probe_telemetry_via_mcp",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def verify_ring_buffer_telemetry(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan ring stress / unit / daemon MCP checks concurrently (async)."""
    stress_task = asyncio.create_task(dispatch_ring_stress(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_ring_unit(root, timeout_s=timeout_s))
    daemon_task = asyncio.create_task(dispatch_daemon_ring_mcp(root, timeout_s=timeout_s))
    stress, unit, daemon = await asyncio.gather(stress_task, unit_task, daemon_task)

    chunks = {
        "ring_stress": stress,
        "ring_unit": unit,
        "daemon_ring_mcp": daemon,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = (not skipped) and all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
