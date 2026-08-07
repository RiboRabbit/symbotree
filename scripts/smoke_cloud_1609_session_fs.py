#!/usr/bin/env python3
"""CLOUD-1609 — workspace FS session protocol smoke (Option B).

Structural mode (`--dry-run`) checks wiring without a live daemon.
`--cold-path` starts a temporary `symbotreed --listen`, sets
`SYMBOTREE_WORKSPACE_SESSION`, stages an agent fixture via workspace.fs.read,
packs it with pack_context, asserts `fs_identity=session`, then plane-writes a
queue file and drains it back to agent `.symbotree/`.

Usage:
  python3 scripts/smoke_cloud_1609_session_fs.py --dry-run
  python3 scripts/smoke_cloud_1609_session_fs.py --cold-path
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import socket
import subprocess
import sys
import time
import uuid
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import cursor_remote_mcp as bridge

RUNTIME = ROOT / ".symbotree" / "runtime-smoke-1609"
TOKEN_FILE = RUNTIME / "rpc-token"
LOG = RUNTIME / "symbotreed.log"
FIXTURE_REL = ".symbotree/smoke-1609-fixture.rs"
QUEUE_REL = ".symbotree/smoke-1609-queue.json"
FS_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "workspace_fs.rs"
PLATFORM = ROOT / "crates" / "symbotree-daemon" / "src" / "platform.rs"
REMOTE_BRIDGE = ROOT / "scripts" / "cursor_remote_mcp.py"
ALLOW = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
TICKET_DOC = (
    ROOT
    / "docs"
    / "project-files"
    / "06-cloud-hosted"
    / "CLOUD-1609-session-fs-rpc.md"
)


def _fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    raise SystemExit(1)


def structural_checks() -> dict[str, Any]:
    findings: list[str] = []
    checks: dict[str, bool] = {}

    fs_text = FS_RS.read_text(encoding="utf-8") if FS_RS.is_file() else ""
    platform = PLATFORM.read_text(encoding="utf-8") if PLATFORM.is_file() else ""
    remote = REMOTE_BRIDGE.read_text(encoding="utf-8") if REMOTE_BRIDGE.is_file() else ""
    allow = ALLOW.read_text(encoding="utf-8") if ALLOW.is_file() else ""

    checks["workspace_fs_module"] = (
        "PathResolver" in fs_text and "workspace.fs" in fs_text and "ENV_WORKSPACE_SESSION" in fs_text
    )
    if not checks["workspace_fs_module"]:
        findings.append("workspace_fs.rs missing PathResolver / protocol markers")

    checks["write_allowlist"] = (
        ".symbotree/" in fs_text and "crates/" in fs_text and "write_allowed" in fs_text
    )
    if not checks["write_allowlist"]:
        findings.append("write allowlist markers missing")

    checks["platform_read_source"] = "read_source_text" in platform
    if not checks["platform_read_source"]:
        findings.append("platform.rs missing read_source_text")

    checks["bridge_multiplex"] = (
        "SYMBOTREE_WORKSPACE_SESSION" in remote
        and "tools_call_with_workspace_session" in remote
        and "workspace.fs.read" in remote
    )
    if not checks["bridge_multiplex"]:
        findings.append("cursor_remote_mcp missing session multiplex")

    checks["path_rewrite_helpers"] = (
        "_norm_rel" in remote and "write_allowed" in remote and "drain_session_writes" in remote
    )
    if not checks["path_rewrite_helpers"]:
        findings.append("bridge missing path rewrite / drain helpers")

    checks["edge_freeze"] = "cloud_1607_keeps_pack_context_off_autonomy_edge" in allow
    if not checks["edge_freeze"]:
        findings.append("allowlist missing edge freeze test")

    checks["ticket_doc"] = TICKET_DOC.is_file()
    if not checks["ticket_doc"]:
        findings.append("CLOUD-1609 ticket doc missing")

    # Unit-level allow/deny via bridge helpers (no daemon).
    try:
        assert bridge.write_allowed(".symbotree/heal-queue.json")
        assert bridge.write_allowed("artifacts/x.json")
        assert not bridge.write_allowed("crates/foo.rs")
        assert not bridge.write_allowed("agents/tickets.yaml")
        assert not bridge.write_allowed(".git/config")
        assert bridge._norm_rel("./.symbotree/a.json") == ".symbotree/a.json"
        try:
            bridge._norm_rel("../etc/passwd")
            findings.append("path rewrite failed to reject ..")
        except ValueError:
            pass
        checks["bridge_allow_deny"] = True
    except AssertionError as exc:
        checks["bridge_allow_deny"] = False
        findings.append(f"bridge allow/deny: {exc}")

    return {"ok": not findings, "checks": checks, "findings": findings}


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def _find_symbotreed() -> Path:
    candidates = [
        ROOT / ".symbotree" / "bin" / "symbotreed",
        ROOT / "target" / "debug" / "symbotreed",
        ROOT / "target" / "release" / "symbotreed",
    ]
    for c in candidates:
        if c.is_file() and os.access(c, os.X_OK):
            return c
    # Build debug binary.
    subprocess.run(
        ["cargo", "build", "-p", "symbotree-daemon", "--bin", "symbotreed"],
        cwd=ROOT,
        check=True,
    )
    debug = ROOT / "target" / "debug" / "symbotreed"
    if not debug.is_file():
        _fail("symbotreed binary missing after build")
    return debug


def cold_path() -> dict[str, Any]:
    """Start a temporary daemon and exercise session stage/pack/drain."""
    RUNTIME.mkdir(parents=True, exist_ok=True)
    session = f"smoke-1609-{uuid.uuid4().hex[:10]}"
    token = f"tok-{uuid.uuid4().hex}"
    TOKEN_FILE.write_text(token + "\n", encoding="utf-8")
    fixture = ROOT / FIXTURE_REL
    fixture.parent.mkdir(parents=True, exist_ok=True)
    fixture.write_text(
        "// CLOUD-1609 session FS smoke fixture\nfn smoke_cloud_1609_session() {}\n",
        encoding="utf-8",
    )
    queue_agent = ROOT / QUEUE_REL
    if queue_agent.exists():
        queue_agent.unlink()

    port = _free_port()
    url = f"http://127.0.0.1:{port}"
    daemon = _find_symbotreed()
    env = os.environ.copy()
    env["SYMBOTREE_RPC_TOKEN"] = token
    env["SYMBOTREE_WORKSPACE_SESSION"] = session
    env["SYMBOTREE_AGENT_WORKSPACE"] = str(ROOT)
    env.pop("SYMBOTREE_FS_IDENTITY", None)

    log_f = LOG.open("w", encoding="utf-8")
    proc = subprocess.Popen(
        [
            str(daemon),
            "--listen",
            f"127.0.0.1:{port}",
            "--token",
            token,
            "--allow-tools",
            "autonomy",
        ],
        cwd=str(ROOT),
        env=env,
        stdout=log_f,
        stderr=subprocess.STDOUT,
    )
    try:
        deadline = time.time() + 15
        while time.time() < deadline:
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=0.2):
                    break
            except OSError:
                if proc.poll() is not None:
                    _fail(f"symbotreed exited early; see {LOG}")
                time.sleep(0.1)
        else:
            _fail(f"symbotreed did not listen on {port}")

        os.environ["SYMBOTREE_WORKSPACE_SESSION"] = session
        os.environ["SYMBOTREE_AGENT_WORKSPACE"] = str(ROOT)
        os.environ.pop("SYMBOTREE_FS_IDENTITY", None)

        rpc_kwargs = {
            "connect_timeout_s": 5.0,
            "read_timeout_s": 30.0,
            "max_retries": 2,
            "retry_backoff_s": 0.2,
            "insecure_tls": False,
        }

        async def _run() -> dict[str, Any]:
            pack = await bridge.tools_call_with_workspace_session(
                url,
                token,
                {
                    "name": "pack_context",
                    "arguments": {
                        "mode": "comprehend",
                        "path": FIXTURE_REL,
                        "threshold": 80,
                        "budget_tokens": 2000,
                    },
                },
                1,
                session,
                rpc_kwargs=rpc_kwargs,
            )
            sc = ((pack.get("result") or {}).get("structuredContent")) or {}
            if sc.get("fs_identity") != "session":
                _fail(f"expected fs_identity=session, got {sc.get('fs_identity')}: {sc}")
            if sc.get("ok") is not True:
                _fail(f"pack_context failed: {sc}")

            content = json.dumps({"ticket": "CLOUD-1609", "ok": True})
            wr = await bridge.remote_rpc(
                url,
                token,
                "workspace.fs.write",
                {
                    "session_id": session,
                    "path": QUEUE_REL,
                    "content": content,
                },
                2,
                **rpc_kwargs,
            )
            if (wr.get("result") or {}).get("ok") is not True:
                _fail(f"workspace.fs.write failed: {wr}")

            applied = await bridge.drain_session_writes(
                url, token, session, rpc_kwargs=rpc_kwargs
            )
            if QUEUE_REL not in applied:
                _fail(f"expected drain of {QUEUE_REL}, got {applied}")
            if not queue_agent.is_file():
                _fail(f"agent missing drained queue at {queue_agent}")
            listed = bridge.local_fs_list(".symbotree")
            names = {e["name"] for e in listed}
            if "smoke-1609-queue.json" not in names:
                _fail(f".symbotree list missing queue; got {names}")

            return {
                "ok": True,
                "fs_identity": sc.get("fs_identity"),
                "fs_identity_detection": sc.get("fs_identity_detection"),
                "fixture": FIXTURE_REL,
                "drained": applied,
                "session": session,
            }

        return asyncio.run(_run())
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        log_f.close()
        os.environ.pop("SYMBOTREE_WORKSPACE_SESSION", None)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--cold-path", action="store_true")
    args = parser.parse_args(argv)

    structural = structural_checks()
    if not structural["ok"]:
        print(json.dumps(structural, indent=2))
        return 1
    if args.dry_run:
        print(json.dumps({"ok": True, "mode": "dry-run", **structural}, indent=2))
        return 0

    if args.cold_path or not args.dry_run:
        result = cold_path()
        print(json.dumps({"mode": "cold-path", **result, "structural": structural}, indent=2))
        return 0 if result.get("ok") else 1

    print(json.dumps({"ok": True, **structural}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
