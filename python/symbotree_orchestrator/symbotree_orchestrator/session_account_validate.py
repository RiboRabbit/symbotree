"""Async CTXPACK-1802 session-accounting / default-on validation (LangGraph).

Fans concurrent *structural* checks (and an optional offline harness dispatch)
without requiring a live `symbotreed` process:

* Cursor config contract: `.cursor/mcp.json` points at local workspace
  `symbotreed` via the existing stdio bridge (`127.0.0.1:8741`), not the
  public Cloud Run edge.
* Agent rules / prompt pack: comprehend-default, single-hash edit,
  never-raw-cat, once-per-session schema_ref.
* Session metrics surface: harness + documented benchmark task list +
  STREAM-304 tokenizer reuse markers; DoD gates documented (≥40% session,
  ≥75% file-body, `context_loss=false`).
* Secret hygiene + public Cloud Run edge invariants unchanged.
* Catalog: CTXPACK-1802 `implemented`, no pending CTXPACK tickets,
  catalog next-open none.

Never requires a live daemon, private host, or GPU when the structural path
is used; the optional harness dispatch shells to
`scripts/session_token_account.py` only when a `symbotree` binary or cargo
is available.
"""

from __future__ import annotations

import asyncio
import json
import os
import re
import shutil
import subprocess
from pathlib import Path
from typing import Any

MCP_JSON_REL = ".cursor/mcp.json"
RULES_REL = ".cursor/rules/ctxpack-pack-context.mdc"
PROMPT_REL = "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
ACCOUNT_DOC_REL = "docs/project-files/08-ctxpack/CTXPACK-1802-session-accounting.md"
TASK_LIST_REL = "docs/project-files/08-ctxpack/benchmark-task-list.md"
EXAMPLE_MCP_REL = "docs/project-files/08-ctxpack/cursor-mcp-local.json.example"
HARNESS_REL = "scripts/session_token_account.py"
VALIDATE_REL = "scripts/validate_ctxpack_session_accounting.sh"
SMOKE_REL = "scripts/smoke_ctxpack_session_accounting.py"
SESSION_RS_REL = "crates/symbotree-stream/src/session_account.rs"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
PLATFORM_REL = "crates/symbotree-daemon/src/platform.rs"
MCP_RS_REL = "crates/symbotree-daemon/src/mcp.rs"
TICKETS_REL = "agents/tickets.yaml"
BENCHMARK_REL = "samples/benchmark"

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"

PRE_CTXPACK_EDGE_TOOLS: tuple[str, ...] = (
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_promote_status",
)

FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "rpc_token_assignment",
        re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

SESSION_ACCOUNT_CHUNKS: list[str] = [
    "cursor_config_contract",
    "prompt_pack_contract",
    "session_metrics_surface",
    "secret_hygiene",
    "edge_invariant",
    "catalog_status",
]


def check_cursor_config_contract(root: Path) -> dict[str, Any]:
    path = root / MCP_JSON_REL
    example = root / EXAMPLE_MCP_REL
    text = path.read_text(encoding="utf-8") if path.is_file() else ""
    example_text = example.read_text(encoding="utf-8") if example.is_file() else ""
    required = {
        "mcp_json_exists": path.is_file(),
        "example_exists": example.is_file(),
        "stdio_bridge": "cursor_remote_mcp.py" in text,
        "local_loopback": "127.0.0.1:8741" in text,
        "token_env_interpolation": "${env:SYMBOTREE_RPC_TOKEN}" in text
        or "${env:SYMBOTREE_RPC_TOKEN}" in example_text,
        "not_public_edge_default": PUBLIC_EDGE_URL not in text,
        "example_local_loopback": "127.0.0.1:8741" in example_text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing, "path": MCP_JSON_REL}


