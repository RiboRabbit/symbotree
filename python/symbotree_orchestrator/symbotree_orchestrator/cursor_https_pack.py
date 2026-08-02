"""Async CLOUD-1605 Cursor HTTPS MCP pack validation (LangGraph node).

Fans concurrent structural checks without blocking the event loop:

* HTTPS Cursor MCP example config (Cloud Run URL shape, no live tokens)
* Stdio bridge TLS + AuthError vs cold-start retry markers
* Docs + autonomy-ops cross-links + secret hygiene
* Offline validate/smoke script presence (no live Cloud Run URL)

Never requires GCP credentials and never embeds secret values.
"""

from __future__ import annotations

import asyncio
import json
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1605-cursor-https-pack.md"
ADR_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
EXAMPLE_REL_PATH = (
    "docs/project-files/06-cloud-hosted/cursor-mcp-cloud-run.json.example"
)
AUTODOC_REL_PATH = "docs/project-files/05-autonomy-ops/cursor-remote-mcp.md"
BRIDGE_REL_PATH = "scripts/cursor_remote_mcp.py"
SMOKE_REL_PATH = "scripts/smoke_cursor_https_mcp.py"
VALIDATE_REL_PATH = "scripts/validate_cursor_https_pack.sh"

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

CURSOR_HTTPS_PACK_CHUNKS: list[str] = [
    "https_mcp_config",
    "bridge_tls_retries",
    "docs_hygiene",
    "validate_script",
]


def check_https_mcp_config(root: Path) -> dict[str, Any]:
    path = root / EXAMPLE_REL_PATH
    required = {
        "example_exists": path.is_file(),
        "mcp_servers": False,
        "bridge_script": False,
        "https_cloud_run_placeholder": False,
        "token_env_key": False,
        "placeholder_token_only": False,
        "valid_json": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["mcp_servers"] = "mcpServers" in text
        required["bridge_script"] = "cursor_remote_mcp.py" in text
        required["https_cloud_run_placeholder"] = "https://<cloud-run-url>" in text
        required["token_env_key"] = "SYMBOTREE_RPC_TOKEN" in text
        required["placeholder_token_only"] = "replace-with-mcp-bearer" in text
        try:
            data = json.loads(text)
            servers = data.get("mcpServers") or {}
            required["valid_json"] = bool(servers) and "symbotree-cloud-run" in servers
        except json.JSONDecodeError:
            required["valid_json"] = False
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": EXAMPLE_REL_PATH,
    }


def check_bridge_tls_retries(root: Path) -> dict[str, Any]:
    path = root / BRIDGE_REL_PATH
    required = {
        "bridge_exists": path.is_file(),
        "import_ssl": False,
        "tls_context": False,
        "auth_error": False,
        "transient_error": False,
        "cold_start_statuses": False,
        "classify_helper": False,
        "max_retries": False,
        "no_https_unimplemented": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["import_ssl"] = "import ssl" in text
        required["tls_context"] = "create_default_context" in text
        required["auth_error"] = "class AuthError" in text or "AuthError" in text
        required["transient_error"] = "TransientRemoteError" in text
        required["cold_start_statuses"] = "COLD_START_HTTP_STATUSES" in text
        required["classify_helper"] = "classify_http_status" in text
        required["max_retries"] = "max_retries" in text
        required["no_https_unimplemented"] = (
            "HTTPS remote gateway is not implemented" not in text
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": BRIDGE_REL_PATH,
    }


def check_docs_hygiene(root: Path) -> dict[str, Any]:
    doc = root / DOCS_REL_PATH
    adr = root / ADR_REL_PATH
    autodoc = root / AUTODOC_REL_PATH
    smoke = root / SMOKE_REL_PATH
    required = {
        "docs_exist": doc.is_file(),
        "adr_exists": adr.is_file(),
        "autodoc_exists": autodoc.is_file(),
        "smoke_exists": smoke.is_file(),
        "mentions_cloud_1601": False,
        "mentions_https_placeholder": False,
        "mentions_cold_start": False,
        "mentions_401": False,
        "mentions_tls": False,
        "mentions_autonomy_edge": False,
        "mentions_smoke": False,
        "autodoc_cloud_1605": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    texts: list[tuple[str, str]] = []
    if doc.is_file():
        text = doc.read_text(encoding="utf-8")
        texts.append((DOCS_REL_PATH, text))
        required["mentions_cloud_1601"] = "CLOUD-1601" in text
        required["mentions_https_placeholder"] = "https://<cloud-run-url>" in text
        required["mentions_cold_start"] = "cold" in text.lower() and "start" in text.lower()
        required["mentions_401"] = "401" in text
        required["mentions_tls"] = "TLS" in text or "tls" in text
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        required["mentions_smoke"] = "smoke_cursor_https_mcp" in text
    if autodoc.is_file():
        auto = autodoc.read_text(encoding="utf-8")
        texts.append((AUTODOC_REL_PATH, auto))
        required["autodoc_cloud_1605"] = "CLOUD-1605" in auto and "https://" in auto
    if smoke.is_file():
        texts.append((SMOKE_REL_PATH, smoke.read_text(encoding="utf-8")))
    example = root / EXAMPLE_REL_PATH
    if example.is_file():
        texts.append((EXAMPLE_REL_PATH, example.read_text(encoding="utf-8")))
    bridge = root / BRIDGE_REL_PATH
    if bridge.is_file():
        texts.append((BRIDGE_REL_PATH, bridge.read_text(encoding="utf-8")))

    for rel, text in texts:
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{rel}:{name}")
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
        "mentions_https_example": "cursor-mcp-cloud-run.json.example" in text,
        "mentions_tls": "ssl" in text or "TLS" in text,
        "mentions_cold_start": "cold-start" in text or "COLD_START" in text,
        "mentions_smoke": "smoke_cursor_https_mcp" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "mentions_cloud_1605": "CLOUD-1605" in text,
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
            timeout=120,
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


async def dispatch_https_mcp_config(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_https_mcp_config, root)


async def dispatch_bridge_tls_retries(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_bridge_tls_retries, root)


async def dispatch_docs_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_docs_hygiene, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_cursor_https_pack(root: Path) -> dict[str, Any]:
    """Fan CLOUD-1605 Cursor HTTPS pack checks concurrently."""
    cfg_t = asyncio.create_task(dispatch_https_mcp_config(root))
    bridge_t = asyncio.create_task(dispatch_bridge_tls_retries(root))
    docs_t = asyncio.create_task(dispatch_docs_hygiene(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    cfg, bridge, docs, validate = await asyncio.gather(cfg_t, bridge_t, docs_t, validate_t)
    chunks = {
        "https_mcp_config": cfg,
        "bridge_tls_retries": bridge,
        "docs_hygiene": docs,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(CURSOR_HTTPS_PACK_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "example_path": EXAMPLE_REL_PATH,
        "bridge_tls": True,
        "requires_gcp_credentials": False,
        "requires_live_cloud_run": False,
    }
