"""Async AUTONOMY-1505 surgical self-heal / optimize loop (LangGraph node).

Fans concurrent heal/optimize surfaces without blocking the event loop:

* CLI DoD demo (poisoned bug heal + micro-opt under Shadow Graph)
* Stage-4 deny → DECODER-504 O(1) rollback path
* Cargo integration tests for fidelity / durable-main invariants

Consumes AUTONOMY-1504 heal-queue items; never promotes to main (1506).
"""

from __future__ import annotations

import asyncio
import json
import shutil
import tempfile
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

SELF_HEAL_CHUNKS: list[str] = [
    "bug_fix_shadow_surgery",
    "micro_opt_shadow_surgery",
    "stage4_rollback",
    "cargo_self_heal_tests",
]

REQUIRED_SAMPLE_FILES: list[str] = [
    "samples/heal-queue/poisoned_bug.c",
    "samples/heal-queue/known_bug.rs",
    "samples/bootstrap/inefficient_sort_parser.cpp",
]


def _cargo_available() -> bool:
    return shutil.which("cargo") is not None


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


def check_sample_fixtures(root: Path) -> dict[str, Any]:
    missing = [p for p in REQUIRED_SAMPLE_FILES if not (root / p).is_file()]
    return {
        "ok": not missing,
        "skipped": False,
        "missing": missing,
        "present_count": len(REQUIRED_SAMPLE_FILES) - len(missing),
    }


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


