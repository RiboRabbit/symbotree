"""Async CTXPACK-1802 session-accounting / Cursor default-on validation (LangGraph).

Fans concurrent *structural* checks against config, prompt-pack, harness,
allowlist, and catalog without requiring a live ``symbotreed`` process:

* Config / prompt-pack contracts: ``.cursor/mcp.json``, local example +
  dashboard snippet, agent rules, prompt pack, runbook.
* Session metrics: offline ``session_token_accounting`` DoD
  (``session_reduction_ratio >= 0.40``, file-body ``>= 0.75``,
  ``context_loss=false``, ``approx_cl100k_offline`` tokenizer lock).
* Secret hygiene: no plaintext token / key literals in CTXPACK-1802 artifacts.
* Public Cloud Run edge invariant: ``pack_context`` remains in autonomy /
  local default and absent from ``AUTONOMY_EDGE_TOOLS``.
* Catalog: CTXPACK-1802 ``implemented``; CTXPACK-1800 has no pending tickets;
  ``next_open`` is none.

Never requires a live daemon, a private host, or GPU/model weights, and never
embeds or asserts against a plaintext secret value.
"""

from __future__ import annotations

import asyncio
import json
import re
from pathlib import Path
from typing import Any

MCP_JSON_REL = ".cursor/mcp.json"
EXAMPLE_JSON_REL = "docs/project-files/08-ctxpack/cursor-mcp-local-pack.json.example"
DASHBOARD_SNIPPET_REL = "docs/project-files/08-ctxpack/cursor-mcp-dashboard-local.snippet.json"
RULES_REL = ".cursor/rules/ctxpack-pack-context.mdc"
PROMPT_PACK_REL = "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
RUNBOOK_REL = "docs/project-files/08-ctxpack/CTXPACK-1802-cursor-default-on.md"
HARNESS_REL = "scripts/session_token_accounting.py"
SMOKE_REL = "scripts/smoke_session_accounting.py"
VALIDATE_REL = "scripts/validate_session_accounting.sh"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
TICKETS_REL = "agents/tickets.yaml"
BENCHMARK_REL = "samples/benchmark"

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"
SESSION_REDUCTION_TARGET = 0.40
FILE_BODY_REDUCTION_TARGET = 0.75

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
    (
        "hardcoded_bearer",
        re.compile(r"(?i)Bearer\s+[A-Za-z0-9_\-]{16,}"),
    ),
]

SESSION_ACCOUNTING_CHUNKS: list[str] = [
    "config_prompt_pack_contract",
    "session_metrics",
    "secret_hygiene",
    "edge_invariant",
    "catalog_status",
]


def _load_server(data: dict[str, Any], key: str = "symbotree-local-pack") -> dict[str, Any]:
    if "mcpServers" in data:
        return (data.get("mcpServers") or {}).get(key) or {}
    if data.get("command"):
        return data
    return data.get(key) or {}


def check_config_prompt_pack_contract(root: Path) -> dict[str, Any]:
    paths = {
        "mcp_json": root / MCP_JSON_REL,
        "example_json": root / EXAMPLE_JSON_REL,
        "dashboard_snippet": root / DASHBOARD_SNIPPET_REL,
        "rules": root / RULES_REL,
        "prompt_pack": root / PROMPT_PACK_REL,
        "runbook": root / RUNBOOK_REL,
        "harness": root / HARNESS_REL,
        "smoke": root / SMOKE_REL,
        "validate": root / VALIDATE_REL,
    }
    required: dict[str, Any] = {f"{name}_exists": path.is_file() for name, path in paths.items()}
    required.update(
        {
            "local_url_in_mcp_json": False,
            "split_url_argv": False,
            "comprehend_default": False,
            "edit_h_node": False,
            "never_raw_cat": False,
            "schema_ref_documented": False,
            "session_ratio_documented": False,
            "bridge_script_referenced": False,
        }
    )
    secret_hits: list[str] = []

    # MCP JSON contracts
    for label, rel in (
        ("mcp_json", MCP_JSON_REL),
        ("example_json", EXAMPLE_JSON_REL),
        ("dashboard_snippet", DASHBOARD_SNIPPET_REL),
    ):
        path = root / rel
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{rel}:{name}")
        try:
            data = json.loads(text)
        except json.JSONDecodeError:
            continue
        srv = _load_server(data)
        args = srv.get("args") or []
        if srv.get("command") == "python3" and "--url" in args:
            idx = args.index("--url")
            url = str(args[idx + 1]) if idx + 1 < len(args) else ""
            if url.startswith(("http://127.0.0.1:", "http://localhost:")):
                required["local_url_in_mcp_json"] = True
            if not any(isinstance(a, str) and a.startswith("--url ") for a in args):
                required["split_url_argv"] = True
            if any(isinstance(a, str) and a.endswith("scripts/cursor_remote_mcp.py") for a in args):
                required["bridge_script_referenced"] = True

    # Docs / rules contracts
    doc_bits: list[str] = []
    for rel in (RULES_REL, PROMPT_PACK_REL, RUNBOOK_REL):
        path = root / rel
        if path.is_file():
            doc_bits.append(path.read_text(encoding="utf-8"))
    joined = "\n".join(doc_bits)
    required["comprehend_default"] = "comprehend" in joined and "pack_context" in joined
    required["edit_h_node"] = "H_node" in joined and "edit" in joined
    required["never_raw_cat"] = (
        "raw-cat" in joined or "raw-`cat`" in joined or "Never raw" in joined
    )
    required["schema_ref_documented"] = (
        "schema_ref" in joined or "symbotree-stream-schema-v1" in joined
    )
    required["session_ratio_documented"] = "session_reduction_ratio" in joined and (
        "0.40" in joined or "40%" in joined or "≥40%" in joined
    )

    required["secret_hygiene"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
    }


