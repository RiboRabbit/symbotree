#!/usr/bin/env python3
"""CTXPACK-1802 structural + offline session-accounting smoke.

Default mode is structural (docs / mcp.json / rules / secret hygiene / edge
markers). Pass `--with-account` to also run the STREAM-304-backed session
harness (requires cargo or a built `symbotree` binary; still offline — no
GPU / live host / Cloud Run).
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]

REQUIRED_PATHS = [
    ".cursor/mcp.json",
    ".cursor/rules/ctxpack-pack-context.mdc",
    "docs/project-files/08-ctxpack/CTXPACK-1800-session-context-packing.md",
    "docs/project-files/08-ctxpack/CTXPACK-1802-session-accounting.md",
    "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md",
    "docs/project-files/08-ctxpack/benchmark-task-list.md",
    "docs/project-files/08-ctxpack/cursor-mcp-local.json.example",
    "docs/project-files/08-ctxpack/cursor-dashboard-mcp.snippet.md",
    "scripts/session_token_account.py",
    "scripts/validate_ctxpack_session_accounting.sh",
    "samples/benchmark/MANIFEST.txt",
    "crates/symbotree-stream/src/session_account.rs",
    "crates/symbotree-daemon/src/mcp.rs",
    "crates/symbotree-daemon/src/platform.rs",
    "crates/symbotree-daemon/src/allowlist.rs",
]

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"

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
        "bearer_literal",
        re.compile(r"(?i)Authorization:\s*Bearer\s+[A-Za-z0-9._\-]{16,}"),
    ),
]


def check_paths(root: Path) -> dict[str, Any]:
    missing = [p for p in REQUIRED_PATHS if not (root / p).exists()]
    return {"ok": not missing, "required": REQUIRED_PATHS, "missing": missing}


def check_mcp_local_config(root: Path) -> dict[str, Any]:
    path = root / ".cursor" / "mcp.json"
    text = path.read_text(encoding="utf-8") if path.is_file() else ""
    required = {
        "exists": path.is_file(),
        "stdio_bridge": "cursor_remote_mcp.py" in text,
        "local_loopback": "127.0.0.1:8741" in text,
        "token_via_env": "SYMBOTREE_RPC_TOKEN" in text and "${env:" in text,
        "not_public_edge_default": PUBLIC_EDGE_URL not in text,
        "mcpServers": "mcpServers" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_agent_rules(root: Path) -> dict[str, Any]:
    rules = root / ".cursor" / "rules" / "ctxpack-pack-context.mdc"
    prompt = root / "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
    rules_text = rules.read_text(encoding="utf-8") if rules.is_file() else ""
    prompt_text = prompt.read_text(encoding="utf-8") if prompt.is_file() else ""
    blob = rules_text + "\n" + prompt_text
    required = {
        "rules_exist": rules.is_file(),
        "prompt_pack_exist": prompt.is_file(),
        "comprehend_default": "comprehend" in blob.lower(),
        "edit_single_hash": "H_node" in blob and "edit" in blob.lower(),
        "never_raw_cat": "raw-cat" in blob.lower() or "raw-`cat`" in blob or "Never raw" in blob,
        "schema_ref": "schema_ref" in blob or "symbotree-stream-schema-v1" in blob,
        "session_id_or_prefix": "once-per-session" in blob.lower()
        or "once per session" in blob.lower(),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_pack_context_contract(root: Path) -> dict[str, Any]:
    mcp = (root / "crates/symbotree-daemon/src/mcp.rs").read_text(encoding="utf-8")
    platform = (root / "crates/symbotree-daemon/src/platform.rs").read_text(
        encoding="utf-8"
    )
    allow = (root / "crates/symbotree-daemon/src/allowlist.rs").read_text(
        encoding="utf-8"
    )
    required = {
        "registers_pack_context": 'name: "pack_context"' in mcp,
        "comprehend_edit": "comprehend" in mcp and "edit" in mcp,
        "budget_clamp": "apply_response_budget_clamp" in platform,
        "default_budget_8000": "DEFAULT_RESPONSE_BUDGET_TOKENS: usize = 8_000" in platform
        or "DEFAULT_RESPONSE_BUDGET_TOKENS: usize = 8000" in platform,
        "schema_prefix_ref": "PACK_SCHEMA_PREFIX_REF" in platform,
        "session_id": "session_id" in platform and "session_id" in mcp,
        "pack_in_autonomy": "pack_context" in allow,
        "not_in_edge": '"pack_context"' not in allow.split("AUTONOMY_EDGE_TOOLS")[1].split(
            "]"
        )[0]
        if "AUTONOMY_EDGE_TOOLS" in allow
        else False,
    }
    # Stronger edge check: pack_context must not appear inside AUTONOMY_EDGE_TOOLS array.
    edge_block = ""
    if "AUTONOMY_EDGE_TOOLS" in allow:
        edge_block = allow.split("AUTONOMY_EDGE_TOOLS", 1)[1].split(";", 1)[0]
    required["not_in_edge"] = "pack_context" not in edge_block
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    scan_paths = [
        root / ".cursor" / "mcp.json",
        root / "docs/project-files/08-ctxpack",
        root / "scripts" / "session_token_account.py",
        root / "scripts" / "smoke_ctxpack_session_accounting.py",
        root / "scripts" / "validate_ctxpack_session_accounting.sh",
    ]
    hits: list[dict[str, str]] = []
    for path in scan_paths:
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
        "public_edge_url": PUBLIC_EDGE_URL,
    }


def check_catalog(root: Path) -> dict[str, Any]:
    text = (root / "agents" / "tickets.yaml").read_text(encoding="utf-8")
    m_1802 = re.search(
        r"- id: CTXPACK-1802\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
        text,
    )
    m_1801 = re.search(
        r"- id: CTXPACK-1801\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
        text,
    )
    pending_ctx = re.findall(
        r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
        text,
    )
    required = {
        "ctxpack_1801_implemented": bool(m_1801 and m_1801.group(1) == "implemented"),
        "ctxpack_1802_implemented": bool(m_1802 and m_1802.group(1) == "implemented"),
        "no_pending_ctxpack": not pending_ctx,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "pending_ctxpack": pending_ctx,
    }


def run_account(root: Path) -> dict[str, Any]:
    sys.path.insert(0, str(root / "scripts"))
    from session_token_account import account_session  # type: ignore

    report = account_session(root)
    return {
        "ok": bool(report.get("ok")),
        "session_reduction_ratio": report.get("session_reduction_ratio"),
        "file_body_reduction_ratio": report.get("file_body_reduction_ratio"),
        "context_loss": report.get("context_loss"),
        "task_count": report.get("task_count"),
        "report": report,
    }


def build_report(root: Path, *, with_account: bool) -> dict[str, Any]:
    chunks = {
        "paths": check_paths(root),
        "mcp_local_config": check_mcp_local_config(root),
        "agent_rules": check_agent_rules(root),
        "pack_context_contract": check_pack_context_contract(root),
        "secret_hygiene": check_secret_hygiene(root),
        "catalog": check_catalog(root),
    }
    if with_account:
        try:
            chunks["session_account"] = run_account(root)
        except Exception as exc:  # noqa: BLE001
            chunks["session_account"] = {"ok": False, "error": str(exc)}
    else:
        chunks["session_account"] = {
            "ok": True,
            "skipped": True,
            "reason": "pass --with-account to run STREAM-304-backed harness",
        }
    ok = all(c.get("ok") for c in chunks.values())
    return {
        "ok": ok,
        "ticket": "CTXPACK-1802",
        "chunks": chunks,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "requires_live_cloud_run": False,
        "requires_gpu": False,
        "catalog_next_open": None,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument(
        "--with-account",
        action="store_true",
        help="Also run scripts/session_token_account.py (cargo/binary required)",
    )
    args = parser.parse_args(argv)
    report = build_report(args.root.resolve(), with_account=args.with_account)
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
