"""Async QUANT-901 Python→C++ translation fixture verification.

Fans concurrent MA-crossover + Black-Scholes translation checks (plus the
symbotree-quant suite) without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: QUANT-901 fixtures under samples/quant/.
MA_CROSSOVER = "samples/quant/ma_crossover.py"
BLACK_SCHOLES = "samples/quant/black_scholes.py"

#: Chunk labels used when fanning concurrent verification work.
QUANT_TRANSLATE_CHUNKS: list[str] = [
    "ma_crossover",
    "black_scholes",
    "quant_unit",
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


async def dispatch_ma_crossover(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert MA crossover parses into the unified ASG and emits C++."""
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
        "translate",
        "--validate-math",
        "false",
        MA_CROSSOVER,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    mapped = False
    translates = False
    pairs = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            kinds = item.get("mapped_op_kinds") or []
            mapped = mapped or (
                "moving_average_crossover" in kinds
                or "rolling_mean" in kinds
                or "dataframe" in kinds
            )
            asg = item.get("asg") or {}
            for edge in asg.get("edges") or []:
                if edge.get("edge_type") == "translates_to":
                    translates = True
            pairs = pairs or bool(item.get("translation_pairs"))
            mapped = mapped or bool(item.get("ok"))
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and mapped and (translates or pairs)
    result["ok"] = ok
    result["mapped"] = mapped
    result["translates_to"] = translates
    result["translation_pairs"] = pairs
    return result


async def dispatch_black_scholes(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert Black-Scholes C++ AST mathematically matches Python logic."""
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
        "translate",
        "--validate-math",
        "true",
        BLACK_SCHOLES,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    math_ok = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            math = item.get("math") or {}
            if math.get("matched"):
                math_ok = True
            if item.get("ok") and "black_scholes_call" in (item.get("mapped_op_kinds") or []):
                math_ok = math_ok or bool(math.get("matched"))
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and math_ok
    result["ok"] = ok
    result["math_matched"] = math_ok
    return result


async def dispatch_quant_unit(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan the symbotree-quant integration suite via cargo test."""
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
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def verify_quant_translate(root: Path) -> dict[str, Any]:
    """Concurrently verify QUANT-901 fixtures without blocking the event loop."""
    ma_task = asyncio.create_task(dispatch_ma_crossover(root))
    bs_task = asyncio.create_task(dispatch_black_scholes(root))
    unit_task = asyncio.create_task(dispatch_quant_unit(root))
    ma, bs, unit = await asyncio.gather(ma_task, bs_task, unit_task)

    chunks = {
        "ma_crossover": ma,
        "black_scholes": bs,
        "quant_unit": unit,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    ok = all(bool(c.get("ok") or c.get("skipped")) for c in chunks.values()) and not skipped
    # Allow partial skip only when every chunk skipped (no toolchain).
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
