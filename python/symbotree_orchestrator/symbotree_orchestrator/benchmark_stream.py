"""Async STREAM-304 token-reduction / TTFT / prompt-cache benchmark dispatch.

Fans the 10-repo enterprise fixture suite through
`symbotree stream --benchmark` without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

#: Ten distinct enterprise-repository stand-ins (STREAM-304 DoD).
BENCHMARK_FIXTURE_FILES: list[str] = [
    "samples/benchmark/r00_payments_ledger/main.cpp",
    "samples/benchmark/r01_risk_gateway/main.cpp",
    "samples/benchmark/r02_order_router/main.cpp",
    "samples/benchmark/r03_inventory_svc/main.py",
    "samples/benchmark/r04_auth_bff/main.js",
    "samples/benchmark/r05_settlement_core/SettlementCore.java",
    "samples/benchmark/r06_market_data/main.rs",
    "samples/benchmark/r07_compliance_rules/main.kt",
    "samples/benchmark/r08_reporting_etl/main.py",
    "samples/benchmark/r09_shared_memory_bridge/main.cpp",
]

DEFAULT_CHUNK_SIZE = 2
DEFAULT_THRESHOLD_PERCENTILE = 80.0
TOKEN_REDUCTION_TARGET = 0.75
PROMPT_CACHE_TARGET = 0.90


def _benchmark_stream_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float | None,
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
    cmd.append("stream")
    cmd.append("--benchmark")
    if threshold_percentile is not None:
        cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_benchmark_stream(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float | None = DEFAULT_THRESHOLD_PERCENTILE,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Benchmark token reduction / TTFT for `files` without blocking."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to benchmark-stream"}

    binary = locate_symbotree_binary(root)
    cmd = _benchmark_stream_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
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
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": cmd,
        "returncode": proc.returncode,
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
        "files": files,
        "threshold_percentile": threshold_percentile,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["failed"] = parsed.get("failed")
        payload["benchmark"] = parsed.get("benchmark")
        token = parsed.get("token_reduction") or {}
        prefill = parsed.get("prefill") or {}
        payload["token_reduction"] = token
        payload["prefill"] = prefill
        payload["reduction_ratio"] = token.get("reduction_ratio")
        payload["prompt_cache_utilization"] = token.get("prompt_cache_utilization")
        payload["meets_reduction_target"] = token.get("meets_reduction_target")
        payload["meets_prompt_cache_target"] = token.get("meets_prompt_cache_target")
        payload["context_loss_errors"] = token.get("context_loss_errors")
        payload["all_accelerated"] = prefill.get("all_accelerated")
        payload["mean_ttft_speedup"] = prefill.get("mean_ttft_speedup")
        payload["fixture_count"] = token.get("fixture_count") or len(files)
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def benchmark_files_concurrently(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float | None = DEFAULT_THRESHOLD_PERCENTILE,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan STREAM-304 fixtures across concurrently awaited CLI subprocesses."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_benchmark_stream(
                root,
                chunk,
                cache=cache,
                threshold_percentile=threshold_percentile,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    ok = True
    skipped = True
    context_loss_errors = 0
    total_source_tokens = 0
    total_stream_tokens = 0
    cache_utils: list[float] = []
    speedups: list[float] = []
    all_accelerated = True
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        context_loss_errors += int(result.get("context_loss_errors") or 0)
        token = result.get("token_reduction") or {}
        total_source_tokens += int(token.get("total_source_tokens") or 0)
        total_stream_tokens += int(token.get("total_ranked_stream_tokens") or 0)
        util = result.get("prompt_cache_utilization")
        if isinstance(util, (int, float)):
            cache_utils.append(float(util))
        speedup = result.get("mean_ttft_speedup")
        if isinstance(speedup, (int, float)):
            speedups.append(float(speedup))
        if result.get("all_accelerated") is False:
            all_accelerated = False
        if result.get("meets_reduction_target") is False:
            ok = False
        if result.get("meets_prompt_cache_target") is False:
            ok = False

    reduction_ratio = (
        0.0
        if total_source_tokens == 0
        else 1.0 - (total_stream_tokens / total_source_tokens)
    )
    prompt_cache_utilization = (
        sum(cache_utils) / len(cache_utils) if cache_utils else 0.0
    )
    mean_ttft_speedup = sum(speedups) / len(speedups) if speedups else 1.0

    return {
        "ok": ok
        and context_loss_errors == 0
        and reduction_ratio + 1e-12 >= TOKEN_REDUCTION_TARGET
        and prompt_cache_utilization + 1e-12 >= PROMPT_CACHE_TARGET
        and (skipped or all_accelerated),
        "skipped": skipped,
        "chunk_count": len(chunks),
        "fixture_count": len(files),
        "total_source_tokens": total_source_tokens,
        "total_ranked_stream_tokens": total_stream_tokens,
        "reduction_ratio": reduction_ratio,
        "prompt_cache_utilization": prompt_cache_utilization,
        "context_loss_errors": context_loss_errors,
        "all_accelerated": all_accelerated,
        "mean_ttft_speedup": mean_ttft_speedup,
        "meets_reduction_target": reduction_ratio + 1e-12 >= TOKEN_REDUCTION_TARGET,
        "meets_prompt_cache_target": prompt_cache_utilization + 1e-12
        >= PROMPT_CACHE_TARGET,
        "results": results,
    }
