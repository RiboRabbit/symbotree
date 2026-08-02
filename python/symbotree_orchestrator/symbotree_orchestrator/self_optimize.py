"""Async BOOTSTRAP-702 Stage 2 self-optimization verification (LangGraph node).

Fans concurrent bottleneck-detect / shadow-rewrite / Pareto checks through
cargo tests and `symbotree self-optimize` without blocking the event loop.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

SELF_OPTIMIZE_CHUNKS: list[str] = [
    "self_optimize_cli",
    "self_optimize_unit",
    "self_optimize_fixture",
]


def _cargo_available() -> bool:
    return shutil.which("cargo") is not None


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


async def dispatch_self_optimize_cli(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path: self-optimize --inject-inefficient-sort meets ≥15% DoD."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    cache = root / ".symbotree" / "self-optimize-orchestrator.db"
    out_dir = root / ".symbotree" / "self-optimize-artifacts"
    out_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "self-optimize",
        "--inject-inefficient-sort",
        "--bench-n",
        "2048",
        "--bench-iters",
        "8",
        "--binary-dir",
        str(out_dir),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    bottleneck = False
    rewritten = False
    halted = False
    improvement = 0.0
    try:
        doc = json.loads(stdout)
        report = doc.get("report") or doc
        bottleneck = bool(report.get("bottleneck_detected"))
        rewritten = bool(report.get("rewritten"))
        halted = bool(report.get("halted_on_hash_match"))
        improvement = float(report.get("improvement_ratio") or 0.0)
    except (json.JSONDecodeError, TypeError, ValueError):
        pass

    ok = (
        bool(result.get("ok"))
        and bottleneck
        and rewritten
        and halted
        and improvement >= 0.15
    )
    result["ok"] = ok
    result["bottleneck_detected"] = bottleneck
    result["rewritten"] = rewritten
    result["halted_on_hash_match"] = halted
    result["improvement_ratio"] = improvement
    return result


async def dispatch_self_optimize_unit(
    root: Path,
    *,
    timeout_s: float = 1200.0,
) -> dict[str, Any]:
    """Fan the BOOTSTRAP-702 integration suite via cargo test."""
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
        "symbotree-bootstrap",
        "--test",
        "self_optimize",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def dispatch_self_optimize_fixture(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path against samples/bootstrap/inefficient_sort_parser.cpp."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }
    fixture = root / "samples" / "bootstrap" / "inefficient_sort_parser.cpp"
    if not fixture.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing fixture: {fixture}",
        }
    cache = root / ".symbotree" / "self-optimize-fixture.db"
    out_dir = root / ".symbotree" / "self-optimize-fixture-artifacts"
    out_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "self-optimize",
        "--path",
        str(fixture),
        "--bench-n",
        "2048",
        "--bench-iters",
        "8",
        "--binary-dir",
        str(out_dir),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    try:
        doc = json.loads(stdout)
        report = doc.get("report") or doc
        result["ok"] = bool(result.get("ok")) and bool(report.get("ok"))
        result["halted_on_hash_match"] = bool(report.get("halted_on_hash_match"))
        result["improvement_ratio"] = float(report.get("improvement_ratio") or 0.0)
    except (json.JSONDecodeError, TypeError, ValueError):
        pass
    return result


async def verify_self_optimize(root: Path) -> dict[str, Any]:
    """Concurrently verify BOOTSTRAP-702 PGO/Pareto/shadow without blocking."""
    cli_task = asyncio.create_task(dispatch_self_optimize_cli(root))
    unit_task = asyncio.create_task(dispatch_self_optimize_unit(root))
    fixture_task = asyncio.create_task(dispatch_self_optimize_fixture(root))
    cli, unit, fixture = await asyncio.gather(cli_task, unit_task, fixture_task)

    chunks = {
        "self_optimize_cli": cli,
        "self_optimize_unit": unit,
        "self_optimize_fixture": fixture,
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
        "bottleneck_detected": bool(cli.get("bottleneck_detected")),
        "rewritten": bool(cli.get("rewritten")),
        "halted_on_hash_match": bool(cli.get("halted_on_hash_match")),
        "improvement_ratio": float(cli.get("improvement_ratio") or 0.0),
    }
