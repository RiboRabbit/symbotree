"""Async CI-1004 release-artifact / GHCR validation (LangGraph node).

Fans concurrent release-build, checksum, and image-tag checks without
blocking the event loop. Live GHCR/GitHub Release publishes stay in
`.github/workflows/release.yml`; this node exercises the dry-run surfaces
(`scripts/validate_release_pipeline.sh`, workflow/Dockerfile invariants).
"""

from __future__ import annotations

import asyncio
import os
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available

RELEASE_ARTIFACTS_CHUNKS: list[str] = [
    "workflow_schema",
    "package_checksum",
    "image_tags",
]

#: DoD test-tag pattern (semver + optional pre-release).
TEST_TAG = "v0.0.1-rc1"
SEMVER_TAG_RE = re.compile(r"^v\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$")

def _cargo_available() -> bool:
    return cargo_available()

def _check_workflow_schema(root: Path) -> dict[str, Any]:
    path = root / ".github" / "workflows" / "release.yml"
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {path}",
        }
    text = path.read_text(encoding="utf-8")
    required = {
        "tag_trigger": "tags:" in text and "v[0-9]+.[0-9]+.[0-9]+" in text,
        "softprops_gh_release": "softprops/action-gh-release" in text,
        "ghcr_registry": "ghcr.io" in text,
        "latest_tag": "latest" in text,
        "x86_64_target": "x86_64-unknown-linux-gnu" in text,
        "aarch64_target": "aarch64-unknown-linux-gnu" in text,
        "checksums": "sha256" in text.lower() or "checksums" in text.lower(),
        "workflow_dispatch_dry_run": "workflow_dispatch" in text and "dry_run" in text,
        "package_visibility": "visibility=private" in text or "visibility" in text,
        "generate_release_notes": "generate_release_notes" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "test_tag_ok": bool(SEMVER_TAG_RE.fullmatch(TEST_TAG)),
    }

def _check_image_tags(root: Path) -> dict[str, Any]:
    dockerfile = root / "Dockerfile"
    workflow = root / ".github" / "workflows" / "release.yml"
    if not dockerfile.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": "missing Dockerfile",
        }
    df = dockerfile.read_text(encoding="utf-8")
    wf = workflow.read_text(encoding="utf-8") if workflow.is_file() else ""
    checks = {
        "multistage_builder": "AS builder" in df,
        "multistage_runtime": "AS runtime" in df,
        "entrypoint_symbotree": "ENTRYPOINT" in df and "symbotree" in df,
        "ships_cli_and_daemon": "symbotree" in df and "symbotreed" in df,
        "workflow_tags_version_and_latest": (
            "latest" in wf and ("needs.meta.outputs.version" in wf or "version" in wf)
        ),
        "multiarch_platforms": "linux/amd64" in wf and "linux/arm64" in wf,
    }
    missing = [name for name, ok in checks.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "checks": checks,
        "missing": missing,
        "image_repo_suffix": "symbotree",
    }

async def dispatch_workflow_schema(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    """Validate release.yml invariants (CPU-bound; off the event loop)."""
    del timeout_s  # sync check; signature matches other dispatch_* helpers
    return await asyncio.to_thread(_check_workflow_schema, root)

async def dispatch_package_checksum(
    root: Path,
    *,
    timeout_s: float = 1200.0,
) -> dict[str, Any]:
    """Run the local packaging dry-run (build + archive + ldd + unpack)."""
    script = root / "scripts" / "validate_release_pipeline.sh"
    if not script.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {script}",
        }
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available",
        }
    args = ["bash", str(script)]
    env = {**os.environ, "TAG": TEST_TAG}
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
    return {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": args,
        "returncode": proc.returncode,
        "stdout": out[-8000:],
        "stderr": err,
        "tag": TEST_TAG,
    }

async def dispatch_image_tags(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    """Validate Dockerfile + GHCR tag wiring."""
    del timeout_s
    return await asyncio.to_thread(_check_image_tags, root)

async def verify_release_artifacts(root: Path) -> dict[str, Any]:
    """Concurrently verify CI-1004 release packaging surfaces."""
    workflow_task = asyncio.create_task(dispatch_workflow_schema(root))
    package_task = asyncio.create_task(dispatch_package_checksum(root))
    image_task = asyncio.create_task(dispatch_image_tags(root))
    workflow, package, image = await asyncio.gather(workflow_task, package_task, image_task)

    chunks = {
        "workflow_schema": workflow,
        "package_checksum": package,
        "image_tags": image,
    }
    # Structural checks must pass; packaging may skip without cargo.
    structural_ok = bool(workflow.get("ok")) and bool(image.get("ok"))
    package_skipped = bool(package.get("skipped"))
    if package_skipped:
        ok = structural_ok
    else:
        ok = structural_ok and bool(package.get("ok"))

    return {
        "ok": ok,
        "skipped": package_skipped and not structural_ok,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "test_tag": TEST_TAG,
        "structural_ok": structural_ok,
        "package_ok": bool(package.get("ok")),
        "package_skipped": package_skipped,
    }
