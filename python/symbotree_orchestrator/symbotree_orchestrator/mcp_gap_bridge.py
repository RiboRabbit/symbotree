"""Async SELFOPT-1703 MCP gap bridge validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* Gap-bridge playbook (CLI contracts + MCP closed-loop alongside)
* Manifest + CLI source / minimal MCP catalog contracts
* Autonomy-edge + Z3/BMC/decoder gate markers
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
    "docs/project-files/07-selfopt/SELFOPT-1703-mcp-gap-bridge.md"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
MANIFEST_REL_PATH = "deploy/private-plane/mcp-gap-bridge.manifest.json"
SMOKE_REL_PATH = "scripts/smoke_mcp_gap_bridge.py"
VALIDATE_REL_PATH = "scripts/validate_mcp_gap_bridge.sh"
CLI_MAIN_REL = "crates/symbotree-cli/src/main.rs"
MCP_RS_REL = "crates/symbotree-daemon/src/mcp.rs"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL = "scripts/cloud_run_entrypoint.sh"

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

MCP_GAP_BRIDGE_CHUNKS: list[str] = [
    "runbook_docs",
    "cli_mcp_contracts",
    "edge_gate_markers",
    "validate_script",
]


def check_runbook_docs(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    epic = root / EPIC_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "epic_exists": epic.is_file(),
        "mentions_architect_inventory": False,
        "mentions_host_parse": False,
        "mentions_self_optimize": False,
        "mentions_ingest": False,
        "mentions_closed_loop": False,
        "mentions_list_promote": False,
        "mentions_playbook": False,
        "mentions_autonomy_edge": False,
        "mentions_minimal_surface": False,
        "mentions_z3": False,
        "mentions_bmc": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_architect_inventory"] = "architect-inventory" in text
        required["mentions_host_parse"] = "host-parse" in text
        required["mentions_self_optimize"] = "self-optimize" in text
        required["mentions_ingest"] = "ingest_heal_queue" in text
        required["mentions_closed_loop"] = "run_closed_loop" in text
        required["mentions_list_promote"] = "list_promote_status" in text
        required["mentions_playbook"] = "playbook" in lower
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        required["mentions_minimal_surface"] = "minimal mcp" in lower
        required["mentions_z3"] = "Z3" in text
        required["mentions_bmc"] = "BMC" in text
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


def check_cli_mcp_contracts(root: Path) -> dict[str, Any]:
    manifest = root / MANIFEST_REL_PATH
    smoke = root / SMOKE_REL_PATH
    cli = root / CLI_MAIN_REL
    mcp = root / MCP_RS_REL
    required = {
        "manifest_exists": manifest.is_file(),
        "manifest_ticket": False,
        "manifest_playbook_mode": False,
        "manifest_no_mcp_growth": False,
        "manifest_three_clis": False,
        "manifest_alongside_closed_loop": False,
        "manifest_edge": False,
        "cli_source_exists": cli.is_file(),
        "cli_has_three_commands": False,
        "mcp_rs_exists": mcp.is_file(),
        "mcp_no_gap_tools": False,
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_gap_bridge_marker": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if manifest.is_file():
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            cmds = {b.get("command") for b in (data.get("cli_bridges") or [])}
            alongside = set(data.get("mcp_closed_loop_alongside") or [])
            public = data.get("public_cloud_run") or {}
            required["manifest_ticket"] = data.get("ticket") == "SELFOPT-1703"
            required["manifest_playbook_mode"] = (
                data.get("bridge_mode") == "cursor_agent_playbook"
            )
            required["manifest_no_mcp_growth"] = (
                data.get("mcp_surface_growth") == "none"
            )
            required["manifest_three_clis"] = (
                "architect-inventory" in cmds
                and "host-parse" in cmds
                and "self-optimize" in cmds
            )
            required["manifest_alongside_closed_loop"] = (
                "ingest_heal_queue" in alongside and "run_closed_loop" in alongside
            )
            required["manifest_edge"] = public.get("allow_tools") == "autonomy-edge"
        except json.JSONDecodeError:
            pass
        text = manifest.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MANIFEST_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if cli.is_file():
        ct = cli.read_text(encoding="utf-8")
        required["cli_has_three_commands"] = (
            '"architect-inventory"' in ct
            and '"host-parse"' in ct
            and '"self-optimize"' in ct
        )
    if mcp.is_file():
        mt = mcp.read_text(encoding="utf-8")
        named = set(re.findall(r'name:\s*"([a-z0-9_]+)"', mt))
        forbidden = {
            "architect-inventory",
            "host-parse",
            "self-optimize",
            "run_architect_inventory",
            "run_host_parse",
            "run_self_optimize",
        }
        required["mcp_no_gap_tools"] = not (named & forbidden)
    if smoke.is_file():
        st = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in st
        required["smoke_gap_bridge_marker"] = "mcp_gap_bridge_smoke" in st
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
        "bridge_mode": "cursor_agent_playbook",
        "mcp_surface_growth": "none",
    }


def check_edge_gate_markers(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL
    entry = root / ENTRYPOINT_REL
    docs = root / DOCS_REL_PATH
    required = {
        "allowlist_exists": allow.is_file(),
        "edge_tools_marker": False,
        "edge_denylist_marker": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
        "docs_z3": False,
        "docs_bmc": False,
        "docs_decoder": False,
        "docs_gates_enabled": False,
    }
    if allow.is_file():
        at = allow.read_text(encoding="utf-8")
        required["edge_tools_marker"] = "AUTONOMY_EDGE_TOOLS" in at
        required["edge_denylist_marker"] = "EDGE_MUTATOR_DENYLIST" in at
    if entry.is_file():
        et = entry.read_text(encoding="utf-8")
        required["entrypoint_autonomy_edge"] = "autonomy-edge" in et
        required["entrypoint_not_all"] = not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", et
        )
    if docs.is_file():
        dt = docs.read_text(encoding="utf-8")
        lower = dt.lower()
        required["docs_z3"] = "Z3" in dt
        required["docs_bmc"] = "BMC" in dt
        required["docs_decoder"] = "decoder" in lower
        required["docs_gates_enabled"] = (
            "remain enabled" in lower
            or "do not disable" in lower
            or "gates remain" in lower
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL,
        "public_edge_allow_tools": "autonomy-edge",
        "never_disable_z3_bmc_decoder": True,
        "widens_public_cloud_run": False,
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
        "mentions_selfopt_1703": "SELFOPT-1703" in text,
        "mentions_smoke": "smoke_mcp_gap_bridge" in text,
        "mentions_dry_run": "--dry-run" in text,
        "mentions_architect": "architect-inventory" in text,
        "mentions_host_parse": "host-parse" in text,
        "mentions_self_optimize": "self-optimize" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "mentions_edge": "autonomy-edge" in text,
        "mentions_closed_loop": "run_closed_loop" in text,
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


async def dispatch_cli_mcp_contracts(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_cli_mcp_contracts, root)


async def dispatch_edge_gate_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_gate_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_mcp_gap_bridge(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1703 MCP gap bridge checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    contracts_t = asyncio.create_task(dispatch_cli_mcp_contracts(root))
    edge_t = asyncio.create_task(dispatch_edge_gate_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, contracts, edge, validate = await asyncio.gather(
        runbook_t, contracts_t, edge_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "cli_mcp_contracts": contracts,
        "edge_gate_markers": edge,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(MCP_GAP_BRIDGE_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "mcp_gap_bridge": True,
        "bridge_mode": "cursor_agent_playbook",
        "mcp_surface_growth": "none",
        "public_edge_allow_tools": "autonomy-edge",
        "requires_live_private_host": False,
        "widens_public_cloud_run": False,
        "never_disable_z3_bmc_decoder": True,
    }
