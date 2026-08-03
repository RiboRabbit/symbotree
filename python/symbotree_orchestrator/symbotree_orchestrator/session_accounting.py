"""Async CTXPACK-1802 default-on / session-accounting validation (LangGraph).

Mirrors the CTXPACK-1801 `pack_context_validate` node: fans concurrent
*structural* checks against the shipped Cursor integration, the Rust harness,
the committed measurement artifact, and `agents/tickets.yaml`, without
requiring a live `symbotreed` process, a private host, a GPU, or a Cloud Run
call.

* Cursor config contract: `.cursor/mcp.json` carries the `symbotree-local`
  stdio entry pointing at `scripts/cursor_local_mcp.py`, which bridges stdio
  MCP onto the workspace daemon socket (no tunnel, no new server, no plaintext
  token) while leaving the Cloud Run entry intact, and scopes `pack_context` to
  its own session so a shared daemon never references a schema prefix a client
  was not sent (CTXPACK-1804).
* Prompt-pack contract: the always-applied agent rules and the ready-to-copy
  prompt pack state the default-on discipline (comprehend by default, never
  raw-read, `edit` needs one H_node, schema prefix once per session, budget
  clamp).
* Session metrics: the harness reuses the STREAM-304 tokenizer and the real
  `pack_context` dispatch point, and the committed report meets the
  CTXPACK-1800 DoD (>=40% session reduction, `context_loss=false`, per-file
  reduction still >=75%).
* Secret hygiene: no plaintext token / private-key literal in any CTXPACK-1802
  surface, and no unrestricted `SYMBOTREE_ALLOW_TOOLS=all` grant.
* Edge invariants + catalog: `pack_context` stays in the `autonomy` preset and
  out of `AUTONOMY_EDGE_TOOLS`, the public edge tool list is unchanged, and the
  catalog marks CTXPACK-1801..1804 implemented. Later CTXPACK tickets may be
  open — CTXPACK-1900 continues the epic — so the node reports the next open
  ticket rather than requiring an empty catalog.
"""

from __future__ import annotations

import asyncio
import json
import re
from pathlib import Path
from typing import Any

CURSOR_CONFIG_REL_PATH = ".cursor/mcp.json"
AGENT_RULES_REL_PATH = ".cursor/rules/symbotree-pack-context.mdc"
LOCAL_BRIDGE_REL_PATH = "scripts/cursor_local_mcp.py"
SMOKE_REL_PATH = "scripts/smoke_cursor_default_on.py"
VALIDATE_REL_PATH = "scripts/validate_session_accounting.sh"
DOCS_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-cursor-default-on-session-accounting.md"
PROMPT_PACK_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
REPORT_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"
HARNESS_REL_PATH = "crates/symbotree-daemon/src/session_accounting.rs"
HARNESS_BIN_REL_PATH = "crates/symbotree-daemon/src/bin/session_accounting.rs"
ALLOWLIST_REL_PATH = "crates/symbotree-daemon/src/allowlist.rs"
TASK_LIST_REL_PATH = "samples/benchmark/session/session-tasks.json"
BASELINE_PROMPT_REL_PATH = "samples/benchmark/session/baseline-system-prompt.md"
MANIFEST_REL_PATH = "samples/benchmark/MANIFEST.txt"
TICKETS_REL_PATH = "agents/tickets.yaml"

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"
LOCAL_SERVER_NAME = "symbotree-local"

#: CTXPACK-1800 DoD thresholds.
SESSION_REDUCTION_TARGET = 0.40
FILE_REDUCTION_TARGET = 0.75

