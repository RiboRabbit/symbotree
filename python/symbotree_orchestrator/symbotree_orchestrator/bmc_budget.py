"""Async ENGINE-403 BMC + 50ms time-budget dispatch.

Fans NP-hard / localized SMT fixtures through
`symbotree intent --smt-gate --inject-np-hard` without blocking the LangGraph
event loop. Asserts timeout denial + Cascading Constraint Fallback (no
decoder admission) and BMC localization (evaluated_global=false).
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

#: ENGINE-403 NP-hard / large-surface fixture for BMC + timeout DoD.
BMC_TIMEOUT_FIXTURE_FILES: list[str] = [
    "samples/intent/np_hard.cpp",
]

#: Sound BMC localization accept path (trade fixture under --smt-gate).
BMC_LOCALIZE_FIXTURE_FILES: list[str] = [
    "samples/intent/np_hard.cpp",
]

DEFAULT_CHUNK_SIZE = 1
DEFAULT_THRESHOLD_PERCENTILE = 40.0
DEFAULT_SMT_BUDGET_MS = 50
SMT_VALIDATION_FAILURE = 2


def _bmc_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float,
    backend: str,
    inject_np_hard: bool,
    smt_budget_ms: int,
    smt_threads: int | None,
    threads: int | None,
) -> list[str] | None:
    if binary is not None:
        cmd = [binary]
    elif shutil.which("cargo") is not None:
        cmd = [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    else:
        return None

    cmd.extend(["--format", "json"])
    if cache is not None:
        cmd.extend(["--cache", cache])
    cmd.append("intent")
    cmd.extend(["--backend", backend])
    cmd.append("--smt-gate")
    cmd.extend(["--smt-budget-ms", str(smt_budget_ms)])
    cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    if inject_np_hard:
        cmd.append("--inject-np-hard")
    if smt_threads is not None:
        cmd.extend(["--smt-threads", str(smt_threads)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_bmc_budget(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    inject_np_hard: bool = True,
    smt_budget_ms: int = DEFAULT_SMT_BUDGET_MS,
    smt_threads: int | None = None,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Run BMC + time-budgeted SMT without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files for BMC budget"}

    binary = locate_symbotree_binary(root)
    cmd = _bmc_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        backend=backend,
        inject_np_hard=inject_np_hard,
        smt_budget_ms=smt_budget_ms,
        smt_threads=smt_threads,
        threads=threads,
    )
    if cmd is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    try:
        proc = await asyncio.create_subprocess_exec(
            *cmd,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {"ok": False, "skipped": False, "reason": str(exc), "cmd": cmd}

    payload: dict[str, Any] = {
        "ok": False,
        "skipped": False,
        "cmd": cmd,
        "returncode": proc.returncode,
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
        "files": files,
        "inject_np_hard": inject_np_hard,
        "smt_budget_ms": smt_budget_ms,
        "threshold_percentile": threshold_percentile,
        "backend": backend,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["total_intents"] = parsed.get("total_intents")
        payload["smt_rejected"] = parsed.get("smt_rejected")
        payload["decoder_admitted_intents"] = parsed.get("decoder_admitted_intents")
        payload["bmc"] = parsed.get("bmc")
        payload["results"] = parsed.get("results") or []

        verdicts: list[str] = []
        decoder_admitted = False
        timed_out = False
        cascading_fallback = False
        evaluated_global = False
        excluded_global = 0
        elapsed_ms = 0
        for result in payload["results"]:
            gate = result.get("gatekeeping") or {}
            verdict = gate.get("verdict")
            if isinstance(verdict, str):
                verdicts.append(verdict)
            if gate.get("decoder_admitted"):
                decoder_admitted = True
            if verdict == "timed_out" or gate.get("sat") == "timeout":
                timed_out = True
            for violation in gate.get("violations") or []:
                if violation == "cascading_constraint_fallback":
                    cascading_fallback = True
                if violation == "smt_timeout":
                    timed_out = True
            bmc = gate.get("bmc") or {}
            scope = bmc.get("scope") or {}
            if scope.get("evaluated_global"):
                evaluated_global = True
            excluded_global = max(
                excluded_global, int(scope.get("excluded_global_symbols") or 0)
            )
            budget = bmc.get("budget") or {}
            elapsed_ms = max(elapsed_ms, int(budget.get("elapsed_ms") or 0))
            if bmc.get("fallback"):
                cascading_fallback = True

        payload["verdicts"] = verdicts
        payload["decoder_admitted"] = decoder_admitted
        payload["timed_out"] = timed_out
        payload["cascading_fallback"] = cascading_fallback
        payload["evaluated_global"] = evaluated_global
        payload["excluded_global_symbols"] = excluded_global
        payload["elapsed_ms"] = elapsed_ms

        if inject_np_hard:
            payload["ok"] = (
                proc.returncode == SMT_VALIDATION_FAILURE
                and timed_out
                and cascading_fallback
                and not decoder_admitted
                and not evaluated_global
                and elapsed_ms >= smt_budget_ms
            )
        else:
            payload["ok"] = (
                proc.returncode == 0
                and any(v == "approved" for v in verdicts)
                and decoder_admitted
                and not evaluated_global
                and excluded_global >= 1
            )
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def bmc_budget_concurrently(
    root: Path,
    *,
    timeout_files: list[str] | None = None,
    localize_files: list[str] | None = None,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    smt_budget_ms: int = DEFAULT_SMT_BUDGET_MS,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan BMC timeout + localization fixtures across concurrent CLI subprocesses."""
    timeout_files = list(timeout_files or BMC_TIMEOUT_FIXTURE_FILES)
    localize_files = list(localize_files or BMC_LOCALIZE_FIXTURE_FILES)

    timeout_chunks = [
        timeout_files[i : i + chunk_size]
        for i in range(0, len(timeout_files), chunk_size)
    ] or [[]]
    localize_chunks = [
        localize_files[i : i + chunk_size]
        for i in range(0, len(localize_files), chunk_size)
    ] or [[]]

    timeout_coros = [
        dispatch_bmc_budget(
            root,
            chunk,
            cache=cache,
            threshold_percentile=threshold_percentile,
            backend=backend,
            inject_np_hard=True,
            smt_budget_ms=smt_budget_ms,
            timeout_s=timeout_s,
        )
        for chunk in timeout_chunks
        if chunk
    ]
    localize_coros = [
        dispatch_bmc_budget(
            root,
            chunk,
            cache=cache,
            threshold_percentile=threshold_percentile,
            backend=backend,
            inject_np_hard=False,
            smt_budget_ms=smt_budget_ms,
            timeout_s=timeout_s,
        )
        for chunk in localize_chunks
        if chunk
    ]

    timeout_results, localize_results = await asyncio.gather(
        asyncio.gather(*timeout_coros) if timeout_coros else asyncio.sleep(0, result=[]),
        asyncio.gather(*localize_coros)
        if localize_coros
        else asyncio.sleep(0, result=[]),
    )

    timeout_ok = (
        all(bool(r.get("ok") or r.get("skipped")) for r in timeout_results)
        if timeout_results
        else True
    )
    localize_ok = (
        all(bool(r.get("ok") or r.get("skipped")) for r in localize_results)
        if localize_results
        else True
    )
    skipped = (not timeout_results and not localize_results) or (
        all(bool(r.get("skipped")) for r in timeout_results + localize_results)
    )
    has_timeout = any(bool(r.get("timed_out")) for r in timeout_results)
    has_fallback = any(bool(r.get("cascading_fallback")) for r in timeout_results)
    has_localized = any(
        (not r.get("evaluated_global")) and int(r.get("excluded_global_symbols") or 0) >= 1
        for r in localize_results
        if not r.get("skipped")
    )

    return {
        "ok": (
            skipped
            or (
                timeout_ok
                and localize_ok
                and (has_timeout or skipped)
                and (has_fallback or skipped)
                and (has_localized or skipped)
            )
        ),
        "skipped": skipped,
        "chunk_count": len(timeout_coros) + len(localize_coros),
        "timeout_ok": timeout_ok,
        "localize_ok": localize_ok,
        "has_timeout": has_timeout,
        "has_fallback": has_fallback,
        "has_localized": has_localized,
        "timeout_results": timeout_results,
        "localize_results": localize_results,
    }
