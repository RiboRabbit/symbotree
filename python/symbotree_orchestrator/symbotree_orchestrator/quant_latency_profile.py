"""Async QUANT-904 eBPF latency-profiling verification (LangGraph node helper).

Fans concurrent probe-attach / HF-simulation / H_node-correlation checks
through cargo tests and `symbotree generate-module --latency-profile`
without blocking the event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: QUANT-904 fixtures — MA crossover gains risk scaffold + latency profile.
MA_CROSSOVER = "samples/quant/ma_crossover.py"

QUANT_LATENCY_PROFILE_CHUNKS: list[str] = [
    "latency_profile_cli",
    "latency_profile_unit",
    "latency_profile_hf",
]


def _cargo_available() -> bool:
    return cargo_available()


async def _run_cmd(
    root: Path,
    args: list[str],
    *,
    timeout_s: float,
) -> dict[str, Any]:
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=root,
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


async def dispatch_latency_profile_cli(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """CLI path: generate-module --latency-profile maps spikes to H_node."""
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
        "--latency-profile",
        MA_CROSSOVER,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    correlated = False
    overhead_ok = False
    pgo_ready = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            profile = item.get("latency_profile") or {}
            if profile.get("hashes_correlated"):
                correlated = True
            if profile.get("overhead_insignificant"):
                overhead_ok = True
            pgo = profile.get("pgo") or {}
            if pgo.get("ready_for_bootstrap_pgo"):
                pgo_ready = True
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and correlated and overhead_ok and pgo_ready
    result["ok"] = ok
    result["hashes_correlated"] = correlated
    result["overhead_insignificant"] = overhead_ok
    result["pgo_ready"] = pgo_ready
    return result


async def dispatch_latency_profile_unit(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """Fan the QUANT-904 integration suite via cargo test."""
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
        "latency_profile",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def dispatch_latency_profile_hf(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """HF fixture: assert probe attach + H_node correlation test name."""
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
        "latency_profile",
        "hf_fixture_probes_map_latency_to_h_node",
        "--",
        "--nocapture",
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    result["ok"] = bool(result.get("ok"))
    return result


async def verify_quant_latency_profile(root: Path) -> dict[str, Any]:
    """Concurrently verify QUANT-904 probe/HF/H_node checks without blocking."""
    cli_task = asyncio.create_task(dispatch_latency_profile_cli(root))
    unit_task = asyncio.create_task(dispatch_latency_profile_unit(root))
    hf_task = asyncio.create_task(dispatch_latency_profile_hf(root))
    cli, unit, hf = await asyncio.gather(cli_task, unit_task, hf_task)

    chunks = {
        "latency_profile_cli": cli,
        "latency_profile_unit": unit,
        "latency_profile_hf": hf,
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
        "hashes_correlated": bool(cli.get("hashes_correlated")),
        "pgo_ready": bool(cli.get("pgo_ready")),
    }
