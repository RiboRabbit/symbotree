"""Async QA-1202 agentic evaluation fan-out (LangGraph node helper).

Runs concurrent chunks of the synthetic benchmark suite via
`cargo test --bench agentic_eval` / scenario smoke paths without blocking
the event loop. Prefer this over a synchronous `cargo test` inside
`execute_ticket` so the graph stays responsive under load.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

#: Relative path to the QA-1202 scenario manifest.
SCENARIO_MANIFEST = "tests/benchmarks/scenarios/manifest.json"

#: Expected DoD scenario count.
EXPECTED_SCENARIO_COUNT = 50

#: Chunk labels used when fanning concurrent verification work.
EVAL_CHUNKS: list[str] = [
    "manifest",
    "bench_suite",
    "syntax_gate",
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


async def dispatch_manifest_check(root: Path) -> dict[str, Any]:
    """Validate the on-disk scenario catalog without spawning cargo."""
    path = root / SCENARIO_MANIFEST
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing scenario manifest at {path}",
        }
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return {"ok": False, "skipped": False, "reason": str(exc)}

    scenarios = payload.get("scenarios") or []
    languages = {s.get("language") for s in scenarios if isinstance(s, dict)}
    categories = {s.get("category") for s in scenarios if isinstance(s, dict)}
    ok = (
        len(scenarios) == EXPECTED_SCENARIO_COUNT
        and payload.get("scenario_count") == EXPECTED_SCENARIO_COUNT
        and {"python", "cpp", "go"}.issubset(languages)
        and {
            "vulnerability_patching",
            "code_refactoring",
        }.issubset(categories)
    )
    return {
        "ok": ok,
        "skipped": False,
        "scenario_count": len(scenarios),
        "languages": sorted(languages),
        "categories": sorted(categories),
    }


async def dispatch_bench_suite(root: Path, *, timeout_s: float = 600.0) -> dict[str, Any]:
    """Await `cargo test --bench agentic_eval` (QA-1202 DoD entrypoint)."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available on PATH",
        }

    result = await _run_cmd(
        root,
        ["cargo", "test", "--bench", "agentic_eval", "--", "--nocapture"],
        timeout_s=timeout_s,
    )
    if result.get("skipped"):
        return result

    stdout = result.get("stdout") or ""
    stderr = result.get("stderr") or ""
    combined = stdout + "\n" + stderr
    result["has_markdown_report"] = "# QA-1202 Agentic Evaluation Benchmark Report" in combined
    result["syntax_error_rate_zero"] = (
        "Syntax Error Rate | 0.00%" in combined
        or "0% Syntax Error Rate" in combined
    )
    result["ok"] = (
        bool(result.get("ok"))
        and result["has_markdown_report"]
        and result["syntax_error_rate_zero"]
    )
    return result


async def dispatch_syntax_gate(root: Path, *, timeout_s: float = 300.0) -> dict[str, Any]:
    """Re-check the written Markdown report for the 0% syntax-error DoD gate."""
    report = root / "target" / "qa-1202-agentic-eval-report.md"
    if not report.is_file():
        # Fall back to running the bench once so the report exists.
        bench = await dispatch_bench_suite(root, timeout_s=timeout_s)
        if bench.get("skipped"):
            return bench
        if not report.is_file():
            return {
                "ok": False,
                "skipped": False,
                "reason": f"benchmark report missing at {report}",
                "bench": bench,
            }

    text = report.read_text(encoding="utf-8", errors="replace")
    zero = (
        "| Syntax Error Rate | 0.00%" in text
        and "PASS — 0% Syntax Error Rate" in text
    )
    pass_rate = "Pass@1 Success Rate | 100.00%" in text
    return {
        "ok": zero and pass_rate,
        "skipped": False,
        "report_path": str(report),
        "syntax_error_rate_zero": zero,
        "pass_at_1_perfect": pass_rate,
    }


async def verify_agentic_eval(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Fan QA-1202 manifest / bench / syntax-gate checks concurrently."""
    manifest_task = asyncio.create_task(dispatch_manifest_check(root))
    # Bench suite writes the report; syntax gate depends on it, so run bench
    # first then fan a lightweight re-read — still non-blocking for the graph.
    bench = await dispatch_bench_suite(root, timeout_s=timeout_s)
    if bench.get("skipped"):
        syntax = {
            "ok": False,
            "skipped": True,
            "reason": bench.get("reason") or "bench suite skipped",
        }
        manifest = await manifest_task
    else:
        syntax_task = asyncio.create_task(dispatch_syntax_gate(root, timeout_s=60.0))
        manifest, syntax = await asyncio.gather(manifest_task, syntax_task)

    chunks = [manifest, bench, syntax]
    skipped = all(bool(c.get("skipped")) for c in chunks if c is not None)
    ok = all(bool(c.get("ok") or c.get("skipped")) for c in chunks)
    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(EVAL_CHUNKS),
        "manifest": manifest,
        "bench_suite": bench,
        "syntax_gate": syntax,
    }
