"""Async CLOUD-1603 Cloud Run MCP service validation (LangGraph node).

Fans concurrent structural checks without blocking the event loop:

* entrypoint + Dockerfile $PORT / health wiring
* gcloud deploy skeleton free-tier knobs (+ dry-run without GCP)
* Terraform service skeleton free-tier knobs / region / health probes
* Docs presence + secret hygiene (no plaintext credentials)

Never requires GCP credentials and never deploys.
"""

from __future__ import annotations

import asyncio
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1603-cloud-run-mcp-service.md"
ADR_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
ENTRYPOINT_REL_PATH = "scripts/cloud_run_entrypoint.sh"
DOCKERFILE_REL_PATH = "Dockerfile"
GCLOUD_REL_PATH = "deploy/cloud-run/gcloud_deploy.sh"
TF_DIR_REL = "deploy/cloud-run/terraform"
VALIDATE_REL_PATH = "scripts/validate_cloud_run_service.sh"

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

CLOUD_RUN_SERVICE_CHUNKS: list[str] = [
    "entrypoint_port_health",
    "gcloud_skeleton",
    "terraform_skeleton",
    "docs_and_secrets",
]


def check_entrypoint_port_health(root: Path) -> dict[str, Any]:
    entry = root / ENTRYPOINT_REL_PATH
    dockerfile = root / DOCKERFILE_REL_PATH
    daemon_main = root / "crates/symbotree-daemon/src/main.rs"
    server = root / "crates/symbotree-daemon/src/server.rs"
    required = {
        "entrypoint_exists": entry.is_file(),
        "entrypoint_executable": entry.is_file() and bool(entry.stat().st_mode & 0o111),
        "entrypoint_bind_all": False,
        "entrypoint_port": False,
        "entrypoint_symbotreed": False,
        "dockerfile_copies_entrypoint": False,
        "dockerfile_health_label": False,
        "dockerfile_keeps_symbotree_entrypoint": False,
        "daemon_port_fallback": False,
        "listen_spec_from_port": False,
    }
    if entry.is_file():
        text = entry.read_text(encoding="utf-8")
        required["entrypoint_bind_all"] = "0.0.0.0" in text
        required["entrypoint_port"] = "PORT" in text
        required["entrypoint_symbotreed"] = "symbotreed" in text
    if dockerfile.is_file():
        df = dockerfile.read_text(encoding="utf-8")
        required["dockerfile_copies_entrypoint"] = "cloud_run_entrypoint.sh" in df
        required["dockerfile_health_label"] = "/health" in df
        required["dockerfile_keeps_symbotree_entrypoint"] = 'ENTRYPOINT ["symbotree"]' in df
    if daemon_main.is_file():
        main_txt = daemon_main.read_text(encoding="utf-8")
        required["daemon_port_fallback"] = "listen_spec_from_port_env" in main_txt
    if server.is_file():
        server_txt = server.read_text(encoding="utf-8")
        required["listen_spec_from_port"] = "fn listen_spec_from_port" in server_txt
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
    }


