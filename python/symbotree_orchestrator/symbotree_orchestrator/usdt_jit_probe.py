"""Async INSTRUMENT-603 USDT JIT probe verification (LangGraph node helper).

Fans concurrent USDT inject / GC-stability attach checks without blocking the
event loop.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Relative JIT fixtures exercised by INSTRUMENT-603.
JAVA_FIXTURE = "samples/instrument/GcHeavyApp.java"
NODE_FIXTURE = "samples/instrument/gc_heavy_app.js"

#: Chunk labels used when fanning concurrent verification work.
USDT_CHUNKS: list[str] = [
    "decoder_inject",
    "gc_stability",
    "daemon_usdt_mcp",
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

async def dispatch_decoder_inject(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await decoder USDT NOP injection tests (Java + Node.js fixtures)."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    for rel in (JAVA_FIXTURE, NODE_FIXTURE):
        if not (root / rel).is_file():
            return {
                "ok": False,
                "skipped": False,
                "reason": f"missing JIT fixture at {root / rel}",
            }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-decoder",
            "--test",
            "usdt_jit_injection",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def dispatch_gc_stability(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await USDT GC-stability suites (instrument + decoder e2e)."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    instrument = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-instrument",
            "--test",
            "usdt_gc_stability",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    e2e = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-decoder",
            "--test",
            "usdt_gc_e2e",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    ok = bool(instrument.get("ok")) and bool(e2e.get("ok"))
    return {
        "ok": ok,
        "skipped": False,
        "instrument": instrument,
        "decoder_e2e": e2e,
    }

async def dispatch_daemon_usdt_mcp(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the daemon MCP attach_usdt_probes e2e test."""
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
            "attach_usdt_probes_for_java_jit_via_mcp",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def verify_usdt_jit_probe(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan USDT inject / GC-stability / daemon MCP checks concurrently (async)."""
    inject_task = asyncio.create_task(dispatch_decoder_inject(root, timeout_s=timeout_s))
    gc_task = asyncio.create_task(dispatch_gc_stability(root, timeout_s=timeout_s))
    daemon_task = asyncio.create_task(dispatch_daemon_usdt_mcp(root, timeout_s=timeout_s))
    inject, gc, daemon = await asyncio.gather(inject_task, gc_task, daemon_task)

    chunks = {
        "decoder_inject": inject,
        "gc_stability": gc,
        "daemon_usdt_mcp": daemon,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = (not skipped) and all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