def check_session_metrics(root: Path) -> dict[str, Any]:
    """Run the offline harness (no live daemon) and assert DoD metrics."""
    required = {
        "harness_importable": False,
        "tokenizer_lock": False,
        "session_reduction_ok": False,
        "file_body_reduction_ok": False,
        "context_loss_false": False,
        "tokenizer_id": False,
    }
    details: dict[str, Any] = {}
    try:
        import sys

        scripts = str(root / "scripts")
        if scripts not in sys.path:
            sys.path.insert(0, scripts)
        from session_token_accounting import (  # type: ignore
            ApproxCl100kTokenizer,
            build_session_report,
        )

        required["harness_importable"] = True
        tok = ApproxCl100kTokenizer()
        required["tokenizer_lock"] = tok.count("int main() { return 0; }") == 9
        report = build_session_report(root)
        details = {
            "session_reduction_ratio": report.session_reduction_ratio,
            "file_body_reduction_ratio": report.file_body_reduction_ratio,
            "context_loss": report.context_loss,
            "tokenizer": report.tokenizer,
            "raw_total": report.raw["total_tokens"],
            "packed_total": report.packed["total_tokens"],
            "ok": report.ok,
        }
        required["session_reduction_ok"] = (
            report.session_reduction_ratio + 1e-12 >= SESSION_REDUCTION_TARGET
        )
        required["file_body_reduction_ok"] = (
            report.file_body_reduction_ratio + 1e-12 >= FILE_BODY_REDUCTION_TARGET
        )
        required["context_loss_false"] = report.context_loss is False
        required["tokenizer_id"] = report.tokenizer == "approx_cl100k_offline"
    except Exception as exc:  # noqa: BLE001
        details["error"] = str(exc)
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "details": details,
        "session_target": SESSION_REDUCTION_TARGET,
        "file_body_target": FILE_BODY_REDUCTION_TARGET,
        "requires_live_daemon": False,
    }


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    rels = [
        MCP_JSON_REL,
        EXAMPLE_JSON_REL,
        DASHBOARD_SNIPPET_REL,
        RULES_REL,
        PROMPT_PACK_REL,
        RUNBOOK_REL,
        HARNESS_REL,
        SMOKE_REL,
        VALIDATE_REL,
    ]
    hits: list[str] = []
    for rel in rels:
        path = root / rel
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(f"{rel}:{name}")
    return {
        "ok": not hits,
        "skipped": False,
        "secret_hits": hits,
        "secret_id": SECRET_ID,
        "requires_live_daemon": False,
    }


