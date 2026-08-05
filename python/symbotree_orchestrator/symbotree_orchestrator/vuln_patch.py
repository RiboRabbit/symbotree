"""Async SECURITY-802 surgical vulnerability-patch verification.

Fans concurrent SQL-injection + buffer/overflow fixture checks (plus the
symbotree-sast vuln_patch suite) without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Representative SECURITY-802 fixture with ≥5 known injection sites.
INJECTION_SUITE = "samples/vuln-patch/injection_suite.c"
SAFE_SIBLING = "samples/vuln-patch/safe_sibling.c"

#: Chunk labels used when fanning concurrent verification work.
VULN_PATCH_CHUNKS: list[str] = [
    "sql_and_buffer_patch",
    "safe_sibling_noop",
    "vuln_unit",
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


async def dispatch_sql_and_buffer_patch(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert SQL + buffer sites are surgically patched with fidelity preserved."""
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
        "vuln-patch",
        "--compile",
        INJECTION_SUITE,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    sql_ok = False
    buffer_ok = False
    fidelity_ok = False
    cleared = False
    llm_bypassed = False
    try:
        doc = json.loads(stdout)
        llm_bypassed = bool(doc.get("llm_syntax_bypassed"))
        results = doc.get("results") or []
        for item in results:
            kinds = item.get("remediation_kinds") or []
            sql_ok = sql_ok or ("parameterized_query" in kinds)
            buffer_ok = buffer_ok or ("secure_copy" in kinds)
            fidelity = item.get("fidelity") or {}
            fidelity_ok = fidelity_ok or bool(fidelity.get("outside_identical"))
            cleared = cleared or bool(item.get("cleared"))
            modified = item.get("modified_source") or ""
            if "keep-me: surrounding comment before SQL" in modified:
                fidelity_ok = True
            if "strcpy(" in modified or "snprintf" in modified:
                buffer_ok = False
                sql_ok = sql_ok and "id=?" in modified
        if results and doc.get("surgery_failed", 1) == 0:
            pass
        else:
            result["ok"] = False
    except (json.JSONDecodeError, TypeError, AttributeError):
        result["ok"] = False
        result["parse_error"] = True

    result["ok"] = (
        bool(result.get("ok")) and sql_ok and buffer_ok and fidelity_ok and cleared and llm_bypassed
    )
    result["sql_ok"] = sql_ok
    result["buffer_ok"] = buffer_ok
    result["fidelity_ok"] = fidelity_ok
    result["cleared"] = cleared
    result["llm_syntax_bypassed"] = llm_bypassed
    return result


async def dispatch_safe_sibling_noop(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert a clean sibling file yields zero patch intents."""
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
        "vuln-patch",
        SAFE_SIBLING,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    noop = False
    try:
        doc = json.loads(stdout)
        results = doc.get("results") or []
        noop = bool(results) and all(
            int(item.get("patched") or item.get("replaced") or 0) == 0
            and int(item.get("findings_before") or 0) == 0
            for item in results
        )
    except (json.JSONDecodeError, TypeError, AttributeError):
        noop = False
    result["ok"] = bool(result.get("ok")) and noop
    result["noop"] = noop
    return result


async def dispatch_vuln_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the symbotree-sast SECURITY-802 vuln_patch integration suite."""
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
            "vuln_patch",
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def verify_vuln_patch(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan SECURITY-802 vulnerability-patch fixture checks concurrently (async)."""
    patch_task = asyncio.create_task(dispatch_sql_and_buffer_patch(root, timeout_s=timeout_s))
    sibling_task = asyncio.create_task(dispatch_safe_sibling_noop(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_vuln_unit(root, timeout_s=timeout_s))
    patch, sibling, unit = await asyncio.gather(patch_task, sibling_task, unit_task)
    chunks = {
        "sql_and_buffer_patch": patch,
        "safe_sibling_noop": sibling,
        "vuln_unit": unit,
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
