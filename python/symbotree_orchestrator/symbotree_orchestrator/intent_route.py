"""Async ENGINE-401 structural-intent routing dispatch.

Fans ranked/anchored stream fixtures through `symbotree intent` without
blocking the LangGraph event loop. Asserts that the engine emits abstract
SurgeryIntent values (never raw syntax) and stays inside the VRAM ceiling.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: ENGINE-401 structural-intent fixture (insecure call sites).
INTENT_FIXTURE_FILES: list[str] = [
    "samples/intent/vuln.cpp",
]

DEFAULT_CHUNK_SIZE = 1
DEFAULT_THRESHOLD_PERCENTILE = 40.0
VRAM_HARD_CEILING_BYTES = 24 * 1024 * 1024 * 1024


def _intent_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float,
    backend: str,
    loop_iterations: int | None,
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
    cmd.append("intent")
    cmd.extend(["--backend", backend])
    cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    if loop_iterations is not None:
        cmd.extend(["--loop-iterations", str(loop_iterations)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_intent_route(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    loop_iterations: int | None = None,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Route ranked streams to SurgeryIntent without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to intent-route"}

    binary = locate_symbotree_binary(root)
    cmd = _intent_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        backend=backend,
        loop_iterations=loop_iterations,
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
        "backend": backend,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["total_intents"] = parsed.get("total_intents")
        payload["peak_vram_bytes"] = parsed.get("peak_vram_bytes")
        payload["emitted_syntax"] = parsed.get("emitted_syntax")
        payload["failed"] = parsed.get("failed")
        payload["results"] = parsed.get("results") or []

        has_structural = False
        syntax_leaked = bool(parsed.get("emitted_syntax"))
        for result in payload["results"]:
            intents = result.get("intents") or []
            if result.get("loop"):
                loop = result["loop"]
                intents = (loop.get("last") or {}).get("intents") or []
                peak = int(loop.get("peak_vram_bytes") or 0)
                payload["peak_vram_bytes"] = max(int(payload.get("peak_vram_bytes") or 0), peak)
                if loop.get("oom"):
                    payload["ok"] = False
            for intent in intents:
                op = intent.get("operation") or {}
                blob = json.dumps(op)
                if (
                    "secure_copy" in blob
                    or "secure_alloc" in blob
                    or "risk_guard" in blob
                    or "secure_node" in blob
                ):
                    has_structural = True
                if "strcpy(dst" in blob or "int main" in blob:
                    syntax_leaked = True
                if not intent.get("target_hash"):
                    payload["ok"] = False

        payload["has_structural_intent"] = has_structural
        payload["syntax_leaked"] = syntax_leaked
        peak = int(payload.get("peak_vram_bytes") or 0)
        payload["within_vram_ceiling"] = peak <= VRAM_HARD_CEILING_BYTES
        if syntax_leaked or not payload["within_vram_ceiling"]:
            payload["ok"] = False
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def intent_files_concurrently(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan intent-routing fixtures across concurrently awaited CLI subprocesses."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_intent_route(
                root,
                chunk,
                cache=cache,
                threshold_percentile=threshold_percentile,
                backend=backend,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    total_intents = 0
    peak_vram = 0
    ok = True
    skipped = True
    has_structural = False
    syntax_leaked = False
    within_ceiling = True
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        total_intents += int(result.get("total_intents") or 0)
        peak_vram = max(peak_vram, int(result.get("peak_vram_bytes") or 0))
        has_structural = has_structural or bool(result.get("has_structural_intent"))
        syntax_leaked = syntax_leaked or bool(result.get("syntax_leaked"))
        within_ceiling = within_ceiling and bool(
            result.get("within_vram_ceiling", True) or result.get("skipped")
        )

    return {
        "ok": ok and not syntax_leaked and (skipped or has_structural) and within_ceiling,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "total_intents": total_intents,
        "peak_vram_bytes": peak_vram,
        "has_structural_intent": has_structural,
        "syntax_leaked": syntax_leaked,
        "within_vram_ceiling": within_ceiling,
        "results": results,
    }