def check_edge_invariant(root: Path) -> dict[str, Any]:
    path = root / ALLOWLIST_REL
    text = path.read_text(encoding="utf-8") if path.is_file() else ""
    edge_block = ""
    marker = "pub const AUTONOMY_EDGE_TOOLS"
    if marker in text:
        edge_block = text.split(marker, 1)[1].split("];", 1)[0]
    autonomy_block = ""
    auto_marker = "pub const AUTONOMY_READONLY_TOOLS"
    if auto_marker in text:
        autonomy_block = text.split(auto_marker, 1)[1].split("];", 1)[0]
    required = {
        "allowlist_exists": path.is_file(),
        "pack_context_in_autonomy": '"pack_context"' in autonomy_block,
        "pack_context_absent_from_edge": '"pack_context"' not in edge_block,
        "edge_tool_list_unchanged": all(f'"{t}"' in edge_block for t in PRE_CTXPACK_EDGE_TOOLS)
        and edge_block.count('"') // 2 == len(PRE_CTXPACK_EDGE_TOOLS),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
    }


def check_catalog_status(root: Path) -> dict[str, Any]:
    tickets_path = root / TICKETS_REL
    benchmark_dir = root / BENCHMARK_REL
    required = {
        "tickets_exist": tickets_path.is_file(),
        "ctxpack_1801_implemented": False,
        "ctxpack_1802_implemented": False,
        "no_pending_ctxpack": False,
        "epic_prior_tickets_implemented": False,
        "benchmark_fixtures_present": benchmark_dir.is_dir(),
        "catalog_next_open_none": False,
    }
    next_open: str | None = None
    if tickets_path.is_file():
        text = tickets_path.read_text(encoding="utf-8")
        m_1801 = re.search(
            r"- id: CTXPACK-1801\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            text,
        )
        required["ctxpack_1801_implemented"] = bool(m_1801 and m_1801.group(1) == "implemented")
        m_1802 = re.search(
            r"- id: CTXPACK-1802\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            text,
        )
        required["ctxpack_1802_implemented"] = bool(m_1802 and m_1802.group(1) == "implemented")
        pending_ctxpack = re.findall(
            r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
            text,
        )
        required["no_pending_ctxpack"] = not pending_ctxpack
        prior_missing: list[str] = []
        for prefix in ("AUTONOMY-15", "CLOUD-16", "SELFOPT-17"):
            pending = re.findall(
                rf"- id: ({re.escape(prefix)}\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
                text,
            )
            prior_missing.extend(pending)
        required["epic_prior_tickets_implemented"] = not prior_missing
        try:
            from symbotree_orchestrator.catalog import load_catalog

            catalog = load_catalog(tickets_path)
            nxt = catalog.next_open()
            next_open = None if nxt is None else nxt.id
            required["catalog_next_open_none"] = nxt is None
        except Exception:  # noqa: BLE001
            # Fallback: if no pending CTXPACK and 1802 implemented, treat as closed.
            required["catalog_next_open_none"] = (
                required["no_pending_ctxpack"] and required["ctxpack_1802_implemented"]
            )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": TICKETS_REL,
        "catalog_next_open": next_open,
    }


async def dispatch_config_prompt_pack_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_config_prompt_pack_contract, root)


async def dispatch_session_metrics(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_session_metrics, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_edge_invariant(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_invariant, root)


async def dispatch_catalog_status(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_catalog_status, root)


async def verify_session_accounting(root: Path) -> dict[str, Any]:
    """Fan CTXPACK-1802 session-accounting structural checks concurrently.

    Every check is offline — no live ``symbotreed``, private host, or GPU.
    """
    config_t = asyncio.create_task(dispatch_config_prompt_pack_contract(root))
    metrics_t = asyncio.create_task(dispatch_session_metrics(root))
    secret_t = asyncio.create_task(dispatch_secret_hygiene(root))
    edge_t = asyncio.create_task(dispatch_edge_invariant(root))
    catalog_t = asyncio.create_task(dispatch_catalog_status(root))
    config, metrics, secret, edge, catalog = await asyncio.gather(
        config_t, metrics_t, secret_t, edge_t, catalog_t
    )
    chunks = {
        "config_prompt_pack_contract": config,
        "session_metrics": metrics,
        "secret_hygiene": secret,
        "edge_invariant": edge,
        "catalog_status": catalog,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(SESSION_ACCOUNTING_CHUNKS),
        "chunks": chunks,
        "ticket": "CTXPACK-1802",
        "tool_name": "pack_context",
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "catalog_next_open": catalog.get("catalog_next_open"),
        "session_reduction_ratio": (metrics.get("details") or {}).get("session_reduction_ratio"),
        "file_body_reduction_ratio": (metrics.get("details") or {}).get(
            "file_body_reduction_ratio"
        ),
    }