async def dispatch_self_heal_dod(
    root: Path,
    *,
    queue_path: Path,
    artifact_dir: Path,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI: self-heal --demo --require-dod (bug heal + micro-opt under Shadow Graph)."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    artifact_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--no-vault",
        "self-heal",
        "--root",
        str(root),
        "--queue",
        str(queue_path),
        "--demo",
        "--shadow-only",
        "true",
        "--smt-gate",
        "true",
        "--bmc",
        "true",
        "--artifact-dir",
        str(artifact_dir),
        "--require-dod",
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    doc: dict[str, Any] = {}
    try:
        doc = json.loads(stdout)
    except json.JSONDecodeError:
        pass
    report = doc.get("report") or {}
    items = report.get("items") or []
    bug = next(
        (
            i
            for i in items
            if i.get("classification") == "bug_fix" and i.get("healed")
        ),
        None,
    )
    opt = next(
        (i for i in items if i.get("classification") == "performance_optimize"),
        None,
    )
    ok = (
        bool(result.get("ok"))
        and bool(report.get("ok"))
        and bool(report.get("durable_main_untouched"))
        and bool(report.get("shadow_only"))
        and bool(bug)
        and bool(bug.get("fidelity_outside_identical"))
        and bool(opt)
        and (bool(opt.get("optimized")) or bool(opt.get("halted_on_hash_match")))
    )
    return {
        "ok": ok,
        "skipped": bool(result.get("skipped")),
        "cmd": args,
        "returncode": result.get("returncode"),
        "stderr": result.get("stderr"),
        "reason": result.get("reason"),
        "healed": report.get("healed"),
        "optimized": report.get("optimized"),
        "durable_main_untouched": report.get("durable_main_untouched"),
        "shadow_only": report.get("shadow_only"),
        "bug_healed": bool(bug),
        "opt_ok": bool(opt)
        and (bool((opt or {}).get("optimized")) or bool((opt or {}).get("halted_on_hash_match"))),
        "report": report,
    }


async def dispatch_self_heal_rollback(
    root: Path,
    *,
    queue_path: Path,
    artifact_dir: Path,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI: self-heal --force-stage4-deny covers DECODER-504 O(1) rollback."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    artifact_dir.mkdir(parents=True, exist_ok=True)
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--no-vault",
        "self-heal",
        "--root",
        str(root),
        "--queue",
        str(queue_path),
        "--demo",
        "--force-stage4-deny",
        "--artifact-dir",
        str(artifact_dir),
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    doc: dict[str, Any] = {}
    try:
        doc = json.loads(stdout)
    except json.JSONDecodeError:
        pass
    report = doc.get("report") or {}
    items = report.get("items") or []
    rolled = [i for i in items if i.get("rollback")]
    rb_ok = any(
        (i.get("rollback") or {}).get("within_5ms")
        and (i.get("rollback") or {}).get("durable_untouched")
        and (i.get("rollback") or {}).get("pointer_reset")
        for i in rolled
    )
    ok = bool(result.get("ok")) and int(report.get("rolled_back") or 0) >= 1 and rb_ok
    return {
        "ok": ok,
        "skipped": bool(result.get("skipped")),
        "cmd": args,
        "returncode": result.get("returncode"),
        "stderr": result.get("stderr"),
        "reason": result.get("reason"),
        "rolled_back": report.get("rolled_back"),
        "rollback_ok": rb_ok,
        "durable_main_untouched": report.get("durable_main_untouched", True),
        "report": report,
    }


async def dispatch_self_heal_cargo_tests(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """Fan the symbotree-bootstrap self_heal integration suite."""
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
        "self_heal",
        "--",
        "--nocapture",
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    return {
        "ok": bool(result.get("ok")),
        "skipped": bool(result.get("skipped")),
        "cmd": args,
        "returncode": result.get("returncode"),
        "stderr": result.get("stderr"),
        "reason": result.get("reason"),
    }


async def verify_self_heal(root: Path) -> dict[str, Any]:
    """Fan AUTONOMY-1505 heal / optimize / rollback checks concurrently."""
    fixtures = await asyncio.to_thread(check_sample_fixtures, root)
    if not fixtures.get("ok"):
        return {
            "ok": False,
            "skipped": False,
            "chunk_count": len(SELF_HEAL_CHUNKS),
            "chunks": {"fixtures": fixtures},
            "detail": f"missing fixtures: {fixtures.get('missing')}",
        }

    with tempfile.TemporaryDirectory(prefix="symbotree-self-heal-") as tmp:
        tmp_path = Path(tmp)
        dod_queue = tmp_path / "dod-queue.json"
        rb_queue = tmp_path / "rollback-queue.json"
        dod_artifacts = tmp_path / "dod-artifacts"
        rb_artifacts = tmp_path / "rb-artifacts"

        dod_task = asyncio.create_task(
            dispatch_self_heal_dod(
                root, queue_path=dod_queue, artifact_dir=dod_artifacts
            )
        )
        rb_task = asyncio.create_task(
            dispatch_self_heal_rollback(
                root, queue_path=rb_queue, artifact_dir=rb_artifacts
            )
        )
        cargo_task = asyncio.create_task(dispatch_self_heal_cargo_tests(root))
        dod, rollback, cargo = await asyncio.gather(dod_task, rb_task, cargo_task)

    chunks = {
        "bug_fix_shadow_surgery": {
            "ok": bool(dod.get("bug_healed")) and bool(dod.get("durable_main_untouched")),
            "healed": dod.get("healed"),
            "skipped": dod.get("skipped"),
        },
        "micro_opt_shadow_surgery": {
            "ok": bool(dod.get("opt_ok")),
            "optimized": dod.get("optimized"),
            "skipped": dod.get("skipped"),
        },
        "stage4_rollback": {
            "ok": bool(rollback.get("ok")),
            "rolled_back": rollback.get("rolled_back"),
            "skipped": rollback.get("skipped"),
        },
        "cargo_self_heal_tests": {
            "ok": bool(cargo.get("ok")),
            "skipped": cargo.get("skipped"),
        },
    }

    skipped = all(bool(c.get("skipped")) for c in (dod, rollback, cargo))
    ok = (not skipped) and all(
        bool(c.get("skipped")) or bool(c.get("ok")) for c in chunks.values()
    ) and bool(dod.get("ok")) and bool(rollback.get("ok"))

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(SELF_HEAL_CHUNKS),
        "chunks": chunks,
        "healed": dod.get("healed"),
        "optimized": dod.get("optimized"),
        "rolled_back": rollback.get("rolled_back"),
        "durable_main_untouched": dod.get("durable_main_untouched"),
        "detail": {
            "dod": {
                "ok": dod.get("ok"),
                "reason": dod.get("reason"),
                "stderr": (dod.get("stderr") or "")[-1500:],
            },
            "rollback": {
                "ok": rollback.get("ok"),
                "reason": rollback.get("reason"),
                "stderr": (rollback.get("stderr") or "")[-1500:],
            },
            "cargo": {
                "ok": cargo.get("ok"),
                "reason": cargo.get("reason"),
                "stderr": (cargo.get("stderr") or "")[-1500:],
            },
        },
    }
