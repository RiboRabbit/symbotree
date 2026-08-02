"""Async SELFOPT-1704 full Cursor self-heal iteration validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* Iteration runbook + agent prompt pack
* Manifest / sandbox / promote-status / durable-fixture contracts
* Autonomy-edge + never-force-push-main markers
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
    "docs/project-files/07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md"
)
PROMPT_PACK_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1704-agent-prompt-pack.md"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
MANIFEST_REL_PATH = "deploy/private-plane/full-heal-iteration.manifest.json"
SMOKE_REL_PATH = "scripts/smoke_full_heal_iteration.py"
VALIDATE_REL_PATH = "scripts/validate_full_heal_iteration.sh"
RUN_REL_PATH = "scripts/run_full_heal_iteration.sh"
CLOSED_LOOP_REL = "crates/symbotree-bootstrap/src/closed_loop.rs"
MCP_RS_REL = "crates/symbotree-daemon/src/mcp.rs"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL = "scripts/cloud_run_entrypoint.sh"
SANDBOX_DIR = ".symbotree/closed-loop-sandbox"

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

FULL_HEAL_ITERATION_CHUNKS: list[str] = [
    "runbook_docs",
    "sandbox_promote_contracts",
    "edge_force_push_markers",
    "validate_script",
]


def check_runbook_docs(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    pack = root / PROMPT_PACK_REL_PATH
    epic = root / EPIC_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "prompt_pack_exists": pack.is_file(),
        "epic_exists": epic.is_file(),
        "mentions_ingest": False,
        "mentions_closed_loop": False,
        "mentions_list_promote": False,
        "mentions_main_untouched": False,
        "mentions_sandbox": False,
        "mentions_prompt_pack": False,
        "mentions_autonomy_edge": False,
        "prompt_has_iteration_tools": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_ingest"] = "ingest_heal_queue" in text
        required["mentions_closed_loop"] = "run_closed_loop" in text
        required["mentions_list_promote"] = "list_promote_status" in text
        required["mentions_main_untouched"] = "main_untouched" in text
        required["mentions_sandbox"] = SANDBOX_DIR in text
        required["mentions_prompt_pack"] = "prompt pack" in lower
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{DOCS_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if pack.is_file():
        pt = pack.read_text(encoding="utf-8")
        required["prompt_has_iteration_tools"] = (
            "ingest_heal_queue" in pt
            and "run_closed_loop" in pt
            and "list_promote_status" in pt
            and "main_untouched" in pt
        )
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(pt):
                secret_hits.append(f"{PROMPT_PACK_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": DOCS_REL_PATH,
        "prompt_pack": PROMPT_PACK_REL_PATH,
    }


def check_sandbox_promote_contracts(root: Path) -> dict[str, Any]:
    manifest = root / MANIFEST_REL_PATH
    smoke = root / SMOKE_REL_PATH
    run_script = root / RUN_REL_PATH
    closed_loop = root / CLOSED_LOOP_REL
    mcp = root / MCP_RS_REL
    required = {
        "manifest_exists": manifest.is_file(),
        "manifest_ticket": False,
        "manifest_prompt_mode": False,
        "manifest_sandbox": False,
        "manifest_main_untouched": False,
        "manifest_steps": False,
        "manifest_edge": False,
        "closed_loop_exists": closed_loop.is_file(),
        "closed_loop_sandbox": False,
        "closed_loop_main_untouched": False,
        "mcp_rs_exists": mcp.is_file(),
        "mcp_has_iteration_tools": False,
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_marker": False,
        "run_script_exists": run_script.is_file(),
        "durable_poisoned": (root / "samples/heal-queue/poisoned_bug.c").is_file(),
        "durable_known_bug": (root / "samples/heal-queue/known_bug.rs").is_file(),
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if manifest.is_file():
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            tools = {s.get("tool") for s in (data.get("iteration_steps") or [])}
            public = data.get("public_cloud_run") or {}
            required["manifest_ticket"] = data.get("ticket") == "SELFOPT-1704"
            required["manifest_prompt_mode"] = (
                data.get("iteration_mode") == "cursor_agent_prompt_pack"
            )
            required["manifest_sandbox"] = data.get("sandbox_dir") == SANDBOX_DIR
            required["manifest_main_untouched"] = (
                data.get("main_untouched_required") is True
                and data.get("force_push_main") is False
            )
            required["manifest_steps"] = (
                "ingest_heal_queue" in tools
                and "run_closed_loop" in tools
                and "list_promote_status" in tools
            )
            required["manifest_edge"] = public.get("allow_tools") == "autonomy-edge"
        except json.JSONDecodeError:
            pass
        text = manifest.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MANIFEST_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if closed_loop.is_file():
        ct = closed_loop.read_text(encoding="utf-8")
        required["closed_loop_sandbox"] = "closed-loop-sandbox" in ct
        required["closed_loop_main_untouched"] = "main_untouched" in ct
    if mcp.is_file():
        mt = mcp.read_text(encoding="utf-8")
        named = set(re.findall(r'name:\s*"([a-z0-9_]+)"', mt))
        required["mcp_has_iteration_tools"] = {
            "ingest_heal_queue",
            "run_closed_loop",
            "list_promote_status",
        }.issubset(named)
    if smoke.is_file():
        st = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in st
        required["smoke_marker"] = "full_heal_iteration_smoke" in st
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
        "sandbox_dir": SANDBOX_DIR,
        "iteration_mode": "cursor_agent_prompt_pack",
    }


def check_edge_force_push_markers(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL
    entry = root / ENTRYPOINT_REL
    docs = root / DOCS_REL_PATH
    required = {
        "allowlist_exists": allow.is_file(),
        "edge_tools_marker": False,
        "edge_denylist_marker": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
        "docs_never_force_push": False,
        "docs_main_untouched": False,
        "docs_private_mutation": False,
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
        required["docs_never_force_push"] = (
            "force-push" in lower or "force_push_main" in dt
        )
        required["docs_main_untouched"] = "main_untouched" in dt
        required["docs_private_mutation"] = (
            "private" in lower and ("mutation" in lower or "heal" in lower)
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL,
        "public_edge_allow_tools": "autonomy-edge",
        "force_push_main": False,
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
        "mentions_selfopt_1704": "SELFOPT-1704" in text,
        "mentions_smoke": "smoke_full_heal_iteration" in text,
        "mentions_dry_run": "--dry-run" in text,
        "mentions_ingest": "ingest_heal_queue" in text,
        "mentions_closed_loop": "run_closed_loop" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_main_untouched": "main_untouched" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "mentions_edge": "autonomy-edge" in text,
        "mentions_prompt_pack": "prompt" in text.lower(),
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


async def dispatch_sandbox_promote_contracts(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_sandbox_promote_contracts, root)


async def dispatch_edge_force_push_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_force_push_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_full_heal_iteration(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1704 full heal iteration checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    contracts_t = asyncio.create_task(dispatch_sandbox_promote_contracts(root))
    edge_t = asyncio.create_task(dispatch_edge_force_push_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, contracts, edge, validate = await asyncio.gather(
        runbook_t, contracts_t, edge_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "sandbox_promote_contracts": contracts,
        "edge_force_push_markers": edge,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(FULL_HEAL_ITERATION_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "full_heal_iteration": True,
        "iteration_mode": "cursor_agent_prompt_pack",
        "sandbox_dir": SANDBOX_DIR,
        "main_untouched_required": True,
        "force_push_main": False,
        "public_edge_allow_tools": "autonomy-edge",
        "requires_live_private_host": False,
        "widens_public_cloud_run": False,
    }
