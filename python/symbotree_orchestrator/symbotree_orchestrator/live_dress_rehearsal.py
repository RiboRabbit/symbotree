"""Async CLOUD-1606 live dress rehearsal validation (LangGraph node).

Fans concurrent structural checks without blocking the event loop:

* Ops runbook presence (cold-start, free-tier/credit headroom, disable/rollback)
* Smoke script contract (tools/list → query_ast_node → run_sast_scan)
* Dockerfile fixture + epic closure markers
* Offline validate/--dry-run mock (no live Cloud Run URL / GCP credentials)

Never requires GCP credentials and never embeds secret values.
"""

from __future__ import annotations

import asyncio
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md"
EPIC_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md"
ADR_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
SMOKE_REL_PATH = "scripts/smoke_live_dress_rehearsal.py"
VALIDATE_REL_PATH = "scripts/validate_live_dress_rehearsal.sh"
DOCKERFILE_REL_PATH = "Dockerfile"
FIXTURE_PATH = "/work/samples/hello/hello.py"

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

LIVE_DRESS_REHEARSAL_CHUNKS: list[str] = [
    "runbook_ops",
    "smoke_contract",
    "fixture_and_epic",
    "validate_script",
]


def check_runbook_ops(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "mentions_cloud_1601": False,
        "mentions_cold_start": False,
        "mentions_free_tier": False,
        "mentions_headroom_or_budget": False,
        "mentions_disable": False,
        "mentions_rollback": False,
        "mentions_traffic": False,
        "mentions_autonomy_1501": False,
        "mentions_short_smoke": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_cloud_1601"] = "CLOUD-1601" in text
        required["mentions_cold_start"] = "cold" in lower and "start" in lower
        required["mentions_free_tier"] = "free-tier" in lower or "free tier" in lower
        required["mentions_headroom_or_budget"] = any(
            marker in lower for marker in ("headroom", "credit", "budget")
        )
        required["mentions_disable"] = "disable" in lower
        required["mentions_rollback"] = "rollback" in lower
        required["mentions_traffic"] = "traffic" in lower
        required["mentions_autonomy_1501"] = "AUTONOMY-1501" in text
        required["mentions_short_smoke"] = (
            "short" in lower and "smoke" in lower
        ) or "hosted smoke" in lower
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


def check_smoke_contract(root: Path) -> dict[str, Any]:
    path = root / SMOKE_REL_PATH
    required = {
        "smoke_exists": path.is_file(),
        "executable": False,
        "dry_run_flag": False,
        "tools_list": False,
        "query_ast_node": False,
        "run_sast_scan": False,
        "remote_url_env": False,
        "rpc_token_env": False,
        "fixture_path": False,
        "not_soak": False,
        "short_hosted_smoke": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["executable"] = bool(path.stat().st_mode & 0o111)
        required["dry_run_flag"] = "--dry-run" in text
        required["tools_list"] = "tools/list" in text
        required["query_ast_node"] = "query_ast_node" in text
        required["run_sast_scan"] = "run_sast_scan" in text
        required["remote_url_env"] = "SYMBOTREE_REMOTE_URL" in text
        required["rpc_token_env"] = "SYMBOTREE_RPC_TOKEN" in text
        required["fixture_path"] = FIXTURE_PATH in text
        required["not_soak"] = "not_autonomy_1501_soak" in text
        required["short_hosted_smoke"] = "short_hosted_smoke" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{SMOKE_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": SMOKE_REL_PATH,
    }


def check_fixture_and_epic(root: Path) -> dict[str, Any]:
    dockerfile = root / DOCKERFILE_REL_PATH
    epic = root / EPIC_REL_PATH
    adr = root / ADR_REL_PATH
    required = {
        "dockerfile_exists": dockerfile.is_file(),
        "fixture_in_dockerfile": False,
        "epic_exists": epic.is_file(),
        "epic_mentions_1606": False,
        "epic_closure": False,
        "adr_exists": adr.is_file(),
        "local_fixture_sample": (root / "samples/hello/hello.py").is_file(),
    }
    if dockerfile.is_file():
        df = dockerfile.read_text(encoding="utf-8")
        required["fixture_in_dockerfile"] = "samples/hello/hello.py" in df and FIXTURE_PATH in df
    if epic.is_file():
        text = epic.read_text(encoding="utf-8")
        required["epic_mentions_1606"] = "CLOUD-1606" in text
        lower = text.lower()
        required["epic_closure"] = (
            "complete" in lower or "closed" in lower or "implemented" in lower
        ) and ("CLOUD-1606" in text)
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "fixture_path": FIXTURE_PATH,
        "path": DOCKERFILE_REL_PATH,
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
        "mentions_cold_start": "cold" in text.lower() and "start" in text.lower(),
        "mentions_rollback": "rollback" in text.lower(),
        "mentions_free_tier": "free-tier" in text.lower() or "free.tier" in text.lower(),
        "mentions_smoke": "smoke_live_dress_rehearsal" in text,
        "mentions_dry_run": "--dry-run" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "mentions_cloud_1606": "CLOUD-1606" in text,
        "live_gate_optional": "--live" in text,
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


async def dispatch_runbook_ops(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_runbook_ops, root)


async def dispatch_smoke_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_smoke_contract, root)


async def dispatch_fixture_and_epic(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_fixture_and_epic, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_live_dress_rehearsal(root: Path) -> dict[str, Any]:
    """Fan CLOUD-1606 live dress rehearsal checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_ops(root))
    smoke_t = asyncio.create_task(dispatch_smoke_contract(root))
    fixture_t = asyncio.create_task(dispatch_fixture_and_epic(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, smoke, fixture, validate = await asyncio.gather(
        runbook_t, smoke_t, fixture_t, validate_t
    )
    chunks = {
        "runbook_ops": runbook,
        "smoke_contract": smoke,
        "fixture_and_epic": fixture,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(LIVE_DRESS_REHEARSAL_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "fixture_path": FIXTURE_PATH,
        "short_hosted_smoke": True,
        "replaces_autonomy_1501_soak": False,
        "requires_gcp_credentials": False,
        "requires_live_cloud_run": False,
    }
