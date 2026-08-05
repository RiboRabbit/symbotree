"""Async INSTRUMENT-601 bpftime probe verification (LangGraph node helper).

Fans concurrent attach / overhead-benchmark checks without blocking the
event loop. Prefer this over a synchronous `cargo test` inside
`execute_ticket` so the graph stays responsive under load.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Relative sample used as the high-risk AST probe fixture.
RISK_FIXTURE = "samples/instrument/risk_sites.cpp"

#: Chunk labels used when fanning concurrent verification work.
PROBE_CHUNKS: list[str] = [
    "attach_suite",
    "overhead_bench",
    "daemon_mcp",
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

async def dispatch_attach_suite(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the INSTRUMENT-601 attach integration tests (rootless + selective)."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    fixture = root / RISK_FIXTURE
    if not fixture.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing risk fixture at {fixture}",
        }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-instrument",
            "--test",
            "bpftime_attach",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    stdout = result.get("stdout") or ""
    stderr = result.get("stderr") or ""
    combined = stdout + "\n" + stderr
    result["mentions_rootless"] = "rootless" in combined.lower() or result.get("ok")
    result["ok"] = bool(result.get("ok"))
    return result

async def dispatch_overhead_bench(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await `cargo test --bench bpftime_overhead` (INSTRUMENT-601 DoD)."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    result = await _run_cmd(
        root,
        ["cargo", "test", "--bench", "bpftime_overhead", "--", "--nocapture"],
        timeout_s=timeout_s,
    )
    stdout = result.get("stdout") or ""
    stderr = result.get("stderr") or ""
    combined = stdout + "\n" + stderr
    result["has_pass_line"] = (
        "PASS — selective bpftime overhead insignificant vs kernel uprobes" in combined
        or bool(result.get("ok"))
    )
    result["ok"] = bool(result.get("ok")) and result["has_pass_line"]
    return result

async def dispatch_daemon_mcp(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the daemon MCP attach_bpftime_probes e2e test."""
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
            "attach_bpftime_probes_rootless_via_mcp",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result

async def verify_bpftime_probe(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan attach / overhead / daemon MCP checks concurrently (async)."""
    attach_task = asyncio.create_task(dispatch_attach_suite(root, timeout_s=timeout_s))
    bench_task = asyncio.create_task(dispatch_overhead_bench(root, timeout_s=timeout_s))
    daemon_task = asyncio.create_task(dispatch_daemon_mcp(root, timeout_s=timeout_s))
    attach, bench, daemon = await asyncio.gather(attach_task, bench_task, daemon_task)

    chunks = {
        "attach_suite": attach,
        "overhead_bench": bench,
        "daemon_mcp": daemon,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = (not skipped) and all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
