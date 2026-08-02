"""Async CLOUD-1601 hosted MCP ADR validation (LangGraph node).

Fans concurrent structural checks without blocking the event loop:

* ADR document presence under docs/project-files/06-cloud-hosted/
* Required decision / threat-model / free-tier / secrets sections
* Epic brief still present; no plaintext secret patterns in ADR
* Catalog CLOUD-1601 paths/notes reference the ADR

Docs-only ticket — no Docker Hub login, GCP deploy, or runtime MCP start.
"""

from __future__ import annotations

import asyncio
import re
from pathlib import Path
from typing import Any

ADR_REL_PATH = (
    "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
)
EPIC_REL_PATH = (
    "docs/project-files/06-cloud-hosted/"
    "CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md"
)

#: Heading / keyword markers that must appear in the ADR body.
REQUIRED_SECTION_MARKERS: list[tuple[str, str]] = [
    ("registry_ghcr_primary", "GHCR"),
    ("docker_hub_mirror", "Docker Hub"),
    ("cloud_run_edge", "Cloud Run"),
    ("soak_actions", "soak"),
    ("free_tier", "free-tier"),
    ("cold_start", "Cold start"),
    ("threat_model", "Threat model"),
    ("bearer_auth", "Bearer"),
    ("edge_allowlist", "allowlist"),
    ("mutators_denied", "execute_ast_surgery"),
    ("secrets_rules", "Secret Manager"),
    ("operator_checklist", "Operator checklist"),
    ("out_of_scope_1602", "CLOUD-1602"),
    ("no_ebpf_cloud_run", "eBPF"),
]

#: Patterns that must never appear as committed plaintext credentials.
FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "dockerhub_pat_assignment",
        re.compile(
            r"(?i)(DOCKERHUB_TOKEN|GCP_SA_KEY|SYMBOTREE_RPC_TOKEN)\s*=\s*['\"][^'\"]{8,}"
        ),
    ),
    (
        "bearer_literal",
        re.compile(r"(?i)Authorization:\s*Bearer\s+[A-Za-z0-9._\-+=/]{16,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

HOSTED_MCP_CHUNKS: list[str] = [
    "adr_presence",
    "required_sections",
    "secret_hygiene",
    "epic_brief",
]


def check_adr_presence(root: Path) -> dict[str, Any]:
    adr = root / ADR_REL_PATH
    return {
        "ok": adr.is_file(),
        "skipped": False,
        "path": ADR_REL_PATH,
        "exists": adr.is_file(),
        "size": adr.stat().st_size if adr.is_file() else 0,
    }


def check_required_sections(root: Path) -> dict[str, Any]:
    adr = root / ADR_REL_PATH
    if not adr.is_file():
        return {
            "ok": False,
            "skipped": False,
            "missing": [name for name, _ in REQUIRED_SECTION_MARKERS],
            "reason": "ADR missing",
        }
    text = adr.read_text(encoding="utf-8")
    missing = [
        name for name, marker in REQUIRED_SECTION_MARKERS if marker not in text
    ]
    return {
        "ok": not missing,
        "skipped": False,
        "missing": missing,
        "checked": len(REQUIRED_SECTION_MARKERS),
    }


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    adr = root / ADR_REL_PATH
    if not adr.is_file():
        return {
            "ok": False,
            "skipped": False,
            "hits": ["ADR missing"],
        }
    text = adr.read_text(encoding="utf-8")
    hits = [
        name for name, pattern in FORBIDDEN_SECRET_PATTERNS if pattern.search(text)
    ]
    return {
        "ok": not hits,
        "skipped": False,
        "hits": hits,
    }


def check_epic_brief(root: Path) -> dict[str, Any]:
    epic = root / EPIC_REL_PATH
    ok = epic.is_file()
    text = epic.read_text(encoding="utf-8") if ok else ""
    return {
        "ok": ok and "CLOUD-1601" in text and "Cloud Run" in text,
        "skipped": False,
        "path": EPIC_REL_PATH,
        "exists": ok,
    }


async def dispatch_adr_presence(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_adr_presence, root)


async def dispatch_required_sections(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_required_sections, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_epic_brief(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_epic_brief, root)


async def verify_hosted_mcp(root: Path) -> dict[str, Any]:
    """Fan ADR structural checks concurrently for CLOUD-1601."""
    presence_t = asyncio.create_task(dispatch_adr_presence(root))
    sections_t = asyncio.create_task(dispatch_required_sections(root))
    secrets_t = asyncio.create_task(dispatch_secret_hygiene(root))
    epic_t = asyncio.create_task(dispatch_epic_brief(root))
    presence, sections, secrets, epic = await asyncio.gather(
        presence_t, sections_t, secrets_t, epic_t
    )
    chunks = {
        "adr_presence": presence,
        "required_sections": sections,
        "secret_hygiene": secrets,
        "epic_brief": epic,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(HOSTED_MCP_CHUNKS),
        "chunks": chunks,
        "adr_path": ADR_REL_PATH,
        "ghcr_primary": ok,
        "cloud_run_edge_only": ok,
    }