def check_gcloud_skeleton(root: Path) -> dict[str, Any]:
    path = root / GCLOUD_REL_PATH
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {path}",
        }
    text = path.read_text(encoding="utf-8")
    required = {
        "min_instances": "--min-instances=" in text or "MIN_INSTANCES" in text,
        "memory": "--memory=" in text or "MEMORY" in text,
        "concurrency": "--concurrency=" in text or "CONCURRENCY" in text,
        "timeout": "--timeout=" in text or "TIMEOUT" in text,
        "cpu": "--cpu=" in text or "CPU" in text,
        "region_default": "us-central1" in text,
        "entrypoint_command": "cloud_run_entrypoint.sh" in text,
        "ghcr_image": "ghcr.io" in text,
        "dry_run": "--dry-run" in text,
        "health_docs": "/health" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    dry_run_ok = False
    dry_run_error: str | None = None
    try:
        proc = subprocess.run(
            ["bash", str(path), "--dry-run"],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        dry_run_ok = proc.returncode == 0
        if not dry_run_ok:
            dry_run_error = (proc.stderr or proc.stdout or "")[:400]
    except (OSError, subprocess.TimeoutExpired) as exc:
        dry_run_error = str(exc)
    if not dry_run_ok:
        missing.append("dry_run_exec")
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "dry_run_ok": dry_run_ok,
        "dry_run_error": dry_run_error,
    }


def check_terraform_skeleton(root: Path) -> dict[str, Any]:
    tf_dir = root / TF_DIR_REL
    files = {
        "main.tf": (tf_dir / "main.tf").is_file(),
        "variables.tf": (tf_dir / "variables.tf").is_file(),
        "outputs.tf": (tf_dir / "outputs.tf").is_file(),
    }
    text = ""
    for name in ("main.tf", "variables.tf", "outputs.tf"):
        path = tf_dir / name
        if path.is_file():
            text += path.read_text(encoding="utf-8") + "\n"
    markers = {
        "min_instances": "min_instance_count" in text or "min_instances" in text,
        "memory_512": "512Mi" in text,
        "cpu_1": 'default     = "1"' in text or "cpu" in text.lower(),
        "concurrency": "concurrency" in text,
        "timeout": "timeout" in text,
        "region_us_central1": "us-central1" in text,
        "health_probe": "/health" in text,
        "entrypoint": "cloud_run_entrypoint" in text,
        "ghcr_prefer": "ghcr.io" in text,
        # CLOUD-1604 wires Secret Manager; CLOUD-1603 only required a forward ref.
        "secret_manager_refs": "CLOUD-1604" in text or "Secret Manager" in text,
    }
    missing = [
        name
        for name, ok in {**{f"file_{k}": v for k, v in files.items()}, **markers}.items()
        if not ok
    ]
    return {
        "ok": not missing,
        "skipped": False,
        "files": files,
        "markers": markers,
        "missing": missing,
    }


def check_docs_and_secrets(root: Path) -> dict[str, Any]:
    docs = root / DOCS_REL_PATH
    if not docs.is_file():
        return {
            "ok": False,
            "skipped": False,
            "path": DOCS_REL_PATH,
            "exists": False,
            "missing": ["file"],
        }
    text = docs.read_text(encoding="utf-8")
    lower = text.lower()
    markers = {
        "port": "PORT" in text or "$PORT" in text,
        "health": "/health" in text,
        "token_gated": "token" in lower and ("/mcp/tools" in text or "/rpc" in text),
        "free_tier": "free-tier" in lower or "free tier" in lower,
        "min_instances": "min-instances" in lower or "min instances" in lower,
        "us_central1": "us-central1" in lower,
        "ghcr": "ghcr" in lower,
        "cloud_1601_adr": "CLOUD-1601" in text,
        "out_of_scope_1604": "CLOUD-1604" in text,
    }
    missing = [name for name, ok in markers.items() if not ok]

    paths = [
        docs,
        root / ADR_REL_PATH,
        root / ENTRYPOINT_REL_PATH,
        root / GCLOUD_REL_PATH,
        root / TF_DIR_REL / "main.tf",
        root / TF_DIR_REL / "variables.tf",
        root / VALIDATE_REL_PATH,
    ]
    hits: list[str] = []
    scanned = 0
    for path in paths:
        if not path.is_file():
            continue
        scanned += 1
        body = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(body):
                hits.append(f"{name}:{path.as_posix()}")

    return {
        "ok": not missing and not hits and scanned >= 4,
        "skipped": False,
        "path": DOCS_REL_PATH,
        "exists": True,
        "markers": markers,
        "missing": missing,
        "secret_hits": hits,
        "scanned": scanned,
        "size": docs.stat().st_size,
    }


async def dispatch_entrypoint_port_health(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_entrypoint_port_health, root)


async def dispatch_gcloud_skeleton(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_gcloud_skeleton, root)


async def dispatch_terraform_skeleton(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_terraform_skeleton, root)


async def dispatch_docs_and_secrets(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_docs_and_secrets, root)


async def verify_cloud_run_service(root: Path) -> dict[str, Any]:
    """Fan CLOUD-1603 Cloud Run packaging checks concurrently."""
    entry_t = asyncio.create_task(dispatch_entrypoint_port_health(root))
    gcloud_t = asyncio.create_task(dispatch_gcloud_skeleton(root))
    tf_t = asyncio.create_task(dispatch_terraform_skeleton(root))
    docs_t = asyncio.create_task(dispatch_docs_and_secrets(root))
    entry, gcloud, tf, docs = await asyncio.gather(entry_t, gcloud_t, tf_t, docs_t)
    chunks = {
        "entrypoint_port_health": entry,
        "gcloud_skeleton": gcloud,
        "terraform_skeleton": tf,
        "docs_and_secrets": docs,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(CLOUD_RUN_SERVICE_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "entrypoint": ENTRYPOINT_REL_PATH,
        "region_default": "us-central1",
        "ghcr_primary": True,
        "requires_gcp_credentials": False,
    }
