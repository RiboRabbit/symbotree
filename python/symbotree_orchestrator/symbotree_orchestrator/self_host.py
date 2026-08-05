"""Async BOOTSTRAP-703 Stage 3 full self-hosting verification (LangGraph node).

Fans concurrent self-host build / hot-swap / e2e multi-pass checks through
cargo tests and `symbotree self-host` without blocking the event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

SELF_HOST_CHUNKS: list[str] = [
    "self_host_cli",
    "self_host_unit",
    "self_host_fixture",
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


async def dispatch_self_host_cli(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path: self-host --inject-fixture meets Stage 3 DoD."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    cache = root / ".symbotree" / "self-host-orchestrator.db"
    out_dir = root / ".symbotree" / "self-host-artifacts"
    out_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "self-host",
        "--inject-fixture",
        "--multipass-edits",
        "3",
        "--binary-dir",
        str(out_dir),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    host_independent = False
    deterministic = False
    zero_degradation = False
    accuracy = False
    try:
        doc = json.loads(stdout)
        report = doc.get("report") or doc
        host_independent = bool(report.get("host_independent"))
        deterministic = bool(report.get("deterministic_match"))
        zero_degradation = bool(report.get("zero_degradation"))
        accuracy = bool(report.get("parsing_accuracy_ok"))
        result["ok"] = (
            bool(result.get("ok"))
            and bool(report.get("ok"))
            and host_independent
            and deterministic
            and zero_degradation
            and accuracy
        )
    except (json.JSONDecodeError, TypeError, ValueError):
        pass

    result["host_independent"] = host_independent
    result["deterministic_match"] = deterministic
    result["zero_degradation"] = zero_degradation
    result["parsing_accuracy_ok"] = accuracy
    return result


async def dispatch_self_host_unit(
    root: Path,
    *,
    timeout_s: float = 1200.0,
) -> dict[str, Any]:
    """Fan the BOOTSTRAP-703 integration suite via cargo test."""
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
        "self_host",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def dispatch_self_host_fixture(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path against samples/bootstrap/self_host_multipass.cpp."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }
    fixture = root / "samples" / "bootstrap" / "self_host_multipass.cpp"
    if not fixture.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing fixture: {fixture}",
        }
    cache = root / ".symbotree" / "self-host-fixture.db"
    out_dir = root / ".symbotree" / "self-host-fixture-artifacts"
    out_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "self-host",
        "--path",
        str(fixture),
        "--multipass-edits",
        "3",
        "--binary-dir",
        str(out_dir),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    try:
        doc = json.loads(stdout)
        report = doc.get("report") or doc
        result["ok"] = bool(result.get("ok")) and bool(report.get("ok"))
        result["host_independent"] = bool(report.get("host_independent"))
        result["deterministic_match"] = bool(report.get("deterministic_match"))
    except (json.JSONDecodeError, TypeError, ValueError):
        pass
    return result


async def verify_self_host(root: Path) -> dict[str, Any]:
    """Concurrently verify BOOTSTRAP-703 self-host build/hot-swap/e2e."""
    cli_task = asyncio.create_task(dispatch_self_host_cli(root))
    unit_task = asyncio.create_task(dispatch_self_host_unit(root))
    fixture_task = asyncio.create_task(dispatch_self_host_fixture(root))
    cli, unit, fixture = await asyncio.gather(cli_task, unit_task, fixture_task)

    chunks = {
        "self_host_cli": cli,
        "self_host_unit": unit,
        "self_host_fixture": fixture,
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
        "host_independent": bool(cli.get("host_independent")),
        "deterministic_match": bool(cli.get("deterministic_match")),
        "zero_degradation": bool(cli.get("zero_degradation")),
        "parsing_accuracy_ok": bool(cli.get("parsing_accuracy_ok")),
    }
