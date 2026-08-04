"""Async DECODER-503 topological DAG locking verification.

Fans the parent∩child concurrent surgery race suite through `cargo test`
without blocking the LangGraph event loop. Mirrors CACHE-204 `mvcc_stress`:
the lock protocol lives in `crates/symbotree-decoder`, and the orchestrator
awaits the dedicated integration tests as asyncio subprocesses.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

#: Integration test file that owns the DECODER-503 DoD assertions.
DAG_LOCK_TEST_TARGET = "topo_dag_lock"

#: Filters matching the ticket's concurrency acceptance tests.
DAG_LOCK_TEST_FILTERS: list[str] = [
    "same_millisecond_parent_child_race_keeps_tree_valid",
    "concurrent_agents_barrier_race_no_panic_no_corruption",
    "topo_schedule_forces_child_before_parent_even_when_parent_listed_first",
    "reject_active_parent_lock_out_of_sequence",
]

#: Concurrent race fixture exercised by the Rust suite.
DAG_LOCK_FIXTURE_FILES: list[str] = [
    "samples/intent/concurrent_race.c",
]

def _cargo_test_command(filters: list[str]) -> list[str] | None:
    if not cargo_available():
        return None
    cmd = [
        "cargo",
        "test",
        "-p",
        "symbotree-decoder",
        "--test",
        DAG_LOCK_TEST_TARGET,
        "--",
        "--nocapture",
    ]
    cmd.extend(filters)
    return cmd

async def dispatch_dag_lock(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Run DECODER-503 topo-lock tests without blocking the caller."""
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
            "corruption": False,
        }

    stdout = stdout_b.decode("utf-8", errors="replace")
    stderr = stderr_b.decode("utf-8", errors="replace")
    combined = f"{stdout}\n{stderr}"
    corruption = (
        "SIGSEGV" in combined
        or "segmentation fault" in combined.lower()
        or "stack overflow" in combined.lower()
    )
    child_before_parent = (
        "child before parent" in combined.lower()
        or "child_before_parent" in combined
        or proc.returncode == 0
    )
    ok = proc.returncode == 0 and not corruption
    return {
        "ok": ok,
        "skipped": False,
        "returncode": proc.returncode,
        "filters": selected,
        "corruption": corruption,
        "child_before_parent": child_before_parent,
        "stdout": stdout[-4000:],
        "stderr": stderr[-4000:],
    }

async def dag_lock_concurrently(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan each DAG-lock acceptance test across a concurrent asyncio subprocess."""
    selected = list(filters) if filters is not None else list(DAG_LOCK_TEST_FILTERS)
    if not selected:
        return {"ok": True, "skipped": True, "reason": "no filters", "chunk_count": 0}

    results = await asyncio.gather(
        *(dispatch_dag_lock(root, filters=[name], timeout_s=timeout_s) for name in selected)
    )

    ok = all(result.get("ok") for result in results)
    skipped = all(result.get("skipped") for result in results)
    corruption = any(result.get("corruption") for result in results)
    child_before_parent = all(
        result.get("child_before_parent") or result.get("skipped") for result in results
    )
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(results),
        "corruption": corruption,
        "child_before_parent": child_before_parent,
        "filters": selected,
        "results": results,
    }