def check_prompt_pack_contract(root: Path) -> dict[str, Any]:
    rules = root / RULES_REL
    prompt = root / PROMPT_REL
    account_doc = root / ACCOUNT_DOC_REL
    task_list = root / TASK_LIST_REL
    blob = ""
    for p in (rules, prompt, account_doc, task_list):
        if p.is_file():
            blob += p.read_text(encoding="utf-8") + "\n"
    required = {
        "rules_exist": rules.is_file(),
        "prompt_exist": prompt.is_file(),
        "account_doc_exist": account_doc.is_file(),
        "task_list_exist": task_list.is_file(),
        "comprehend_default": "comprehend" in blob.lower(),
        "edit_single_hash": "H_node" in blob and "edit" in blob.lower(),
        "never_raw_cat": "raw-cat" in blob.lower() or "Never raw" in blob,
        "schema_ref": "symbotree-stream-schema-v1" in blob or "schema_ref" in blob,
        "session_reduction_40": "0.40" in blob or "≥40%" in blob or ">=40%" in blob,
        "approx_cl100k": "approx_cl100k" in blob,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_session_metrics_surface(root: Path) -> dict[str, Any]:
    harness = root / HARNESS_REL
    validate = root / VALIDATE_REL
    smoke = root / SMOKE_REL
    session_rs = root / SESSION_RS_REL
    platform = root / PLATFORM_REL
    mcp_rs = root / MCP_RS_REL
    bench = root / BENCHMARK_REL
    harness_text = harness.read_text(encoding="utf-8") if harness.is_file() else ""
    rs_text = session_rs.read_text(encoding="utf-8") if session_rs.is_file() else ""
    required = {
        "harness_exists": harness.is_file(),
        "validate_exists": validate.is_file(),
        "smoke_exists": smoke.is_file(),
        "session_rs_exists": session_rs.is_file(),
        "benchmark_fixtures": bench.is_dir(),
        "harness_approx_cl100k": "approx_cl100k" in harness_text,
        "harness_session_reduction": "session_reduction_ratio" in harness_text,
        "harness_task_list": "BENCHMARK_TASKS" in harness_text,
        "rs_reuses_tokenizer": "ApproxCl100kTokenizer" in rs_text,
        "rs_session_target": "SESSION_REDUCTION_TARGET" in rs_text,
        "pack_context_still_present": (root / MCP_RS_REL).is_file()
        and 'name: "pack_context"' in mcp_rs.read_text(encoding="utf-8")
        if (root / MCP_RS_REL).is_file()
        else False,
        "budget_clamp_still_present": "apply_response_budget_clamp"
        in (platform.read_text(encoding="utf-8") if platform.is_file() else ""),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    scan = [
        root / MCP_JSON_REL,
        root / "docs/project-files/08-ctxpack",
        root / HARNESS_REL,
        root / SMOKE_REL,
        root / VALIDATE_REL,
    ]
    hits: list[dict[str, str]] = []
    for path in scan:
        files = [path] if path.is_file() else list(path.rglob("*")) if path.is_dir() else []
        for fp in files:
            if not fp.is_file():
                continue
            try:
                text = fp.read_text(encoding="utf-8")
            except (UnicodeDecodeError, OSError):
                continue
            for name, pat in FORBIDDEN_SECRET_PATTERNS:
                if pat.search(text):
                    hits.append({"path": str(fp.relative_to(root)), "pattern": name})
    return {
        "ok": not hits,
        "secret_hits": hits,
        "secret_id": SECRET_ID,
        "skipped": False,
    }


def check_edge_invariant(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL
    text = allow.read_text(encoding="utf-8") if allow.is_file() else ""
    edge_block = ""
    marker = "pub const AUTONOMY_EDGE_TOOLS"
    if marker in text:
        edge_block = text.split(marker, 1)[1].split(";", 1)[0]
    present = tuple(
        name
        for name in PRE_CTXPACK_EDGE_TOOLS
        if f'"{name}"' in edge_block or f"'{name}'" in edge_block
    )
    required = {
        "allowlist_exists": allow.is_file(),
        "pack_context_not_in_edge": "pack_context" not in edge_block,
        "edge_tool_list_unchanged": present == PRE_CTXPACK_EDGE_TOOLS
        and "pack_context" not in edge_block,
        "mcp_json_not_edge": PUBLIC_EDGE_URL
        not in (
            (root / MCP_JSON_REL).read_text(encoding="utf-8")
            if (root / MCP_JSON_REL).is_file()
            else ""
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "edge_tools_found": list(present),
        "public_edge_url": PUBLIC_EDGE_URL,
        "widens_public_cloud_run": False,
    }


def check_catalog_status(root: Path) -> dict[str, Any]:
    tickets_path = root / TICKETS_REL
    text = tickets_path.read_text(encoding="utf-8") if tickets_path.is_file() else ""
    m_1801 = re.search(
        r"- id: CTXPACK-1801\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
        text,
    )
    m_1802 = re.search(
        r"- id: CTXPACK-1802\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
        text,
    )
    pending_ctx = re.findall(
        r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
        text,
    )
    prior_missing = []
    for prefix in ("AUTONOMY-15", "CLOUD-16", "SELFOPT-17"):
        pending = re.findall(
            rf"- id: ({re.escape(prefix)}\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
            text,
        )
        prior_missing.extend(pending)
    required = {
        "tickets_exist": tickets_path.is_file(),
        "ctxpack_1801_implemented": bool(m_1801 and m_1801.group(1) == "implemented"),
        "ctxpack_1802_implemented": bool(m_1802 and m_1802.group(1) == "implemented"),
        "no_pending_ctxpack": not pending_ctx,
        "epic_prior_tickets_implemented": not prior_missing,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "pending_ctxpack": pending_ctx,
        "path": TICKETS_REL,
    }


def maybe_run_session_harness(root: Path) -> dict[str, Any]:
    """Run the offline harness when cargo/binary is available; else skip."""
    has_cargo = shutil.which("cargo") is not None
    has_bin = any(
        (root / rel).is_file()
        for rel in ("target/debug/symbotree", "target/release/symbotree")
    ) or shutil.which("symbotree") is not None
    if not (has_cargo or has_bin):
        return {
            "ok": True,
            "skipped": True,
            "reason": "no cargo/symbotree binary; structural checks only",
            "requires_live_daemon": False,
        }
    harness = root / HARNESS_REL
    proc = subprocess.run(
        [os.environ.get("PYTHON", "python3"), str(harness)],
        cwd=str(root),
        check=False,
        capture_output=True,
        text=True,
        env={**os.environ, "RUST_LOG": "error"},
    )
    try:
        report = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return {
            "ok": False,
            "skipped": False,
            "error": f"harness non-JSON (rc={proc.returncode}): {proc.stderr[-1000:]}",
        }
    return {
        "ok": bool(report.get("ok")) and proc.returncode == 0,
        "skipped": False,
        "session_reduction_ratio": report.get("session_reduction_ratio"),
        "file_body_reduction_ratio": report.get("file_body_reduction_ratio"),
        "context_loss": report.get("context_loss"),
        "meets_session_target": report.get("meets_session_target"),
        "requires_live_daemon": False,
    }


async def dispatch_cursor_config_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_cursor_config_contract, root)


async def dispatch_prompt_pack_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_prompt_pack_contract, root)


async def dispatch_session_metrics_surface(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_session_metrics_surface, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_edge_invariant(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_invariant, root)


async def dispatch_catalog_status(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_catalog_status, root)


async def dispatch_session_harness(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(maybe_run_session_harness, root)


async def verify_session_account(
    root: Path, *, run_harness: bool = True
) -> dict[str, Any]:
    """Fan CTXPACK-1802 default-on / session-accounting checks concurrently."""
    tasks = [
        asyncio.create_task(dispatch_cursor_config_contract(root)),
        asyncio.create_task(dispatch_prompt_pack_contract(root)),
        asyncio.create_task(dispatch_session_metrics_surface(root)),
        asyncio.create_task(dispatch_secret_hygiene(root)),
        asyncio.create_task(dispatch_edge_invariant(root)),
        asyncio.create_task(dispatch_catalog_status(root)),
    ]
    if run_harness:
        tasks.append(asyncio.create_task(dispatch_session_harness(root)))
    results = await asyncio.gather(*tasks)
    chunks = {
        "cursor_config_contract": results[0],
        "prompt_pack_contract": results[1],
        "session_metrics_surface": results[2],
        "secret_hygiene": results[3],
        "edge_invariant": results[4],
        "catalog_status": results[5],
    }
    if run_harness:
        chunks["session_harness"] = results[6]
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "ticket": "CTXPACK-1802",
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "catalog_next_open": None,
        "catalog_epic_complete": "CTXPACK-1800",
    }
