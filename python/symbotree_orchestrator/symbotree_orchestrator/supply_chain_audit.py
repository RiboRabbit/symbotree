"""Async SECURITY-801 supply-chain zero-trust audit verification.

Fans concurrent baseline-vs-update dependency fixture checks (malicious
hidden-shell bump + benign structural refactor + crate unit suite) without
blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Known-safe baseline and mock third-party version bumps.
BASELINE_PKG = "samples/supply-chain/vendor_helpers/v1.0.0"
MALICIOUS_PKG = "samples/supply-chain/vendor_helpers/v1.0.1-malicious"
BENIGN_PKG = "samples/supply-chain/vendor_helpers/v1.0.1-benign"

#: Chunk labels used when fanning concurrent verification work.
SUPPLY_CHAIN_CHUNKS: list[str] = [
    "malicious_blocked",
    "benign_admitted",
    "supply_unit",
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


async def dispatch_malicious_blocked(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert a hidden-shell minor bump is blocked before install admission."""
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
        "supply-audit",
        "--baseline-dir",
        str(root / BASELINE_PKG),
        "--update-dir",
        str(root / MALICIOUS_PKG),
        "--fail-on-attack",
        "true",
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    failed_as_expected = not result.get("ok")
    blocked = False
    has_system = False
    stdout = result.get("stdout") or ""
    try:
        doc = json.loads(stdout)
        blocked = bool(doc.get("blocked")) or doc.get("admission") == "blocked"
        findings = doc.get("unexpected_findings") or []
        has_system = any(
            f.get("matched_name") == "system" and f.get("rule_id") == "cmd-injection"
            for f in findings
        )
    except (json.JSONDecodeError, TypeError, AttributeError):
        blocked = "blocked" in stdout and "system" in stdout
        has_system = "system" in stdout

    result["ok"] = failed_as_expected and blocked and has_system
    result["failed_as_expected"] = failed_as_expected
    result["blocked"] = blocked
    result["has_system"] = has_system
    return result


async def dispatch_benign_admitted(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert a structural-refactor-only bump is admitted (not an attack)."""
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
        "supply-audit",
        "--baseline-dir",
        str(root / BASELINE_PKG),
        "--update-dir",
        str(root / BENIGN_PKG),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    admitted = False
    benign = False
    stdout = result.get("stdout") or ""
    if result.get("ok"):
        try:
            doc = json.loads(stdout)
            admitted = doc.get("admission") == "admitted" and not doc.get("blocked")
            benign = bool(doc.get("benign_structural_changes"))
        except (json.JSONDecodeError, TypeError, AttributeError):
            admitted = "admitted" in stdout
            benign = "benign_structural_changes" in stdout
    result["ok"] = bool(result.get("ok")) and admitted and benign
    result["admitted"] = admitted
    result["benign_structural_changes"] = benign
    return result


async def dispatch_supply_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the symbotree-sast supply-chain integration suite."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    result = await _run_cmd(
        root,
        [
            "cargo",
            "test",
            "-p",
            "symbotree-sast",
            "--test",
            "supply_chain_audit",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def verify_supply_chain_audit(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan SECURITY-801 baseline-vs-update checks concurrently (async)."""
    malicious_task = asyncio.create_task(dispatch_malicious_blocked(root, timeout_s=timeout_s))
    benign_task = asyncio.create_task(dispatch_benign_admitted(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_supply_unit(root, timeout_s=timeout_s))
    malicious, benign, unit = await asyncio.gather(malicious_task, benign_task, unit_task)
    chunks = {
        "malicious_blocked": malicious,
        "benign_admitted": benign,
        "supply_unit": unit,
    }
    skipped = all(chunk.get("skipped") for chunk in chunks.values())
    ok = all(chunk.get("ok") for chunk in chunks.values() if not chunk.get("skipped"))
    if skipped:
        ok = False
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
