"""Async Semantic Anchor stream dispatch (STREAM-303).

Fans ASG / rank fixtures through
`symbotree stream --rank --threshold-percentile 99` without blocking the
LangGraph event loop. Asserts that cross-language / memory / risk anchors
survive maximum truncation.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Structurally isolated Go→C++ pointer fixture (STREAM-303 DoD).
ANCHOR_FIXTURE_FILES: list[str] = [
    "samples/anchors/handler.go",
    "samples/anchors/memory.cpp",
]

DEFAULT_CHUNK_SIZE = 2
DEFAULT_THRESHOLD_PERCENTILE = 99.0


def _anchor_stream_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float,
    damping: float,
    threads: int | None,
    no_semantic_anchors: bool,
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
    cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    cmd.extend(["--damping", str(damping)])
    if no_semantic_anchors:
        cmd.append("--no-semantic-anchors")
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_anchor_stream(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    damping: float = 0.85,
    threads: int | None = None,
    no_semantic_anchors: bool = False,
    timeout_s: float = 240.0,
) -> dict[str, Any]:
    """Rank/threshold with Semantic Anchors without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to anchor-stream"}

    binary = locate_symbotree_binary(root)
    cmd = _anchor_stream_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        damping=damping,
        threads=threads,
        no_semantic_anchors=no_semantic_anchors,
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
        "no_semantic_anchors": no_semantic_anchors,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["total_symbols"] = parsed.get("total_symbols")
        payload["total_pre_threshold"] = parsed.get("total_pre_threshold")
        payload["total_anchors"] = parsed.get("total_anchors")
        payload["asg_edge_count"] = parsed.get("asg_edge_count")
        payload["semantic_anchors"] = parsed.get("semantic_anchors")
        payload["ranked"] = parsed.get("ranked")
        payload["failed"] = parsed.get("failed")
        results = parsed.get("results") or []
        payload["results"] = results

        sugar_leaked = False
        has_memory_pointer = False
        has_handler = False
        has_risk_check = False
        punctuation = {"{", "}", ";", "(", ")", ",", "if", "return", "def"}

        for result in results:
            for symbol in result.get("symbols") or []:
                kind = symbol.get("kind") or ""
                op = symbol.get("op") or ""
                name = symbol.get("name") or ""
                is_anchor = bool(symbol.get("is_anchor"))
                if kind in punctuation:
                    sugar_leaked = True
                if is_anchor and name == "AllocateSharedMemory":
                    has_memory_pointer = True
                if is_anchor and (name == "Handler" or op == "anchor"):
                    has_handler = True
                if is_anchor and name == "risk_check":
                    has_risk_check = True

        payload["sugar_leaked"] = sugar_leaked
        payload["has_memory_pointer"] = has_memory_pointer
        payload["has_handler"] = has_handler
        payload["has_risk_check"] = has_risk_check
        pre = int(payload.get("total_pre_threshold") or 0)
        post = int(payload.get("total_symbols") or 0)
        payload["truncated"] = bool(pre > 0 and post < pre)
        payload["anchors_retained"] = bool(has_memory_pointer and has_handler and has_risk_check)
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def anchor_files_concurrently(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    timeout_s: float = 240.0,
) -> dict[str, Any]:
    """Fan anchored-stream fixtures across concurrently awaited CLI subprocesses."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    # Cross-language anchors need the Go+C++ pair in the same CLI invocation
    # so ASG discovery can wire Handler → MemoryPointer before ranking.
    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_anchor_stream(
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
    total_anchors = 0
    ok = True
    skipped = True
    sugar_leaked = False
    has_memory_pointer = False
    has_handler = False
    has_risk_check = False
    truncated = False
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        total_symbols += int(result.get("total_symbols") or 0)
        total_pre_threshold += int(result.get("total_pre_threshold") or 0)
        total_anchors += int(result.get("total_anchors") or 0)
        sugar_leaked = sugar_leaked or bool(result.get("sugar_leaked"))
        has_memory_pointer = has_memory_pointer or bool(result.get("has_memory_pointer"))
        has_handler = has_handler or bool(result.get("has_handler"))
        has_risk_check = has_risk_check or bool(result.get("has_risk_check"))
        truncated = truncated or bool(result.get("truncated"))

    anchors_retained = has_memory_pointer and has_handler and has_risk_check
    return {
        "ok": ok and not sugar_leaked and anchors_retained,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "total_symbols": total_symbols,
        "total_pre_threshold": total_pre_threshold,
        "total_anchors": total_anchors,
        "sugar_leaked": sugar_leaked,
        "has_memory_pointer": has_memory_pointer,
        "has_handler": has_handler,
        "has_risk_check": has_risk_check,
        "anchors_retained": anchors_retained,
        "truncated": truncated,
        "results": results,
    }