#: The public Cloud Run `autonomy-edge` tool set, unchanged since CLOUD-1604.
PUBLIC_EDGE_TOOLS: tuple[str, ...] = (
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
        re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*[=:]\s*['\"][^'\"${}]{8,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

#: A mention of the unrestricted grant is expected in prohibitions ("never set
#: SYMBOTREE_ALLOW_TOOLS=all"); only an actual grant is a finding.
NEGATION_WORDS: tuple[str, ...] = ("never", "not ", "no ", "avoid", "forbid", "without")

SESSION_ACCOUNTING_CHUNKS: list[str] = [
    "cursor_config_contract",
    "prompt_pack_contract",
    "session_metrics",
    "secret_hygiene",
    "edge_and_catalog",
]

#: Surfaces scanned for secret hygiene / allowlist grants.
SCANNED_SURFACES: tuple[str, ...] = (
    CURSOR_CONFIG_REL_PATH,
    AGENT_RULES_REL_PATH,
    LOCAL_BRIDGE_REL_PATH,
    SMOKE_REL_PATH,
    VALIDATE_REL_PATH,
    DOCS_REL_PATH,
    PROMPT_PACK_REL_PATH,
    REPORT_REL_PATH,
    TASK_LIST_REL_PATH,
    BASELINE_PROMPT_REL_PATH,
)


def _read(root: Path, rel: str) -> str:
    path = root / rel
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def _load_json(root: Path, rel: str) -> dict[str, Any]:
    text = _read(root, rel)
    if not text:
        return {}
    try:
        parsed = json.loads(text)
    except json.JSONDecodeError:
        return {}
    return parsed if isinstance(parsed, dict) else {}


def check_cursor_config_contract(root: Path) -> dict[str, Any]:
    config = _load_json(root, CURSOR_CONFIG_REL_PATH)
    servers = config.get("mcpServers") or {}
    local = servers.get(LOCAL_SERVER_NAME) or {}
    args = " ".join(local.get("args") or [])
    env = local.get("env") or {}
    bridge = _read(root, LOCAL_BRIDGE_REL_PATH)
    required = {
        "config_exists": (root / CURSOR_CONFIG_REL_PATH).is_file(),
        "local_server_entry": bool(local),
        "stdio_command": local.get("command") in ("python3", "python"),
        "points_at_local_bridge": "cursor_local_mcp.py" in args,
        "uses_workspace_folder": "${workspaceFolder}" in args,
        "no_tunnel_for_local": "--url" not in args and "https://" not in args,
        "no_plaintext_token_in_config": all(
            (not value) or str(value).startswith("${") for value in env.values()
        ),
        "cloud_run_entry_preserved": "symbotree-cloud-run" in servers,
        "bridge_exists": bool(bridge),
        "bridge_uses_unix_socket": "open_unix_connection" in bridge,
        "bridge_reuses_symbotreed": "symbotreed" in bridge,
        "bridge_speaks_mcp": "tools/call" in bridge and "tools/list" in bridge,
        "bridge_adds_no_server": "asyncio.start_server" not in bridge,
        # CTXPACK-1804: the once-per-session prefix is only honest if each
        # client owns a session scope the daemon cannot infer for itself.
        "bridge_scopes_pack_session": "scope_pack_session" in bridge
        and "default_session_id" in bridge,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": CURSOR_CONFIG_REL_PATH,
        "servers": sorted(servers),
    }


def check_prompt_pack_contract(root: Path) -> dict[str, Any]:
    rules = _read(root, AGENT_RULES_REL_PATH)
    rules_lower = rules.lower()
    pack = _read(root, PROMPT_PACK_REL_PATH)
    doc = _read(root, DOCS_REL_PATH)
    required = {
        "rules_exist": bool(rules),
        "rules_always_applied": "alwaysapply: true" in rules_lower,
        "rules_comprehend_default": "comprehend" in rules_lower,
        "rules_forbid_raw_read": "raw-read" in rules_lower or "raw read" in rules_lower,
        "rules_edit_single_hash": "h_node" in rules_lower,
        "rules_schema_prefix_once": "symbotree-stream-schema-v1" in rules,
        "rules_budget_clamp": "clamped" in rules_lower,
        "prompt_pack_exists": bool(pack),
        "pack_states_rules": "R1" in pack and "R7" in pack,
        "pack_forbids_raw_read": "NEVER RAW-READ" in pack,
        "pack_edit_single_hash": "EXACTLY ONE H_node" in pack,
        "pack_references_validate": "validate_session_accounting.sh" in pack,
        "doc_exists": bool(doc),
        "doc_documents_task_list": "session-tasks.json" in doc,
        "doc_documents_targets": "40%" in doc and "75%" in doc,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "rules_path": AGENT_RULES_REL_PATH,
        "prompt_pack_path": PROMPT_PACK_REL_PATH,
    }


def check_session_metrics(root: Path) -> dict[str, Any]:
    harness = _read(root, HARNESS_REL_PATH)
    report = _load_json(root, REPORT_REL_PATH)
    stream = report.get("stream_304") or {}
    tasks = _load_json(root, TASK_LIST_REL_PATH)
    covered = {p for task in tasks.get("tasks", []) for p in task.get("paths", [])}
    fixtures = [
        line.strip()
        for line in _read(root, MANIFEST_REL_PATH).splitlines()
        if line.strip()
    ]
    session_ratio = float(report.get("session_reduction_ratio") or 0.0)
    file_ratio = float(stream.get("min_file_reduction_ratio") or 0.0)
    required = {
        "harness_exists": bool(harness),
        "harness_bin_exists": (root / HARNESS_BIN_REL_PATH).is_file(),
        "validate_script_exists": (root / VALIDATE_REL_PATH).is_file(),
        "smoke_script_exists": (root / SMOKE_REL_PATH).is_file(),
        "reuses_stream_304_tokenizer": "ApproxCl100kTokenizer" in harness,
        "reuses_pack_context_dispatch": 'dispatch_tool("pack_context"' in harness,
        "counts_system_prompt": "system_prompt_tokens" in harness,
        "counts_tool_schemas": "tool_schema_tokens" in harness,
        "counts_history": "billed_prompt_tokens" in harness,
        "counts_tool_replies": "tool_reply_tokens" in harness,
        "packed_arm_pays_rules": "PACKED_AGENT_RULES" in harness,
        "task_list_covers_suite": bool(fixtures) and all(f in covered for f in fixtures),
        "report_exists": bool(report),
        "report_ticket": report.get("ticket") == "CTXPACK-1802",
        "session_reduction_at_target": session_ratio >= SESSION_REDUCTION_TARGET,
        "no_context_loss": report.get("context_loss") is False,
        "file_reduction_preserved": file_ratio >= FILE_REDUCTION_TARGET,
        "no_file_context_loss": stream.get("context_loss_errors") == 0,
        "schema_prefix_once": report.get("schema_prefix_emissions") == 1,
        "no_clamped_replies": report.get("clamped_replies") == 0,
        "offline_reproducible": report.get("requires_live_daemon") is False
        and report.get("requires_gpu") is False
        and report.get("requires_network") is False,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "session_reduction_ratio": session_ratio,
        "min_file_reduction_ratio": file_ratio,
        "session_target": SESSION_REDUCTION_TARGET,
        "file_target": FILE_REDUCTION_TARGET,
        "task_count": len(tasks.get("tasks", [])),
        "fixture_count": len(fixtures),
        "path": REPORT_REL_PATH,
    }


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    secret_hits: list[str] = []
    allow_all_grants: list[str] = []
    for rel in SCANNED_SURFACES:
        text = _read(root, rel)
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{rel}:{name}")
        lines = text.splitlines()
        for index, line in enumerate(lines):
            if "SYMBOTREE_ALLOW_TOOLS=all" not in line and "allow-tools all" not in line:
                continue
            # Prohibitions wrap across lines; look back one line before calling
            # a mention an actual unrestricted grant.
            window = " ".join(lines[max(0, index - 1) : index + 1]).lower()
            if not any(word in window for word in NEGATION_WORDS):
                allow_all_grants.append(f"{rel}:{index + 1}")
    bridge = _read(root, LOCAL_BRIDGE_REL_PATH)
    required = {
        "no_plaintext_secret_literals": not secret_hits,
        "never_allow_tools_all": not allow_all_grants,
        "bridge_reads_token_from_file": "rpc-token" in bridge,
        "bridge_does_not_log_token": "print(token" not in bridge,
        "runtime_dir_gitignored": ".symbotree/"
        in _read(root, ".gitignore"),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "allow_all_grants": allow_all_grants,
        "secret_id": SECRET_ID,
    }


def check_edge_and_catalog(root: Path) -> dict[str, Any]:
    allowlist = _read(root, ALLOWLIST_REL_PATH)
    edge_match = re.search(
        r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\];", allowlist, re.DOTALL
    )
    autonomy_match = re.search(
        r"AUTONOMY_READONLY_TOOLS[^=]*=\s*&\[(.*?)\];", allowlist, re.DOTALL
    )
    edge_block = edge_match.group(1) if edge_match else ""
    autonomy_block = autonomy_match.group(1) if autonomy_match else ""
    edge_tools = sorted(re.findall(r'"([a-z_]+)"', edge_block))

    tickets = _read(root, TICKETS_REL_PATH)
    status_1802 = re.search(
        r"- id: CTXPACK-1802\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)", tickets
    )
    status_1801 = re.search(
        r"- id: CTXPACK-1801\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)", tickets
    )
    status_1804 = re.search(
        r"- id: CTXPACK-1804\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)", tickets
    )
    pending_ctxpack = re.findall(
        r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
        tickets,
    )
    prior_pending: list[str] = []
    for prefix in ("AUTONOMY-15", "CLOUD-16", "SELFOPT-17"):
        prior_pending.extend(
            re.findall(
                rf"- id: ({re.escape(prefix)}\d+)\n(?:(?!\s*- id: ).*\n)*?"
                r"        status: (?!implemented)\w+",
                tickets,
            )
        )
    required = {
        "allowlist_exists": bool(allowlist),
        "pack_context_in_autonomy": '"pack_context"' in autonomy_block,
        "pack_context_absent_from_edge": '"pack_context"' not in edge_block,
        "edge_tool_list_unchanged": edge_tools == sorted(PUBLIC_EDGE_TOOLS),
        "ctxpack_1801_implemented": bool(
            status_1801 and status_1801.group(1) == "implemented"
        ),
        "ctxpack_1802_implemented": bool(
            status_1802 and status_1802.group(1) == "implemented"
        ),
        # CTXPACK-1804 scoped the once-per-session prefix per client; the
        # session numbers this node reads are only honest while that holds.
        "ctxpack_1804_implemented": bool(
            status_1804 and status_1804.group(1) == "implemented"
        ),
        "prior_epics_implemented": not prior_pending,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "edge_tools": edge_tools,
        "pending_ctxpack": pending_ctxpack,
        "next_open": pending_ctxpack[0] if pending_ctxpack else None,
        "public_edge_url": PUBLIC_EDGE_URL,
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
    }


async def dispatch_cursor_config_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_cursor_config_contract, root)


