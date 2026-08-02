"""Async SELFOPT-1702 platform source mount validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* Source-mount runbook (GCE/local/soak layout, slim public edge)
* Manifest + heal/bootstrap/crate path contracts
* Prepare script + Dockerfile slim-edge markers
* Offline validate/--dry-run mock (no live private host)

Never requires a live private host and never embeds secret values.
"""

from __future__ import annotations

import asyncio
import json
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
MANIFEST_REL_PATH = "deploy/private-plane/source-mount.manifest.json"
PREPARE_REL_PATH = "scripts/prepare_private_plane_source_mount.sh"
SMOKE_REL_PATH = "scripts/smoke_source_mount.py"
VALIDATE_REL_PATH = "scripts/validate_source_mount.sh"
DOCKERFILE_REL_PATH = "Dockerfile"
ENTRYPOINT_REL_PATH = "scripts/cloud_run_entrypoint.sh"
HEAL_FIXTURE_REL = "samples/heal-queue/known_bug.rs"
CRATE_PATH_REL = "crates/symbotree-daemon/src/allowlist.rs"
EDGE_FIXTURE = "/work/samples/hello/hello.py"

FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "rpc_token_assignment",
        re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "dockerhub_token_assignment",
        re.compile(r"(?i)DOCKERHUB_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

SOURCE_MOUNT_CHUNKS: list[str] = [
    "runbook_docs",
    "path_contracts",
    "edge_slim_markers",
    "validate_script",
]


def check_runbook_docs(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    epic = root / EPIC_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "epic_exists": epic.is_file(),
        "mentions_heal_queue": False,
        "mentions_bootstrap": False,
        "mentions_crates": False,
        "mentions_query_ast": False,
        "mentions_sast": False,
        "mentions_workspace_env": False,
        "mentions_gce_or_local": False,
        "mentions_slim_edge": False,
        "mentions_autonomy_edge": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_heal_queue"] = "samples/heal-queue" in text
        required["mentions_bootstrap"] = "samples/bootstrap" in text
        required["mentions_crates"] = "crates/" in text or "crates`" in text
        required["mentions_query_ast"] = "query_ast_node" in text
        required["mentions_sast"] = "run_sast_scan" in text
        required["mentions_workspace_env"] = "SYMBOTREE_WORKSPACE" in text
        required["mentions_gce_or_local"] = (
            "GCE" in text or "local" in lower or "laptop" in lower
        )
        required["mentions_slim_edge"] = EDGE_FIXTURE in text or "hello.py" in text
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{DOCS_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": DOCS_REL_PATH,
    }


def check_path_contracts(root: Path) -> dict[str, Any]:
    manifest = root / MANIFEST_REL_PATH
    prepare = root / PREPARE_REL_PATH
    smoke = root / SMOKE_REL_PATH
    required = {
        "manifest_exists": manifest.is_file(),
        "manifest_heal_probe": False,
        "manifest_crate_probe": False,
        "manifest_no_full_edge_tree": False,
        "heal_fixture_present": (root / HEAL_FIXTURE_REL).is_file(),
        "crate_path_present": (root / CRATE_PATH_REL).is_file(),
        "bootstrap_dir": (root / "samples/bootstrap").is_dir(),
        "prepare_exists": prepare.is_file(),
        "prepare_executable": False,
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_source_mount_marker": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if manifest.is_file():
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            probes = data.get("probe_paths") or {}
            public = data.get("public_cloud_run") or {}
            required["manifest_heal_probe"] = (
                probes.get("heal_fixture") == HEAL_FIXTURE_REL
            )
            required["manifest_crate_probe"] = (
                probes.get("platform_crate") == CRATE_PATH_REL
            )
            required["manifest_no_full_edge_tree"] = (
                public.get("ships_full_crates") is False
                and public.get("ships_heal_queue_pack") is False
                and public.get("allow_tools") == "autonomy-edge"
            )
        except json.JSONDecodeError:
            required["manifest_heal_probe"] = False
        text = manifest.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MANIFEST_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if prepare.is_file():
        required["prepare_executable"] = bool(prepare.stat().st_mode & 0o111)
    if smoke.is_file():
        st = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in st
        required["smoke_source_mount_marker"] = "source_mount_smoke" in st
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(st):
                secret_hits.append(f"{SMOKE_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": MANIFEST_REL_PATH,
        "heal_fixture": HEAL_FIXTURE_REL,
        "platform_crate": CRATE_PATH_REL,
    }


def check_edge_slim_markers(root: Path) -> dict[str, Any]:
    dockerfile = root / DOCKERFILE_REL_PATH
    entry = root / ENTRYPOINT_REL_PATH
    required = {
        "dockerfile_exists": dockerfile.is_file(),
        "ships_hello_fixture": False,
        "runtime_not_heal_queue": False,
        "runtime_not_work_crates": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
    }
    if dockerfile.is_file():
        text = dockerfile.read_text(encoding="utf-8")
        marker = "FROM debian:bookworm-slim AS runtime"
        runtime = text.split(marker, 1)[1] if marker in text else ""
        copies = [
            ln.strip() for ln in runtime.splitlines() if ln.strip().startswith("COPY")
        ]
        required["ships_hello_fixture"] = (
            "samples/hello/hello.py" in text and EDGE_FIXTURE in text
        )
        required["runtime_not_heal_queue"] = not any(
            "heal-queue" in c for c in copies
        )
        required["runtime_not_work_crates"] = not any(
            "/work/crates" in c for c in copies
        )
    if entry.is_file():
        et = entry.read_text(encoding="utf-8")
        required["entrypoint_autonomy_edge"] = "autonomy-edge" in et
        required["entrypoint_not_all"] = not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", et
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": DOCKERFILE_REL_PATH,
        "public_edge_allow_tools": "autonomy-edge",
        "ships_full_tree_on_public_cloud_run": False,
    }


def check_validate_script(root: Path) -> dict[str, Any]:
    path = root / VALIDATE_REL_PATH
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "path": VALIDATE_REL_PATH,
            "exists": False,
            "missing": ["file"],
        }
    text = path.read_text(encoding="utf-8")
    required = {
        "executable": bool(path.stat().st_mode & 0o111),
        "mentions_selfopt_1702": "SELFOPT-1702" in text,
        "mentions_smoke": "smoke_source_mount" in text,
        "mentions_dry_run": "--dry-run" in text,
        "mentions_query": "query_ast_node" in text,
        "mentions_sast": "run_sast_scan" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "live_gate_optional": "--live" in text,
        "mentions_edge": "autonomy-edge" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    script_ok = False
    script_error: str | None = None
    try:
        proc = subprocess.run(
            ["bash", str(path)],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=180,
            check=False,
        )
        script_ok = proc.returncode == 0
        if not script_ok:
            script_error = ((proc.stderr or "") + (proc.stdout or ""))[:500]
    except (OSError, subprocess.TimeoutExpired) as exc:
        script_error = str(exc)
    if not script_ok:
        missing.append("validate_exec")
    return {
        "ok": not missing,
        "skipped": False,
        "path": VALIDATE_REL_PATH,
        "required": required,
        "missing": missing,
        "script_ok": script_ok,
        "script_error": script_error,
    }


async def dispatch_runbook_docs(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_runbook_docs, root)


async def dispatch_path_contracts(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_path_contracts, root)


async def dispatch_edge_slim_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_slim_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_source_mount(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1702 source mount checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    paths_t = asyncio.create_task(dispatch_path_contracts(root))
    edge_t = asyncio.create_task(dispatch_edge_slim_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, paths, edge, validate = await asyncio.gather(
        runbook_t, paths_t, edge_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "path_contracts": paths,
        "edge_slim_markers": edge,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(SOURCE_MOUNT_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "source_mount": True,
        "public_edge_allow_tools": "autonomy-edge",
        "requires_live_private_host": False,
        "ships_full_tree_on_public_cloud_run": False,
        "widens_public_cloud_run": False,
    }
