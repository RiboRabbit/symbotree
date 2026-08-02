"""Async SELFOPT-1701 private Cursor MCP control plane validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* Private-plane runbook (edge vs private, Cursor Web split-args, gated all)
* Cursor Web stdio arg-split example + start/soak listen markers
* Allowlist autonomy vs autonomy-edge contract markers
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
    "docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md"
)
EXAMPLE_REL_PATH = (
    "docs/project-files/07-selfopt/cursor-mcp-private-plane.json.example"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
START_REL_PATH = "scripts/start_private_mcp_plane.sh"
SMOKE_REL_PATH = "scripts/smoke_private_mcp_plane.py"
VALIDATE_REL_PATH = "scripts/validate_private_mcp_plane.sh"
ALLOWLIST_REL_PATH = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL_PATH = "scripts/cloud_run_entrypoint.sh"
TUNNEL_REL_PATH = "deploy/private-plane/ssh_tunnel.example.sh"
BRIDGE_REL_PATH = "scripts/cursor_remote_mcp.py"
SOAK_REL_PATH = "scripts/soak_runtime.sh"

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

PRIVATE_MCP_PLANE_CHUNKS: list[str] = [
    "runbook_docs",
    "cursor_stdio_contract",
    "allowlist_markers",
    "validate_script",
]


def check_runbook_docs(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    epic = root / EPIC_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "epic_exists": epic.is_file(),
        "mentions_autonomy_edge": False,
        "mentions_ingest": False,
        "mentions_closed_loop": False,
        "mentions_split_args": False,
        "mentions_gce_or_tunnel": False,
        "mentions_gated_all": False,
        "mentions_never_cloud_run_all": False,
        "mentions_cursor_bridge": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        required["mentions_ingest"] = "ingest_heal_queue" in text
        required["mentions_closed_loop"] = "run_closed_loop" in text
        required["mentions_split_args"] = "split" in lower and "--url" in text
        required["mentions_gce_or_tunnel"] = (
            "GCE" in text or "gcloud compute ssh" in text or "tunnel" in lower
        )
        required["mentions_gated_all"] = (
            "allow-tools all" in text or "--allow-tools all" in text
        )
        required["mentions_never_cloud_run_all"] = (
            "never" in lower and "cloud run" in lower and "all" in lower
        )
        required["mentions_cursor_bridge"] = "cursor_remote_mcp.py" in text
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


def check_cursor_stdio_contract(root: Path) -> dict[str, Any]:
    example = root / EXAMPLE_REL_PATH
    start = root / START_REL_PATH
    bridge = root / BRIDGE_REL_PATH
    soak = root / SOAK_REL_PATH
    tunnel = root / TUNNEL_REL_PATH
    required = {
        "example_exists": example.is_file(),
        "split_url_args": False,
        "env_token_key": False,
        "start_exists": start.is_file(),
        "start_executable": False,
        "start_gates_all": False,
        "bridge_exists": bridge.is_file(),
        "soak_listen": False,
        "tunnel_helper": tunnel.is_file(),
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if example.is_file():
        text = example.read_text(encoding="utf-8")
        try:
            data = json.loads(text)
            srv = (data.get("mcpServers") or {}).get("symbotree-private-plane") or {}
            args = srv.get("args") or []
            env = srv.get("env") or {}
            required["split_url_args"] = (
                len(args) >= 3
                and str(args[0]).endswith("scripts/cursor_remote_mcp.py")
                and args[1] == "--url"
                and isinstance(args[2], str)
                and not any(
                    isinstance(a, str) and a.startswith("--url ") for a in args
                )
            )
            required["env_token_key"] = "SYMBOTREE_RPC_TOKEN" in env
        except json.JSONDecodeError:
            required["split_url_args"] = False
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{EXAMPLE_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if start.is_file():
        st = start.read_text(encoding="utf-8")
        required["start_executable"] = bool(start.stat().st_mode & 0o111)
        required["start_gates_all"] = "i-accept-private-all" in st
    if soak.is_file():
        soak_text = soak.read_text(encoding="utf-8")
        required["soak_listen"] = "--listen" in soak_text and "autonomy" in soak_text
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": EXAMPLE_REL_PATH,
    }


def check_allowlist_markers(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL_PATH
    entry = root / ENTRYPOINT_REL_PATH
    smoke = root / SMOKE_REL_PATH
    required = {
        "allowlist_exists": allow.is_file(),
        "autonomy_includes_ingest": False,
        "autonomy_includes_closed_loop": False,
        "edge_denies_ingest": False,
        "edge_denies_closed_loop": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_private_marker": False,
    }
    if allow.is_file():
        text = allow.read_text(encoding="utf-8")
        auto = text.split("AUTONOMY_READONLY_TOOLS", 1)
        deny = text.split("EDGE_MUTATOR_DENYLIST", 1)
        edge = text.split("AUTONOMY_EDGE_TOOLS", 1)
        if len(auto) > 1:
            block = auto[1].split("];", 1)[0]
            required["autonomy_includes_ingest"] = "ingest_heal_queue" in block
            required["autonomy_includes_closed_loop"] = "run_closed_loop" in block
        if len(deny) > 1:
            block = deny[1].split("];", 1)[0]
            required["edge_denies_ingest"] = "ingest_heal_queue" in block
            required["edge_denies_closed_loop"] = "run_closed_loop" in block
        if len(edge) > 1:
            block = edge[1].split("];", 1)[0]
            # Edge allow must not list the private mutators.
            if "ingest_heal_queue" in block or "run_closed_loop" in block:
                required["edge_denies_ingest"] = False
                required["edge_denies_closed_loop"] = False
    if entry.is_file():
        et = entry.read_text(encoding="utf-8")
        required["entrypoint_autonomy_edge"] = "autonomy-edge" in et
        required["entrypoint_not_all"] = not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", et
        )
    if smoke.is_file():
        st = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in st
        required["smoke_private_marker"] = "private_plane_smoke" in st
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL_PATH,
        "edge_vs_private_split": True,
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
        "mentions_selfopt_1701": "SELFOPT-1701" in text,
        "mentions_split": "split" in text.lower(),
        "mentions_smoke": "smoke_private_mcp_plane" in text,
        "mentions_dry_run": "--dry-run" in text,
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


async def dispatch_cursor_stdio_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_cursor_stdio_contract, root)


async def dispatch_allowlist_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_allowlist_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_private_mcp_plane(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1701 private MCP plane checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    stdio_t = asyncio.create_task(dispatch_cursor_stdio_contract(root))
    allow_t = asyncio.create_task(dispatch_allowlist_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, stdio, allow, validate = await asyncio.gather(
        runbook_t, stdio_t, allow_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "cursor_stdio_contract": stdio,
        "allowlist_markers": allow,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(PRIVATE_MCP_PLANE_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "private_plane": True,
        "public_edge_allow_tools": "autonomy-edge",
        "requires_live_private_host": False,
        "widens_public_cloud_run": False,
    }
