"""Async PageRank-thresholded symbol-stream dispatch (STREAM-302).

Fans fixture graphs through `symbotree stream --rank [--threshold-percentile]`
without blocking the LangGraph event loop. Builds on STREAM-301 serialization;
this module only exercises centrality scoring + dynamic truncation.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Mock application graph + STREAM-301 polyglot fixtures for centrality smoke.
RANK_FIXTURE_FILES: list[str] = [
    "samples/rank/app.cpp",
    "samples/diff/file_A.cpp",
    "samples/hello/hello.py",
]

DEFAULT_CHUNK_SIZE = 1
DEFAULT_THRESHOLD_PERCENTILE = 40.0


def _rank_stream_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float | None,
    damping: float,
    threads: int | None,
) -> list[str] | None:
    if binary is not None:
        cmd = [binary]
    elif cargo_available():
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
    cmd.append("--rank")
    if threshold_percentile is not None:
        cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    cmd.extend(["--damping", str(damping)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_rank_stream(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float | None = DEFAULT_THRESHOLD_PERCENTILE,
    damping: float = 0.85,
    threads: int | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Rank/threshold ASTs for `files` without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to rank-stream"}

    binary = locate_symbotree_binary(root)
    cmd = _rank_stream_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        damping=damping,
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
        payload["total_symbols"] = parsed.get("total_symbols")
        payload["total_pre_threshold"] = parsed.get("total_pre_threshold")
        payload["ranked"] = parsed.get("ranked")
        payload["failed"] = parsed.get("failed")
        results = parsed.get("results") or []
        payload["results"] = results

        sugar_leaked = False
        has_main = False
        has_core_util = False
        orphan_above_main = False
        has_control_flow = False
        punctuation = {"{", "}", ";", "(", ")", ",", "if", "return", "def"}

        for result in results:
            func_scores: dict[str, float] = {}
            for symbol in result.get("symbols") or []:
                kind = symbol.get("kind") or ""
                op = symbol.get("op") or ""
                name = symbol.get("name") or ""
                score = symbol.get("score")
                if kind in punctuation:
                    sugar_leaked = True
                if op in {"if", "return", "loop"}:
                    has_control_flow = True
                if op == "func" and name and isinstance(score, (int, float)):
                    func_scores[name] = float(score)
            if "main" in func_scores:
                has_main = True
            if "core_util" in func_scores:
                has_core_util = True
            if (
                "orphan_helper" in func_scores
                and "main" in func_scores
                and func_scores["orphan_helper"] > func_scores["main"]
            ):
                orphan_above_main = True

        payload["sugar_leaked"] = sugar_leaked
        payload["has_main"] = has_main
        payload["has_core_util"] = has_core_util
        payload["orphan_above_main"] = orphan_above_main
        payload["has_control_flow"] = has_control_flow
        pre = int(payload.get("total_pre_threshold") or 0)
        post = int(payload.get("total_symbols") or 0)
        payload["truncated"] = bool(threshold_percentile is not None and pre > 0 and post < pre)
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def rank_files_concurrently(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float | None = DEFAULT_THRESHOLD_PERCENTILE,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan ranked-stream fixtures across concurrently awaited CLI subprocesses."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_rank_stream(
                root,
                chunk,
                cache=cache,
                threshold_percentile=threshold_percentile,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    total_symbols = 0
    total_pre_threshold = 0
    ok = True
    skipped = True
    sugar_leaked = False
    has_main = False
    has_core_util = False
    orphan_above_main = False
    has_control_flow = False
    truncated = False
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        total_symbols += int(result.get("total_symbols") or 0)
        total_pre_threshold += int(result.get("total_pre_threshold") or 0)
        sugar_leaked = sugar_leaked or bool(result.get("sugar_leaked"))
        has_main = has_main or bool(result.get("has_main"))
        has_core_util = has_core_util or bool(result.get("has_core_util"))
        orphan_above_main = orphan_above_main or bool(result.get("orphan_above_main"))
        has_control_flow = has_control_flow or bool(result.get("has_control_flow"))
        truncated = truncated or bool(result.get("truncated"))

    return {
        "ok": ok and not sugar_leaked and not orphan_above_main,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "total_symbols": total_symbols,
        "total_pre_threshold": total_pre_threshold,
        "sugar_leaked": sugar_leaked,
        "has_main": has_main,
        "has_core_util": has_core_util,
        "orphan_above_main": orphan_above_main,
        "has_control_flow": has_control_flow,
        "truncated": truncated,
        "results": results,
    }
