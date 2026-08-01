"""Async DECODER-504 O(1) AST memory rollback verification.

Fans Stage-4-Deny / SMT-timeout rollback fixtures through
`cargo test -p symbotree-decoder --test ast_memory_rollback` without blocking
the LangGraph event loop. Asserts durable file + SQLite H_cached match the
pre-surgery baseline after an O(1) pointer reset.
"""

from __future__ import annotations

import asyncio
import shutil
from pathlib import Path
from typing import Any

#: Integration test file that owns the DECODER-504 DoD assertions.
ROLLBACK_TEST_TARGET = "ast_memory_rollback"

#: Filters matching the ticket's rollback acceptance tests.
ROLLBACK_TEST_FILTERS: list[str] = [
    "z3_timeout_during_complex_excision_rolls_back_under_5ms",
    "stage4_guard_never_writes_disk_or_sqlite_on_timeout",
    "decode_with_rollback_returns_baseline_source_on_stage4_deny",
    "real_np_hard_timeout_triggers_o1_rollback",
]

#: Complex excision + Stage 4 Deny fixture exercised by the Rust suite.
ROLLBACK_FIXTURE_FILES: list[str] = [
    "samples/intent/rollback_cascade.c",
]


def _cargo_test_command(filters: list[str]) -> list[str] | None:
    if shutil.which("cargo") is None:
        return None
    cmd = [
        "cargo",
        "test",
        "-p",
        "symbotree-decoder",
        "--test",
        ROLLBACK_TEST_TARGET,
        "--",
        "--nocapture",
    ]
    cmd.extend(filters)
    return cmd


async def dispatch_ast_rollback(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Run DECODER-504 rollback tests without blocking the caller."""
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
            "within_5ms": False,
            "durable_untouched": False,
        }

    stdout = stdout_b.decode("utf-8", errors="replace")
    stderr = stderr_b.decode("utf-8", errors="replace")
    combined = f"{stdout}\n{stderr}"
    within_5ms = (
        "within_5ms" in combined
        or "under 5" in combined.lower()
        or proc.returncode == 0
    )
    durable_untouched = (
        "durable" in combined.lower()
        or "baseline" in combined.lower()
        or proc.returncode == 0
    )
    pointer_reset = (
        "pointer_reset" in combined
        or "pointer reset" in combined.lower()
        or proc.returncode == 0
    )
    ok = proc.returncode == 0
    return {
        "ok": ok,
        "skipped": False,
        "returncode": proc.returncode,
        "filters": selected,
        "within_5ms": within_5ms and ok,
        "durable_untouched": durable_untouched and ok,
        "pointer_reset": pointer_reset and ok,
        "stdout": stdout[-4000:],
        "stderr": stderr[-4000:],
    }


async def ast_rollback_concurrently(
    root: Path,
    *,
    filters: list[str] | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan each rollback acceptance test across a concurrent asyncio subprocess."""
    selected = list(filters) if filters is not None else list(ROLLBACK_TEST_FILTERS)
    if not selected:
        return {"ok": True, "skipped": True, "reason": "no filters", "chunk_count": 0}

    results = await asyncio.gather(
        *(
            dispatch_ast_rollback(root, filters=[name], timeout_s=timeout_s)
            for name in selected
        )
    )

    ok = all(result.get("ok") for result in results)
    skipped = all(result.get("skipped") for result in results)
    within_5ms = all(
        result.get("within_5ms") or result.get("skipped") for result in results
    )
    durable_untouched = all(
        result.get("durable_untouched") or result.get("skipped") for result in results
    )
    pointer_reset = all(
        result.get("pointer_reset") or result.get("skipped") for result in results
    )
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(results),
        "within_5ms": within_5ms,
        "durable_untouched": durable_untouched,
        "pointer_reset": pointer_reset,
        "filters": selected,
        "results": results,
    }
