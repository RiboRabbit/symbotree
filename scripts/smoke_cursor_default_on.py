#!/usr/bin/env python3
"""CTXPACK-1802 Cursor default-on integration smoke (structural, offline).

Asserts the delivery-path contracts that make packed context reach a model
session:

* `.cursor/mcp.json` carries the `symbotree-local` stdio entry pointing at the
  workspace bridge (no tunnel, no plaintext token, Cloud Run entry untouched).
* `scripts/cursor_local_mcp.py` bridges stdio MCP onto the workspace
  `symbotreed` UNIX socket and starts the existing binary rather than a new
  server.
* `.cursor/rules/symbotree-pack-context.mdc` states the default-on rules
  (comprehend by default, never raw-read, edit needs one H_node, schema prefix
  once per session, budget clamp).
* The prompt pack + integration doc are present and consistent.
* The benchmark task list covers the STREAM-304 ten-repository suite and the
  harness surfaces exist.
* Public Cloud Run `autonomy-edge` invariants: `pack_context` absent from the
  edge allowlist, edge tool list unchanged, no `SYMBOTREE_ALLOW_TOOLS=all`.

Optionally (`--with-report`) cross-checks a session accounting report artifact
against the CTXPACK-1800 DoD without running cargo.

Never requires a live daemon, a private host, a GPU, or a Cloud Run call, and
never embeds a secret value.

Usage:
  python3 scripts/smoke_cursor_default_on.py --dry-run
  python3 scripts/smoke_cursor_default_on.py --dry-run --with-report <report.json>
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]

CURSOR_CONFIG = ROOT / ".cursor" / "mcp.json"
AGENT_RULES = ROOT / ".cursor" / "rules" / "symbotree-pack-context.mdc"
LOCAL_BRIDGE = ROOT / "scripts" / "cursor_local_mcp.py"
DOCS_DIR = ROOT / "docs" / "project-files" / "08-ctxpack"
INTEGRATION_DOC = DOCS_DIR / "CTXPACK-1802-cursor-default-on-session-accounting.md"
PROMPT_PACK = DOCS_DIR / "CTXPACK-1802-agent-prompt-pack.md"
DEFAULT_REPORT = DOCS_DIR / "CTXPACK-1802-session-report.json"
TASK_LIST = ROOT / "samples" / "benchmark" / "session" / "session-tasks.json"
BASELINE_PROMPT = ROOT / "samples" / "benchmark" / "session" / "baseline-system-prompt.md"
MANIFEST = ROOT / "samples" / "benchmark" / "MANIFEST.txt"
HARNESS_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "session_accounting.rs"
HARNESS_BIN = ROOT / "crates" / "symbotree-daemon" / "src" / "bin" / "session_accounting.rs"
ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
VALIDATE_SH = ROOT / "scripts" / "validate_session_accounting.sh"

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"
LOCAL_SERVER_NAME = "symbotree-local"
SESSION_TARGET = 0.40
FILE_TARGET = 0.75

#: The pre-CTXPACK public Cloud Run edge tool set; this ticket must not change it.
EDGE_TOOLS: tuple[str, ...] = (
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_promote_status",
)

#: A mention of the unrestricted grant is expected in prohibitions ("never set
#: SYMBOTREE_ALLOW_TOOLS=all"); only an actual grant is a finding.
NEGATION_WORDS = ("never", "not ", "no ", "avoid", "forbid", "without")

SECRET_PATTERNS = (
    re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*[=:]\s*['\"][^'\"$}{]{8,}"),
    re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def secret_hits(paths: list[Path]) -> list[str]:
    hits: list[str] = []
    for path in paths:
        text = read(path)
        for pattern in SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(str(path.relative_to(ROOT)))
    return hits


def check_cursor_config() -> dict[str, Any]:
    raw = read(CURSOR_CONFIG)
    config: dict[str, Any] = {}
    if raw:
        try:
            config = json.loads(raw)
        except json.JSONDecodeError:
            config = {}
    servers = config.get("mcpServers") or {}
    local = servers.get(LOCAL_SERVER_NAME) or {}
    args = " ".join(local.get("args") or [])
    required = {
        "config_exists": CURSOR_CONFIG.is_file(),
        "local_server_entry": bool(local),
        "stdio_command": local.get("command") in ("python3", "python"),
        "points_at_local_bridge": "cursor_local_mcp.py" in args,
        "uses_workspace_folder": "${workspaceFolder}" in args,
        "no_tunnel_for_local": "--url" not in args and "https://" not in args,
        "no_plaintext_token": not any(
            isinstance(value, str) and value and not value.startswith("${")
            for value in (local.get("env") or {}).values()
        ),
        "cloud_run_entry_preserved": "symbotree-cloud-run" in servers,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(CURSOR_CONFIG.relative_to(ROOT)),
        "servers": sorted(servers),
    }


def check_local_bridge() -> dict[str, Any]:
    text = read(LOCAL_BRIDGE)
    required = {
        "bridge_exists": LOCAL_BRIDGE.is_file(),
        "executable": bool(LOCAL_BRIDGE.is_file() and LOCAL_BRIDGE.stat().st_mode & 0o111),
        "stdio_mcp_methods": "tools/call" in text and "tools/list" in text,
        "unix_socket_transport": "open_unix_connection" in text,
        "reuses_symbotreed": "symbotreed" in text,
        "no_new_server": "asyncio.start_server" not in text and "--listen" not in text,
        "token_file_not_literal": "SYMBOTREE_RPC_TOKEN" in text and "rpc-token" in text,
        "print_config_helper": "--print-config" in text,
        "probe_local_soak": "--probe" in text and "probe_local_soak" in text,
        # CTXPACK-1804: one pack_context session scope per bridge process, so a
        # shared daemon never cites a schema prefix this client never received.
        "scopes_pack_session": "scope_pack_session" in text and "default_session_id" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(LOCAL_BRIDGE.relative_to(ROOT)),
    }


def check_agent_rules() -> dict[str, Any]:
    text = read(AGENT_RULES)
    lower = text.lower()
    required = {
        "rules_exist": AGENT_RULES.is_file(),
        "always_applied": "alwaysapply: true" in lower,
        "comprehend_default": "comprehend" in lower and "default" in lower,
        "never_raw_read": "cat" in lower and "raw" in lower,
        "edit_single_hash": "h_node" in lower and "edit" in lower,
        "schema_prefix_once": "symbotree-stream-schema-v1" in text
        and "once per session" in lower,
        "budget_clamp": "clamped" in lower,
        "read_only_scope": "read-only" in lower,
        "no_edge_widening": "autonomy-edge" in lower,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(AGENT_RULES.relative_to(ROOT)),
    }


def check_prompt_pack_and_docs() -> dict[str, Any]:
    pack = read(PROMPT_PACK)
    doc = read(INTEGRATION_DOC)
    required = {
        "prompt_pack_exists": PROMPT_PACK.is_file(),
        "pack_has_session_rules": "R1" in pack and "R7" in pack,
        "pack_forbids_raw_read": "NEVER RAW-READ" in pack,
        "pack_edit_single_hash": "EXACTLY ONE H_node" in pack,
        "pack_schema_ref": "symbotree-stream-schema-v1" in pack,
        "pack_operator_prompt": "validate_session_accounting.sh" in pack,
        "doc_exists": INTEGRATION_DOC.is_file(),
        "doc_reports_session_ratio": "session_reduction_ratio" in doc,
        "doc_reports_dod": "40%" in doc and "75%" in doc,
        "doc_context_loss": "context_loss" in doc,
        "doc_edge_invariant": "autonomy-edge" in doc,
        "doc_task_list": "session-tasks.json" in doc,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "prompt_pack": str(PROMPT_PACK.relative_to(ROOT)),
        "doc": str(INTEGRATION_DOC.relative_to(ROOT)),
    }


def check_harness_and_tasks() -> dict[str, Any]:
    harness = read(HARNESS_RS)
    tasks_raw = read(TASK_LIST)
    tasks: dict[str, Any] = {}
    if tasks_raw:
        try:
            tasks = json.loads(tasks_raw)
        except json.JSONDecodeError:
            tasks = {}
    task_paths = {
        path for task in tasks.get("tasks", []) for path in task.get("paths", [])
    }
    fixtures = [line.strip() for line in read(MANIFEST).splitlines() if line.strip()]
    required = {
        "harness_exists": HARNESS_RS.is_file(),
        "harness_bin_exists": HARNESS_BIN.is_file(),
        "validate_script_exists": VALIDATE_SH.is_file(),
        "task_list_exists": TASK_LIST.is_file(),
        "baseline_prompt_exists": BASELINE_PROMPT.is_file(),
        "task_list_covers_suite": bool(fixtures) and all(f in task_paths for f in fixtures),
        "reuses_stream_304_tokenizer": "ApproxCl100kTokenizer" in harness,
        "reuses_pack_context_dispatch": 'dispatch_tool("pack_context"' in harness,
        "counts_system_prompt": "system_prompt_tokens" in harness,
        "counts_tool_schemas": "tool_schema_tokens" in harness,
        "counts_history": "billed_prompt_tokens" in harness,
        "counts_tool_replies": "tool_reply_tokens" in harness,
        "packed_arm_pays_rules": "PACKED_AGENT_RULES" in harness,
        "session_target_documented": "SESSION_REDUCTION_TARGET" in harness,
        "offline_only": "requires_network" in harness and "requires_gpu" in harness,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "fixture_count": len(fixtures),
        "task_count": len(tasks.get("tasks", [])),
    }


def check_edge_invariants() -> dict[str, Any]:
    text = read(ALLOWLIST_RS)
    edge_block = ""
    match = re.search(r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\];", text, re.DOTALL)
    if match:
        edge_block = match.group(1)
    autonomy_block = ""
    match = re.search(r"AUTONOMY_READONLY_TOOLS[^=]*=\s*&\[(.*?)\];", text, re.DOTALL)
    if match:
        autonomy_block = match.group(1)
    edge_tools = sorted(re.findall(r'"([a-z_]+)"', edge_block))
    scanned = [
        CURSOR_CONFIG,
        AGENT_RULES,
        LOCAL_BRIDGE,
        PROMPT_PACK,
        INTEGRATION_DOC,
        TASK_LIST,
        DEFAULT_REPORT,
    ]
    hits = secret_hits(scanned)
    # Prohibitions ("never set SYMBOTREE_ALLOW_TOOLS=all") are the expected
    # mention; an actual unrestricted grant is not.
    allow_all: list[str] = []
    for path in scanned:
        lines = read(path).splitlines()
        for index, line in enumerate(lines):
            if "SYMBOTREE_ALLOW_TOOLS=all" not in line and "allow-tools all" not in line:
                continue
            # A prohibition can wrap across the preceding line, so look back one
            # line before treating the mention as an actual grant.
            window = " ".join(lines[max(0, index - 1) : index + 1]).lower()
            if not any(word in window for word in NEGATION_WORDS):
                allow_all.append(f"{path.relative_to(ROOT)}:{index + 1}")
    required = {
        "allowlist_exists": ALLOWLIST_RS.is_file(),
        "pack_context_in_autonomy": '"pack_context"' in autonomy_block,
        "pack_context_absent_from_edge": '"pack_context"' not in edge_block,
        "edge_tool_list_unchanged": edge_tools == sorted(EDGE_TOOLS),
        "never_allow_tools_all": not allow_all,
        "no_plaintext_secrets": not hits,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "allow_all_grants": allow_all,
        "edge_tools": edge_tools,
        "secret_hits": hits,
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
    }


def check_report(report_path: Path | None) -> dict[str, Any]:
    if report_path is None:
        return {
            "ok": True,
            "skipped": True,
            "detail": "session report cross-check skipped (pass --with-report)",
        }
    raw = read(report_path)
    if not raw:
        return {
            "ok": False,
            "skipped": False,
            "missing": ["report_file"],
            "path": str(report_path),
        }
    report = json.loads(raw)
    stream = report.get("stream_304") or {}
    required = {
        "ticket_matches": report.get("ticket") == "CTXPACK-1802",
        "tokenizer_reused": report.get("tokenizer") == "approx_cl100k_offline",
        "meets_session_target": bool(report.get("meets_session_target")),
        "session_ratio_at_target": float(report.get("session_reduction_ratio", 0.0))
        >= SESSION_TARGET,
        "no_context_loss": report.get("context_loss") is False,
        "file_reduction_preserved": float(stream.get("min_file_reduction_ratio", 0.0))
        >= FILE_TARGET,
        "no_file_context_loss": stream.get("context_loss_errors") == 0,
        "schema_prefix_once": report.get("schema_prefix_emissions") == 1,
        "no_clamped_replies": report.get("clamped_replies") == 0,
        "offline": report.get("requires_live_daemon") is False
        and report.get("requires_gpu") is False
        and report.get("requires_network") is False,
        "edge_untouched": report.get("widens_public_cloud_run") is False,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": str(report_path),
        "session_reduction_ratio": report.get("session_reduction_ratio"),
        "min_file_reduction_ratio": stream.get("min_file_reduction_ratio"),
    }


def build_report(report_path: Path | None) -> dict[str, Any]:
    edge = check_edge_invariants()
    chunks = {
        "cursor_config": check_cursor_config(),
        "local_bridge": check_local_bridge(),
        "agent_rules": check_agent_rules(),
        "prompt_pack_and_docs": check_prompt_pack_and_docs(),
        "harness_and_tasks": check_harness_and_tasks(),
        "edge_invariants": edge,
        "session_report": check_report(report_path),
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "CTXPACK-1802",
        "mode": "dry-run-mock",
        "cursor_default_on_smoke": True,
        "cursor_config": chunks["cursor_config"]["ok"],
        "agent_rules": chunks["agent_rules"]["ok"],
        "prompt_pack": chunks["prompt_pack_and_docs"]["ok"],
        "mcp_surface_growth": "none",
        "tool_name": "pack_context",
        "pack_context_on_edge": False,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "requires_gpu": False,
        "requires_network": False,
        "session_target": SESSION_TARGET,
        "file_reduction_target": FILE_TARGET,
        "chunks": chunks,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural mock (default CI path; never needs a live daemon)",
    )
    parser.add_argument(
        "--with-report",
        type=Path,
        nargs="?",
        const=DEFAULT_REPORT,
        default=None,
        help="Cross-check a session accounting report against the DoD",
    )
    parser.add_argument(
        "--json-out", type=Path, default=None, help="Optional path for the JSON report"
    )
    args = parser.parse_args(argv)
    report = build_report(args.with_report)
    text = json.dumps(report, indent=2, sort_keys=True)
    print(text)
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(text + "\n", encoding="utf-8")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    sys.exit(main())
