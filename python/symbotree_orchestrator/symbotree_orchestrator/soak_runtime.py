"""Async AUTONOMY-1501 soak-deploy validation (LangGraph node).

Fans concurrent soak workflow-schema, validate-script, and short smoke
checks without blocking the event loop. Live multi-hour Actions soaks stay
in `.github/workflows/soak-deploy.yml`; this node exercises the dry-run /
CI-smoke surfaces (`scripts/validate_soak_pipeline.sh`).
"""

from __future__ import annotations

import asyncio
import os
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

SOAK_RUNTIME_CHUNKS: list[str] = [
    "workflow_schema",
    "validate_script",
    "smoke_soak",
]

#: Short CI smoke duration used by the LangGraph apply-mode soak check.
SMOKE_DURATION_SECONDS = 20
DEFAULT_SOAK_MINUTES = 300

def _cargo_available() -> bool:
    return cargo_available()

def _check_workflow_schema(root: Path) -> dict[str, Any]:
    path = root / ".github" / "workflows" / "soak-deploy.yml"
    release = root / ".github" / "workflows" / "release.yml"
    dockerfile = root / "Dockerfile"
    runtime = root / "scripts" / "soak_runtime.sh"
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {path}",
        }
    text = path.read_text(encoding="utf-8")
    rel = release.read_text(encoding="utf-8") if release.is_file() else ""
    df = dockerfile.read_text(encoding="utf-8") if dockerfile.is_file() else ""
    sh = runtime.read_text(encoding="utf-8") if runtime.is_file() else ""
    required = {
        "workflow_dispatch": "workflow_dispatch" in text,
        "workflow_call": "workflow_call" in text,
        "soak_minutes_input": "soak_minutes" in text,
        "default_5h": "default: 300" in text or "default: '300'" in text,
        "inject_crash": "inject_crash" in text,
        "upload_artifact": "actions/upload-artifact" in text,
        "soak_runtime_script": "soak_runtime.sh" in text,
        "ghcr_or_image_ref": "ghcr.io" in text or "image_ref" in text,
        "ci1004_release_present": "ghcr.io" in rel and "symbotreed" in rel,
        "dockerfile_ships_daemon": "symbotreed" in df and "ENTRYPOINT" in df,
        "telemetry_jsonl": "telemetry.jsonl" in sh,
        "summary_json": "summary.json" in sh,
        "restart_recover": "restart" in sh and "inject-crash" in sh,
    }
    missing = [name for name, ok in required.items() if not ok]
    default_minutes_ok = bool(re.search(r"default:\s*300\b", text))
    return {
        "ok": not missing and default_minutes_ok,
        "skipped": False,
        "required": required,
        "missing": missing,
        "default_soak_minutes": DEFAULT_SOAK_MINUTES,
        "default_minutes_ok": default_minutes_ok,
    }

async def dispatch_workflow_schema(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    """Validate soak-deploy.yml invariants (CPU-bound; off the event loop)."""
    del timeout_s
    return await asyncio.to_thread(_check_workflow_schema, root)

async def dispatch_validate_script(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    """Confirm validate_soak_pipeline.sh exists and is executable structural."""
    del timeout_s
    script = root / "scripts" / "validate_soak_pipeline.sh"

    def _check() -> dict[str, Any]:
        if not script.is_file():
            return {
                "ok": False,
                "skipped": False,
                "reason": f"missing {script}",
            }
        text = script.read_text(encoding="utf-8")
        checks = {
            "mentions_autonomy_1501": "AUTONOMY-1501" in text,
            "calls_soak_runtime": "soak_runtime.sh" in text,
            "assert_summary": "summary.json" in text,
            "assert_telemetry": "telemetry.jsonl" in text,
            "inject_crash": "--inject-crash" in text,
            "skip_soak_flag": "--skip-soak" in text,
        }
        missing = [name for name, ok in checks.items() if not ok]
        return {
            "ok": not missing,
            "skipped": False,
            "checks": checks,
            "missing": missing,
            "script": str(script),
        }

    return await asyncio.to_thread(_check)

async def dispatch_smoke_soak(
    root: Path,
    *,
    timeout_s: float = 600.0,
    duration_seconds: int = SMOKE_DURATION_SECONDS,
) -> dict[str, Any]:
    """Run the short soak smoke via validate_soak_pipeline.sh."""
    script = root / "scripts" / "validate_soak_pipeline.sh"
    if not script.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {script}",
        }
    if not _cargo_available():
        # Fall back to structural-only validation when cargo is unavailable.
        args = ["bash", str(script), "--skip-soak"]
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
            "skipped": True,
            "reason": "cargo is not available; structural --skip-soak only",
            "cmd": args,
            "returncode": proc.returncode,
            "stdout": stdout.decode("utf-8", "replace")[-8000:],
            "stderr": stderr.decode("utf-8", "replace")[-6000:],
        }

    artifact_dir = root / "artifacts" / "soak-langgraph"
    args = [
        "bash",
        str(script),
        "--duration-seconds",
        str(duration_seconds),
        "--artifact-dir",
        str(artifact_dir),
    ]
    env = {
        **os.environ,
        "SOAK_DURATION_SECONDS": str(duration_seconds),
        "SOAK_ARTIFACT_DIR": str(artifact_dir),
    }
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
            env=env,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {
            "ok": False,
            "skipped": False,
            "reason": str(exc),
            "cmd": args,
        }

    out = stdout.decode("utf-8", "replace")
    err = stderr.decode("utf-8", "replace")[-6000:]
    summary_path = artifact_dir / "summary.json"
    summary: dict[str, Any] | None = None
    if summary_path.is_file():
        try:
            import json

            summary = json.loads(summary_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            summary = None
    return {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": args,
        "returncode": proc.returncode,
        "stdout": out[-8000:],
        "stderr": err,
        "duration_seconds": duration_seconds,
        "artifact_dir": str(artifact_dir),
        "summary": summary,
    }

async def verify_soak_runtime(root: Path) -> dict[str, Any]:
    """Concurrently verify AUTONOMY-1501 soak deploy / smoke surfaces."""
    workflow_task = asyncio.create_task(dispatch_workflow_schema(root))
    validate_task = asyncio.create_task(dispatch_validate_script(root))
    smoke_task = asyncio.create_task(dispatch_smoke_soak(root))
    workflow, validate, smoke = await asyncio.gather(workflow_task, validate_task, smoke_task)

    chunks = {
        "workflow_schema": workflow,
        "validate_script": validate,
        "smoke_soak": smoke,
    }
    structural_ok = bool(workflow.get("ok")) and bool(validate.get("ok"))
    smoke_skipped = bool(smoke.get("skipped"))
    if smoke_skipped:
        ok = structural_ok
    else:
        ok = structural_ok and bool(smoke.get("ok"))

    return {
        "ok": ok,
        "skipped": smoke_skipped and not structural_ok,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "default_soak_minutes": DEFAULT_SOAK_MINUTES,
        "smoke_duration_seconds": SMOKE_DURATION_SECONDS,
        "structural_ok": structural_ok,
        "smoke_ok": bool(smoke.get("ok")),
        "smoke_skipped": smoke_skipped,
    }
