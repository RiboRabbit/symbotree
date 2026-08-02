"""Async CLOUD-1602 multi-registry publish validation (LangGraph node).

Fans concurrent dry-run checks without blocking the event loop:

* release.yml Hub mirror schema (secret refs, continue-on-error, imagetools)
* Hub image name/tag patterns (no docker login / no Hub push)
* Secret hygiene across workflow + CLOUD-1602 docs
* Docs presence under docs/project-files/06-cloud-hosted/

GHCR remains primary; Hub secrets are optional. This node never requires
real credentials and never publishes.
"""

from __future__ import annotations

import asyncio
import os
import re
from pathlib import Path
from typing import Any

DOCS_REL_PATH = (
    "docs/project-files/06-cloud-hosted/CLOUD-1602-multi-registry-publish.md"
)
ADR_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
WORKFLOW_REL_PATH = ".github/workflows/release.yml"

#: DoD test-tag pattern (semver + optional pre-release).
TEST_TAG = "v0.0.1-rc1"
SEMVER_TAG_RE = re.compile(r"^v\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$")
HUB_USER_RE = re.compile(r"^[a-z0-9]([a-z0-9._-]{0,62}[a-z0-9])?$")
HUB_IMAGE_RE = re.compile(
    r"^docker\.io/[a-z0-9]([a-z0-9._-]{0,62}[a-z0-9])?/symbotree$"
)

#: ADR example namespace used when DOCKERHUB_USERNAME is unset (naming only).
DEFAULT_HUB_USER = "riborabbit"

FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "dockerhub_token_assignment",
        re.compile(
            r"(?i)DOCKERHUB_TOKEN\s*=\s*['\"][^'\"]{8,}"
        ),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

MULTI_REGISTRY_CHUNKS: list[str] = [
    "workflow_hub_schema",
    "hub_tag_names",
    "secret_hygiene",
    "docs_presence",
]


def _hub_user_from_env() -> str:
    raw = os.environ.get("DOCKERHUB_USERNAME", DEFAULT_HUB_USER).strip()
    return raw.lower() or DEFAULT_HUB_USER


def check_workflow_hub_schema(root: Path) -> dict[str, Any]:
    path = root / WORKFLOW_REL_PATH
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "reason": f"missing {path}",
        }
    text = path.read_text(encoding="utf-8")
    required = {
        "ghcr_primary": "ghcr.io" in text,
        "dockerhub_username_secret": "DOCKERHUB_USERNAME" in text,
        "dockerhub_token_secret": "DOCKERHUB_TOKEN" in text,
        "hub_enabled_detect": "enabled=true" in text or "hub" in text.lower(),
        "continue_on_error": "continue-on-error: true" in text,
        "imagetools_mirror": "imagetools create" in text,
        "docker_io_registry": "docker.io" in text,
        "dry_run_input": "workflow_dispatch" in text and "dry_run" in text,
        "symbotree_image": "symbotree" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "ghcr_primary": bool(required["ghcr_primary"]),
    }


def check_hub_tag_names(root: Path) -> dict[str, Any]:
    """Validate Hub image names/tags without publishing."""
    del root  # naming-only; no filesystem dependency beyond env
    hub_user = _hub_user_from_env()
    if not HUB_USER_RE.fullmatch(hub_user):
        return {
            "ok": False,
            "skipped": False,
            "reason": f"invalid hub user namespace: {hub_user}",
        }
    hub_image = f"docker.io/{hub_user}/symbotree"
    if not HUB_IMAGE_RE.fullmatch(hub_image):
        return {
            "ok": False,
            "skipped": False,
            "reason": f"invalid hub image: {hub_image}",
        }
    if not SEMVER_TAG_RE.fullmatch(TEST_TAG):
        return {
            "ok": False,
            "skipped": False,
            "reason": f"invalid test tag: {TEST_TAG}",
        }
    version_tag = f"{hub_image}:{TEST_TAG}"
    # Pre-release test tag → :latest must be omitted (matches release.yml).
    is_prerelease = "-" in TEST_TAG
    tags = [version_tag]
    if not is_prerelease:
        tags.append(f"{hub_image}:latest")
    return {
        "ok": True,
        "skipped": False,
        "hub_user": hub_user,
        "hub_image": hub_image,
        "tags": tags,
        "prerelease_omits_latest": is_prerelease,
        "test_tag": TEST_TAG,
        "secrets_required": False,
    }


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    paths = [
        root / WORKFLOW_REL_PATH,
        root / DOCS_REL_PATH,
        root / ADR_REL_PATH,
    ]
    hits: list[str] = []
    scanned = 0
    for path in paths:
        if not path.is_file():
            continue
        scanned += 1
        text = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(f"{name}:{path.as_posix()}")
    return {
        "ok": not hits and scanned >= 2,
        "skipped": False,
        "hits": hits,
        "scanned": scanned,
    }


def check_docs_presence(root: Path) -> dict[str, Any]:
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
        "ghcr_primary": "ghcr" in lower,
        "dockerhub_username": "dockerhub_username" in lower,
        "dockerhub_token": "dockerhub_token" in lower,
        "continue_on_error": "continue-on-error" in lower,
        "dry_run": "dry-run" in lower,
        "no_interactive_login": "docker login" in lower,
        "cloud_1601_adr": "CLOUD-1601" in text or "cloud-1601" in lower,
    }
    missing = [name for name, ok in markers.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "path": DOCS_REL_PATH,
        "exists": True,
        "markers": markers,
        "missing": missing,
        "size": docs.stat().st_size,
    }


async def dispatch_workflow_hub_schema(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_workflow_hub_schema, root)


async def dispatch_hub_tag_names(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_hub_tag_names, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_docs_presence(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_docs_presence, root)


async def verify_multi_registry(root: Path) -> dict[str, Any]:
    """Fan CLOUD-1602 multi-registry dry-run checks concurrently."""
    schema_t = asyncio.create_task(dispatch_workflow_hub_schema(root))
    tags_t = asyncio.create_task(dispatch_hub_tag_names(root))
    secrets_t = asyncio.create_task(dispatch_secret_hygiene(root))
    docs_t = asyncio.create_task(dispatch_docs_presence(root))
    schema, tags, secrets, docs = await asyncio.gather(
        schema_t, tags_t, secrets_t, docs_t
    )
    chunks = {
        "workflow_hub_schema": schema,
        "hub_tag_names": tags,
        "secret_hygiene": secrets,
        "docs_presence": docs,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(MULTI_REGISTRY_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "ghcr_primary": bool(schema.get("ghcr_primary")),
        "hub_optional": True,
        "hub_image": tags.get("hub_image"),
        "test_tag": TEST_TAG,
    }
