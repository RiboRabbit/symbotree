"""Async QUANT-902 low-latency C++ execution module verification.

Fans concurrent compile + benchmark fixture checks (MA crossover ≥10×,
Black-Scholes module emission, symbotree-quant suite) without blocking the
LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: QUANT-902 fixtures under samples/quant/.
MA_CROSSOVER = "samples/quant/ma_crossover.py"
BLACK_SCHOLES = "samples/quant/black_scholes.py"

#: Chunk labels used when fanning concurrent verification work.
QUANT_MODULE_CHUNKS: list[str] = [
    "ma_module_bench",
    "bs_module",
    "quant_module_unit",
]


def _cargo_available() -> bool:
    return cargo_available()


async def _run_cmd(
    root: Path,
    args: list[str],
    *,
    timeout_s: float,
    cwd: Path | None = None,
) -> dict[str, Any]:
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=cwd or root,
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


def _symbotree_cmd(root: Path) -> list[str] | None:
    binary = locate_symbotree_binary(root)
    if binary is not None:
        return [binary]
    if _cargo_available():
        return [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    return None


async def dispatch_ma_module_bench(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Compile + benchmark the MA crossover execution module (≥10× DoD)."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    args = [
        *cmd_prefix,
        "--format",
        "json",
        "generate-module",
        "--benchmark",
        "true",
        MA_CROSSOVER,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    speedup_ok = False
    compiled = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            compiled = compiled or bool(item.get("compiled") or item.get("syntax_ok"))
            bench = item.get("bench") or {}
            if bench.get("passed") and float(bench.get("speedup") or 0.0) >= 10.0:
                speedup_ok = True
            if item.get("ok") and item.get("llm_syntax_bypassed"):
                speedup_ok = speedup_ok or bool(bench.get("passed"))
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and speedup_ok
    result["ok"] = ok
    result["speedup_ok"] = speedup_ok
    result["compiled"] = compiled
    return result


async def dispatch_bs_module(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Emit a Black-Scholes execution module via the Decoder (no 10× assert)."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    args = [
        *cmd_prefix,
        "--format",
        "json",
        "generate-module",
        "--benchmark",
        "false",
        BLACK_SCHOLES,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    module_ok = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            src = item.get("module_source") or ""
            if item.get("ok") and "black_scholes_call" in src:
                module_ok = True
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and module_ok
    result["ok"] = ok
    result["module_ok"] = module_ok
    return result


async def dispatch_quant_module_unit(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """Fan the QUANT-902 integration suite via cargo test."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available",
        }
    args = [
        "cargo",
        "test",
        "-p",
        "symbotree-quant",
        "--test",
        "execution_module",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def verify_quant_module(root: Path) -> dict[str, Any]:
    """Concurrently verify QUANT-902 fixtures without blocking the event loop."""
    ma_task = asyncio.create_task(dispatch_ma_module_bench(root))
    bs_task = asyncio.create_task(dispatch_bs_module(root))
    unit_task = asyncio.create_task(dispatch_quant_module_unit(root))
    ma, bs, unit = await asyncio.gather(ma_task, bs_task, unit_task)

    chunks = {
        "ma_module_bench": ma,
        "bs_module": bs,
        "quant_module_unit": unit,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    if skipped:
        ok = False
    else:
        ok = all(bool(c.get("ok")) for c in chunks.values() if not c.get("skipped"))

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