async def dispatch_prompt_pack_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_prompt_pack_contract, root)


async def dispatch_session_metrics(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_session_metrics, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_edge_and_catalog(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_and_catalog, root)


async def verify_session_accounting(root: Path) -> dict[str, Any]:
    """Fan CTXPACK-1802 default-on / session-accounting checks concurrently.

    Every check is a static source/text inspection over committed artifacts —
    no live `symbotreed`, no private host, no Cloud Run call, no GPU.
    """
    config_t = asyncio.create_task(dispatch_cursor_config_contract(root))
    pack_t = asyncio.create_task(dispatch_prompt_pack_contract(root))
    metrics_t = asyncio.create_task(dispatch_session_metrics(root))
    secret_t = asyncio.create_task(dispatch_secret_hygiene(root))
    edge_t = asyncio.create_task(dispatch_edge_and_catalog(root))
    config, prompt_pack, metrics, secret, edge = await asyncio.gather(
        config_t, pack_t, metrics_t, secret_t, edge_t
    )
    chunks = {
        "cursor_config_contract": config,
        "prompt_pack_contract": prompt_pack,
        "session_metrics": metrics,
        "secret_hygiene": secret,
        "edge_and_catalog": edge,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(SESSION_ACCOUNTING_CHUNKS),
        "chunks": chunks,
        "ticket": "CTXPACK-1802",
        "tool_name": "pack_context",
        "mcp_surface_growth": "none",
        "session_reduction_ratio": metrics.get("session_reduction_ratio"),
        "session_target": SESSION_REDUCTION_TARGET,
        "min_file_reduction_ratio": metrics.get("min_file_reduction_ratio"),
        "context_loss": False,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "requires_gpu": False,
        "catalog_epic": "CTXPACK-1800",
        "catalog_epic_complete": edge.get("next_open") is None,
        "catalog_next_open": edge.get("next_open"),
    }
