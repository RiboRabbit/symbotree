#!/usr/bin/env python3
"""CTXPACK-1802 session accounting / Cursor default-on smoke.

Modes:

1. Structural / dry-run (default — no live daemon, no Cloud Run, no GPU):
   ``python3 scripts/smoke_session_accounting.py --dry-run``
   Checks mcp.json / example configs, agent rules + prompt pack, edge
   invariants, secret hygiene, and runs the offline session accounting
   harness to assert ``session_reduction_ratio >= 0.40``.

2. Operator live mode (optional; gated on local daemon env):
   ``SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741 SYMBOTREE_RPC_TOKEN=… \\
      python3 scripts/smoke_session_accounting.py``
   Only probes ``tools/list`` for ``pack_context`` on the *local* plane.
   Never calls public Cloud Run.

Never embeds secret values.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from session_token_accounting import (  # noqa: E402
    FILE_BODY_REDUCTION_TARGET,
    SESSION_REDUCTION_TARGET,
    ApproxCl100kTokenizer,
    build_session_report,
)

ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
MCP_JSON = ROOT / ".cursor" / "mcp.json"
EXAMPLE_JSON = (
    ROOT
    / "docs"
    / "project-files"
    / "08-ctxpack"
    / "cursor-mcp-local-pack.json.example"
)
DASHBOARD_SNIPPET = (
    ROOT
    / "docs"
    / "project-files"
    / "08-ctxpack"
    / "cursor-mcp-dashboard-local.snippet.json"
)
RULES = ROOT / ".cursor" / "rules" / "ctxpack-pack-context.mdc"
PROMPT_PACK = (
    ROOT
    / "docs"
    / "project-files"
    / "08-ctxpack"
    / "CTXPACK-1802-agent-prompt-pack.md"
)
RUNBOOK = (
    ROOT
    / "docs"
    / "project-files"
    / "08-ctxpack"
    / "CTXPACK-1802-cursor-default-on.md"
)
PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"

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

PRE_CTXPACK_EDGE_TOOLS = (
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_promote_status",
)


def check_tokenizer_lock() -> dict[str, Any]:
    tok = ApproxCl100kTokenizer()
    sample = "int main() { return 0; }"
    count = tok.count(sample)
    return {
        "ok": count == 9 and tok.model_id() == "approx_cl100k_offline",
        "count": count,
        "expected": 9,
        "model_id": tok.model_id(),
    }


def check_mcp_config(path: Path, *, server_key: str = "symbotree-local-pack") -> dict[str, Any]:
    required = {
        "exists": path.is_file(),
        "valid_json": False,
        "command_python3": False,
        "bridge_script": False,
        "split_url_flag": False,
        "local_http_url": False,
        "token_from_env": False,
        "no_cloud_run_url": False,
        "no_plaintext_token": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{path.name}:{name}")
        required["no_plaintext_token"] = not secret_hits
        try:
            data = json.loads(text)
            required["valid_json"] = True
        except json.JSONDecodeError:
            data = {}
        # Dashboard snippet is the server object itself (no mcpServers wrapper).
        if "mcpServers" in data:
            srv = (data.get("mcpServers") or {}).get(server_key) or {}
        else:
            srv = data if data.get("command") else data.get(server_key) or {}
        args = srv.get("args") or []
        env = srv.get("env") or {}
        required["command_python3"] = srv.get("command") == "python3"
        required["bridge_script"] = any(
            isinstance(a, str) and a.endswith("scripts/cursor_remote_mcp.py") for a in args
        )
        required["split_url_flag"] = (
            "--url" in args
            and not any(isinstance(a, str) and a.startswith("--url ") for a in args)
        )
        url = ""
        if "--url" in args:
            idx = args.index("--url")
            if idx + 1 < len(args):
                url = str(args[idx + 1])
        required["local_http_url"] = url.startswith("http://127.0.0.1:") or url.startswith(
            "http://localhost:"
        )
        token_val = str(env.get("SYMBOTREE_RPC_TOKEN", ""))
        required["token_from_env"] = "SYMBOTREE_RPC_TOKEN" in env and (
            token_val.startswith("${")
            or token_val.startswith("replace-with")
            or "token" in token_val.lower()
        )
        required["no_cloud_run_url"] = PUBLIC_EDGE_URL not in text and "run.app" not in url
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": str(path.relative_to(ROOT)),
    }


def check_agent_rules() -> dict[str, Any]:
    required = {
        "rules_exist": RULES.is_file(),
        "prompt_pack_exist": PROMPT_PACK.is_file(),
        "runbook_exist": RUNBOOK.is_file(),
        "comprehend_default": False,
        "edit_single_h_node": False,
        "never_raw_cat": False,
        "schema_ref": False,
        "edge_unchanged_docs": False,
    }
    texts = []
    for path in (RULES, PROMPT_PACK, RUNBOOK):
        if path.is_file():
            texts.append(path.read_text(encoding="utf-8"))
    joined = "\n".join(texts)
    required["comprehend_default"] = "comprehend" in joined and "pack_context" in joined
    required["edit_single_h_node"] = "H_node" in joined and "edit" in joined
    required["never_raw_cat"] = "raw-cat" in joined or "raw-`cat`" in joined or "Never raw" in joined
    required["schema_ref"] = "schema_ref" in joined or "symbotree-stream-schema-v1" in joined
    required["edge_unchanged_docs"] = "autonomy-edge" in joined and "pack_context" in joined
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_edge_invariant() -> dict[str, Any]:
    text = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    edge_block = ""
    marker = "pub const AUTONOMY_EDGE_TOOLS"
    if marker in text:
        edge_block = text.split(marker, 1)[1].split("];", 1)[0]
    autonomy_block = ""
    auto_marker = "pub const AUTONOMY_READONLY_TOOLS"
    if auto_marker in text:
        autonomy_block = text.split(auto_marker, 1)[1].split("];", 1)[0]
    required = {
        "allowlist_exists": ALLOWLIST_RS.is_file(),
        "pack_context_in_autonomy": '"pack_context"' in autonomy_block,
        "pack_context_absent_from_edge": '"pack_context"' not in edge_block,
        "edge_tool_list_unchanged": all(f'"{t}"' in edge_block for t in PRE_CTXPACK_EDGE_TOOLS)
        and edge_block.count('"') // 2 == len(PRE_CTXPACK_EDGE_TOOLS),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "widens_public_cloud_run": False,
        "public_edge_url": PUBLIC_EDGE_URL,
    }


def check_secret_hygiene(paths: list[Path]) -> dict[str, Any]:
    hits: list[str] = []
    for path in paths:
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(f"{path.relative_to(ROOT)}:{name}")
    return {"ok": not hits, "secret_hits": hits}


def run_accounting() -> dict[str, Any]:
    report = build_session_report(ROOT)
    return {
        "ok": report.ok,
        "session_reduction_ratio": report.session_reduction_ratio,
        "file_body_reduction_ratio": report.file_body_reduction_ratio,
        "context_loss": report.context_loss,
        "meets_session_target": report.meets_session_target,
        "meets_file_body_target": report.meets_file_body_target,
        "session_target": SESSION_REDUCTION_TARGET,
        "file_body_target": FILE_BODY_REDUCTION_TARGET,
        "tokenizer": report.tokenizer,
        "raw_total": report.raw["total_tokens"],
        "packed_total": report.packed["total_tokens"],
        "file_count": len(report.files),
        "task_count": len(report.tasks),
    }


def optional_live_pack_context_probe() -> dict[str, Any]:
    """Optional local-plane tools/list probe — never hits Cloud Run."""
    url = os.environ.get("SYMBOTREE_REMOTE_URL", "").strip()
    token = os.environ.get("SYMBOTREE_RPC_TOKEN", "").strip()
    if not url or not token:
        return {"ok": True, "skipped": True, "reason": "no local daemon credentials"}
    if "run.app" in url or url.rstrip("/") == PUBLIC_EDGE_URL.rstrip("/"):
        return {
            "ok": False,
            "skipped": False,
            "reason": "refusing to probe public Cloud Run from CTXPACK-1802 smoke",
        }
    try:
        from cursor_remote_mcp import remote_rpc  # type: ignore
    except ImportError:
        return {"ok": True, "skipped": True, "reason": "bridge import unavailable"}
    try:
        result = remote_rpc(url, token, "tools/list", {})
    except Exception as exc:  # noqa: BLE001 — smoke must stay resilient
        return {"ok": False, "skipped": False, "error": str(exc)}
    names: list[str] = []
    tools = result.get("tools") if isinstance(result, dict) else None
    if isinstance(tools, list):
        for tool in tools:
            if isinstance(tool, dict) and "name" in tool:
                names.append(str(tool["name"]))
    return {
        "ok": "pack_context" in names,
        "skipped": False,
        "has_pack_context": "pack_context" in names,
        "tool_count": len(names),
        "url_host_local": url.startswith("http://127.0.0.1")
        or url.startswith("http://localhost"),
    }


def run_smoke(*, live: bool = False) -> dict[str, Any]:
    chunks = {
        "tokenizer_lock": check_tokenizer_lock(),
        "mcp_json": check_mcp_config(MCP_JSON),
        "mcp_example": check_mcp_config(EXAMPLE_JSON),
        "dashboard_snippet": check_mcp_config(DASHBOARD_SNIPPET),
        "agent_rules": check_agent_rules(),
        "edge_invariant": check_edge_invariant(),
        "secret_hygiene": check_secret_hygiene(
            [
                MCP_JSON,
                EXAMPLE_JSON,
                DASHBOARD_SNIPPET,
                RULES,
                PROMPT_PACK,
                RUNBOOK,
                ROOT / "scripts" / "session_token_accounting.py",
            ]
        ),
        "session_accounting": run_accounting(),
    }
    if live:
        chunks["live_local_probe"] = optional_live_pack_context_probe()
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "CTXPACK-1802",
        "requires_live_daemon": False,
        "widens_public_cloud_run": False,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "chunks": chunks,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        default=True,
        help="Structural + offline accounting only (default)",
    )
    parser.add_argument(
        "--live",
        action="store_true",
        help="Also probe local SYMBOTREE_REMOTE_URL for pack_context (never Cloud Run)",
    )
    args = parser.parse_args(argv)
    report = run_smoke(live=args.live)
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
