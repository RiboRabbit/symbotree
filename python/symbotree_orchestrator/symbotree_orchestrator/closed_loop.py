"""Async AUTONOMY-1506 closed-loop promote verification (LangGraph node).

Fans concurrent analyze/queue/heal/verify/promote surfaces without blocking
the event loop:

* CI/SAST/soak gate surface + validate_closed_loop_pipeline.sh structural checks
* CLI dry-run (plan-only)
* CLI apply sandbox (PR artifacts; no force-push main)
* CLI apply + force-regression (clean rollback)

Consumes AUTONOMY-1502 remote MCP + AUTONOMY-1505 shadow heal; never mutates
main silently.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.platopt_policy import check_policy_artifact
from symbotree_orchestrator.toolchain import cargo_available

CLOSED_LOOP_CHUNKS: list[str] = [
    "gate_surface",
    "dry_run_plan",
    "apply_sandbox",
    "rollback_regression",
]

REQUIRED_DOCS: list[str] = [
    "docs/project-files/05-autonomy-ops/closed-loop-promote.md",
]

REQUIRED_WORKFLOWS: list[str] = [
    ".github/workflows/ci.yml",
    ".github/workflows/sast-scan.yml",
    ".github/workflows/soak-deploy.yml",
    ".github/workflows/closed-loop-promote.yml",
]

# Active product CI lives on CircleCI; GHA workflow files are retained as
# structural markers / emergency manual dispatch only.
CIRCLECI_CONFIG_REL = ".circleci/config.yml"


def _cargo_available() -> bool:
    return cargo_available()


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


def check_gate_surface(root: Path) -> dict[str, Any]:
    missing_wf = [p for p in REQUIRED_WORKFLOWS if not (root / p).is_file()]
    missing_docs = [p for p in REQUIRED_DOCS if not (root / p).is_file()]
    script = root / "scripts" / "validate_closed_loop_pipeline.sh"
    ci = (
        (root / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        if (root / ".github/workflows/ci.yml").is_file()
        else ""
    )
    circle = (
        (root / CIRCLECI_CONFIG_REL).read_text(encoding="utf-8")
        if (root / CIRCLECI_CONFIG_REL).is_file()
        else ""
    )
    ci_surface = f"{ci}\n{circle}"
    sast = (
        (root / ".github/workflows/sast-scan.yml").read_text(encoding="utf-8")
        if (root / ".github/workflows/sast-scan.yml").is_file()
        else ""
    )
    sast_surface = f"{sast}\n{circle}"
    platopt = check_policy_artifact(root)
    checks = {
        "ci_fmt": "cargo fmt" in ci_surface or "Format" in ci_surface,
        "ci_clippy": "clippy" in ci_surface,
        "ci_test": "cargo test" in ci_surface,
        "sast_workflow": "sast" in sast_surface.lower() or "SARIF" in sast_surface,
        "circleci_config": (root / CIRCLECI_CONFIG_REL).is_file(),
        "validate_script": script.is_file(),
        "dress_rehearsal_doc": not missing_docs,
        "closed_loop_workflow": (root / ".github/workflows/closed-loop-promote.yml").is_file(),
        # PLATOPT-3205: blast-radius policy must be present before apply-sandbox.
        "platopt_policy": bool(platopt.get("ok")),
    }
    missing = [name for name, ok in checks.items() if not ok]
    return {
        "ok": not missing_wf and not missing and not missing_docs,
        "skipped": False,
        "checks": checks,
        "platopt_policy": platopt,
        "missing": missing,
        "missing_workflows": missing_wf,
        "missing_docs": missing_docs,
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


async def dispatch_gate_surface(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    del timeout_s
    return await asyncio.to_thread(check_gate_surface, root)


async def dispatch_closed_loop_cli(
    root: Path,
    *,
    apply: bool,
    force_regression: bool = False,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI: closed-loop --demo --require-dod [--apply] [--force-regression]."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    import tempfile

    with tempfile.TemporaryDirectory(prefix="symbotree-closed-loop-") as tmp:
        tmp_path = Path(tmp)
        queue = tmp_path / "heal-queue.json"
        artifacts = tmp_path / "heal-artifacts"
        sandbox = tmp_path / "sandbox"
        args = [
            *cmd_prefix,
            "--format",
            "json",
            "--no-vault",
            "closed-loop",
            "--root",
            str(root),
            "--queue",
            str(queue),
            "--artifact-dir",
            str(artifacts),
            "--sandbox-dir",
            str(sandbox),
            "--demo",
            "--dry-run",
            "false" if apply else "true",
            "--require-dod",
        ]
        if apply:
            args.append("--apply")
        if force_regression:
            args.append("--force-regression")

        result = await _run_cmd(root, args, timeout_s=timeout_s)
        stdout = result.get("stdout") or ""
        doc: dict[str, Any] = {}
        try:
            doc = json.loads(stdout)
        except json.JSONDecodeError:
            pass
        report = doc.get("report") or {}
        mode = report.get("mode")
        expected_mode = "apply-sandbox" if apply else "dry-run"
        ok = (
            bool(result.get("ok"))
            and bool(report.get("ok"))
            and mode == expected_mode
            and bool(report.get("main_untouched"))
            and report.get("force_push_main") is False
        )
        if apply and force_regression:
            ok = ok and bool(report.get("rolled_back"))
        elif apply:
            ok = ok and not bool(report.get("rolled_back")) and bool(report.get("pr_artifact_path"))
        else:
            ok = ok and bool(report.get("pr_artifact_path"))

        return {
            "ok": ok,
            "skipped": bool(result.get("skipped")),
            "cmd": args,
            "returncode": result.get("returncode"),
            "stderr": result.get("stderr"),
            "reason": result.get("reason"),
            "mode": mode,
            "rolled_back": report.get("rolled_back"),
            "main_untouched": report.get("main_untouched"),
            "force_push_main": report.get("force_push_main"),
            "pr_artifact_path": report.get("pr_artifact_path"),
            "report": report,
        }


async def verify_closed_loop(root: Path) -> dict[str, Any]:
    """Fan AUTONOMY-1506 dry-run / apply / rollback checks concurrently."""
    gate_task = asyncio.create_task(dispatch_gate_surface(root))
    dry_task = asyncio.create_task(
        dispatch_closed_loop_cli(root, apply=False, force_regression=False)
    )
    apply_task = asyncio.create_task(
        dispatch_closed_loop_cli(root, apply=True, force_regression=False)
    )
    rb_task = asyncio.create_task(dispatch_closed_loop_cli(root, apply=True, force_regression=True))
    gate, dry, apply, rollback = await asyncio.gather(gate_task, dry_task, apply_task, rb_task)

    chunks = {
        "gate_surface": {
            "ok": bool(gate.get("ok")),
            "skipped": gate.get("skipped"),
            "missing": gate.get("missing"),
        },
        "dry_run_plan": {
            "ok": bool(dry.get("ok")),
            "skipped": dry.get("skipped"),
            "mode": dry.get("mode"),
        },
        "apply_sandbox": {
            "ok": bool(apply.get("ok")),
            "skipped": apply.get("skipped"),
            "mode": apply.get("mode"),
        },
        "rollback_regression": {
            "ok": bool(rollback.get("ok")),
            "skipped": rollback.get("skipped"),
            "rolled_back": rollback.get("rolled_back"),
        },
    }

    cli_chunks = (dry, apply, rollback)
    cli_skipped = all(bool(c.get("skipped")) for c in cli_chunks)
    skipped = cli_skipped
    ok = (
        bool(gate.get("ok"))
        and (not skipped)
        and all(bool(c.get("skipped")) or bool(c.get("ok")) for c in chunks.values())
        and bool(dry.get("ok"))
        and bool(apply.get("ok"))
        and bool(rollback.get("ok"))
    )

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(CLOSED_LOOP_CHUNKS),
        "chunks": chunks,
        "main_untouched": all(
            c.get("main_untouched", True) for c in cli_chunks if not c.get("skipped")
        ),
        "force_push_main": False,
        "detail": {
            "gate": gate,
            "dry": {
                "ok": dry.get("ok"),
                "reason": dry.get("reason"),
                "stderr": (dry.get("stderr") or "")[-1500:],
            },
            "apply": {
                "ok": apply.get("ok"),
                "reason": apply.get("reason"),
                "stderr": (apply.get("stderr") or "")[-1500:],
            },
            "rollback": {
                "ok": rollback.get("ok"),
                "reason": rollback.get("reason"),
                "stderr": (rollback.get("stderr") or "")[-1500:],
            },
        },
    }
