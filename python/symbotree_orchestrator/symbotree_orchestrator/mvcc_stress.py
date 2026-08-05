"""Async MVCC concurrency verification for CACHE-204.

The Compare-And-Swap merge path lives entirely in `crates/symbotree-cache`
(`SharedAstCache` / `AgentReplica`). From the LangGraph orchestrator it is
exercised by awaiting `cargo test` for the dedicated `mvcc_concurrency`
integration suite as an asyncio subprocess -- the same non-blocking pattern
as PARSER-103 `dispatch_parse`, CACHE-202 `differential_scan`, and
CACHE-203 `leak_audit`.

A dedicated CLI stress subcommand would only re-expose the same Rust tests
through another binary; awaiting the test suite keeps the graph event loop
free while still proving the ticket's multi-agent guarantees (zero
SQLITE_BUSY/LOCKED, one-commit/one-reject CAS, 50-agent distinct-subtree
stress) against one shared on-disk cache file created inside those tests.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Integration test file that owns the CACHE-204 DoD assertions.
MVCC_TEST_TARGET = "mvcc_concurrency"

#: Filters matching the ticket's concurrency acceptance tests.
MVCC_TEST_FILTERS: list[str] = [
    "two_agents_same_subtree_one_commit_one_rejection_with_hashes",
    "concurrent_agents_never_surface_sqlite_busy_or_locked",
    "fifty_agents_distinct_subtrees_finish_inside_ticket_window",
]

def _cargo_test_command(filters: list[str]) -> list[str] | None:
    if not cargo_available():
        return None
    cmd = [
        "cargo",
        "test",
        "-p",
        "symbotree-cache",
        "--test",
        MVCC_TEST_TARGET,
        "--",
        "--nocapture",
    ]
    # cargo test's harness ANDs free filters; pass one at a time from the
    # caller when fanning out, or none to run the whole file.
    cmd.extend(filters)
    return cmd

async def dispatch_mvcc_stress(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    """Run CACHE-204 concurrency tests without blocking the caller.

    Never raises for expected failure modes (missing toolchain, non-zero
    exit, timeout); returns a structured result so this is safe to use
    directly as a LangGraph node body.
    """
    selected = list(filters) if filters is not None else []
    cmd = _cargo_test_command(selected)
    if cmd is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo not found on PATH",
            "filters": selected,
        }

    try:
        proc = await asyncio.create_subprocess_exec(
            *cmd,
            cwd=str(root),
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
    except OSError as exc:
        return {
            "ok": False,
            "skipped": True,
            "reason": f"failed to spawn cargo: {exc}",
            "filters": selected,
        }

    try:
        stdout_b, stderr_b = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except TimeoutError:
        proc.kill()
        await proc.communicate()
        return {
            "ok": False,
            "skipped": False,
            "reason": f"cargo test timed out after {timeout_s}s",
            "filters": selected,
            "lock_errors": False,
        }

    stdout = stdout_b.decode("utf-8", errors="replace")
    stderr = stderr_b.decode("utf-8", errors="replace")
    combined = f"{stdout}\n{stderr}"
    lock_errors = (
        "SQLITE_BUSY" in combined
        or "SQLITE_LOCKED" in combined
        or "database is locked" in combined.lower()
        or "database is busy" in combined.lower()
    )
    ok = proc.returncode == 0 and not lock_errors
    return {
        "ok": ok,
        "skipped": False,
        "returncode": proc.returncode,
        "filters": selected,
        "lock_errors": lock_errors,
        "stdout": stdout[-4000:],
        "stderr": stderr[-4000:],
    }

async def stress_mvcc_concurrently(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    """Fan each MVCC acceptance test across a concurrent asyncio subprocess.

    Running the three DoD filters as separate awaited `cargo test`
    invocations mirrors how CACHE-202 fans `symbotree diff` chunks: the
    graph event loop stays responsive, and a single stuck filter cannot
    hide behind a green sibling.
    """
    selected = list(filters) if filters is not None else list(MVCC_TEST_FILTERS)
    if not selected:
        return {"ok": True, "skipped": True, "reason": "no filters", "chunk_count": 0}

    results = await asyncio.gather(
        *(dispatch_mvcc_stress(root, filters=[name], timeout_s=timeout_s) for name in selected)
    )

    ok = all(result.get("ok") for result in results)
    skipped = all(result.get("skipped") for result in results)
    lock_errors = any(result.get("lock_errors") for result in results)
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(results),
        "lock_errors": lock_errors,
        "filters": selected,
        "results": results,
    }
