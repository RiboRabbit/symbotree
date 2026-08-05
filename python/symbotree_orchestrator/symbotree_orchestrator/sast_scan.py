"""Async CI-1003 differential SAST / SARIF verification.

Fans concurrent fixture checks (unsafe string-execution PR delta + unit
suite) without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Relative fixture path used for the deliberate unsafe string-execution PR.
UNSAFE_EXEC_FIXTURE = "samples/sast/unsafe_exec.c"
SAFE_BASELINE_FIXTURE = "samples/sast/safe_baseline.c"

#: Chunk labels used when fanning concurrent verification work.
SAST_SCAN_CHUNKS: list[str] = [
    "unsafe_exec_sarif",
    "sast_unit",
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


async def dispatch_unsafe_exec_sarif(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Assert the unsafe-exec PR delta fails SAST and emits a SARIF hit."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    import tempfile

    with tempfile.TemporaryDirectory(prefix="sast-ci1003-") as tmp:
        tmp_path = Path(tmp)
        rel = UNSAFE_EXEC_FIXTURE
        staged = tmp_path / rel
        staged.parent.mkdir(parents=True, exist_ok=True)
        baseline_dir = tmp_path / "baseline"
        (baseline_dir / "samples" / "sast").mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / SAFE_BASELINE_FIXTURE, baseline_dir / rel)
        shutil.copy2(root / UNSAFE_EXEC_FIXTURE, staged)
        sarif = tmp_path / "results.sarif"
        cache = tmp_path / "cache.db"

        args = [
            *cmd_prefix,
            "--format",
            "json",
            "--cache",
            str(cache),
            "scan",
            "--baseline-dir",
            str(baseline_dir),
            "--sarif",
            str(sarif),
            "--fail-on-findings",
            rel,
        ]
        result = await _run_cmd(root, args, timeout_s=timeout_s, cwd=tmp_path)

        # DoD: vulnerable pattern must fail the check (non-zero) and emit SARIF.
        failed_as_expected = not result.get("ok")
        sarif_ok = False
        if sarif.is_file():
            try:
                doc = json.loads(sarif.read_text(encoding="utf-8"))
                results = doc["runs"][0]["results"]
                sarif_ok = any(r.get("ruleId") == "cmd-injection" for r in results)
            except (KeyError, IndexError, json.JSONDecodeError, TypeError):
                sarif_ok = False

        stdout = result.get("stdout") or ""
        skipped_siblings = "skipped_unchanged_node_estimate" in stdout
        result["ok"] = failed_as_expected and sarif_ok and skipped_siblings
        result["failed_as_expected"] = failed_as_expected
        result["sarif_ok"] = sarif_ok
        result["skipped_siblings"] = skipped_siblings
        return result


async def dispatch_sast_unit(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Await the symbotree-sast unit + integration suite."""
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
            "--",
            "--nocapture",
        ],
        timeout_s=timeout_s,
    )
    result["ok"] = bool(result.get("ok"))
    return result


async def verify_sast_scan(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan CI-1003 SAST fixture + unit checks concurrently (async)."""
    fixture_task = asyncio.create_task(dispatch_unsafe_exec_sarif(root, timeout_s=timeout_s))
    unit_task = asyncio.create_task(dispatch_sast_unit(root, timeout_s=timeout_s))
    fixture, unit = await asyncio.gather(fixture_task, unit_task)
    chunks = {
        "unsafe_exec_sarif": fixture,
        "sast_unit": unit,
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
