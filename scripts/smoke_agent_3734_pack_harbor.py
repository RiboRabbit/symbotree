#!/usr/bin/env python3
"""AGENT-3734 — Cloud Agent pack harbor smoke.

Structural: start bakes UNIX soak; AGENTS.md is not a probe ritual; no repo
``.cursor/environment.json``; public edge stays inspect-only.

Live isolated: ``--ensure-soak`` on a temp socket starts one daemon;
``--probe --no-autostart`` sees ``pack_context``; a second ``--ensure-soak``
does not spawn (pid/socket inode stable). The test daemon is stopped by that
pid only.

Workspace start (default): ``bash scripts/cursor_cloud_start.sh`` against the
already-up ``.symbotree/mcp.sock`` is idempotent (``started=false``, inode
stable). Never kills the workspace soak.

Usage:
  python3 scripts/smoke_agent_3734_pack_harbor.py
  python3 scripts/smoke_agent_3734_pack_harbor.py --structural
"""

from __future__ import annotations

import argparse
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
START = ROOT / "scripts" / "cursor_cloud_start.sh"
BRIDGE = ROOT / "scripts" / "cursor_local_mcp.py"
AGENTS = ROOT / "AGENTS.md"
FLUENCY = ROOT / ".cursor" / "rules" / "fluency.mdc"
PACK_RULES = ROOT / ".cursor" / "rules" / "symbotree-pack-context.mdc"
ENVDOC = ROOT / "docs" / "project-files" / "06-cloud-hosted" / "CLOUD-1608-environment-install.md"
ENTRY = ROOT / "scripts" / "cloud_run_entrypoint.sh"
VALIDATE = ROOT / "scripts" / "validate_cursor_cloud_env.sh"


def _fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    raise SystemExit(1)


def structural_checks() -> dict[str, Any]:
    findings: list[str] = []
    checks: dict[str, bool] = {}
    start = START.read_text(encoding="utf-8") if START.is_file() else ""
    agents = AGENTS.read_text(encoding="utf-8") if AGENTS.is_file() else ""
    fluency = FLUENCY.read_text(encoding="utf-8") if FLUENCY.is_file() else ""
    rules = PACK_RULES.read_text(encoding="utf-8") if PACK_RULES.is_file() else ""
    envdoc = ENVDOC.read_text(encoding="utf-8") if ENVDOC.is_file() else ""
    entry = ENTRY.read_text(encoding="utf-8") if ENTRY.is_file() else ""
    bridge = BRIDGE.read_text(encoding="utf-8") if BRIDGE.is_file() else ""

    checks["start_ensure_soak"] = "--ensure-soak" in start and "ensure_symbotreed.sh" in start
    checks["start_no_prompt_autostart"] = "--no-autostart" not in start
    checks["bridge_ensure_soak"] = "--ensure-soak" in bridge and "run_ensure_soak" in bridge
    checks["agents_already_up"] = "already-up" in agents and "session ritual" in agents
    checks["agents_not_probe_once"] = "probe once:" not in agents.lower()
    checks["fluency_already_up"] = "Already-up local MCP soak" in fluency
    checks["rules_already_up"] = "already-up soak" in rules and "session ritual" in rules
    checks["envdoc_mcp_sock"] = "mcp.sock" in envdoc and "--ensure-soak" in envdoc
    checks["no_repo_environment_json"] = not (ROOT / ".cursor" / "environment.json").is_file()
    checks["edge_not_allow_all"] = "ALLOW_TOOLS=all" not in entry and "allow-tools all" not in entry
    checks["no_bearer_in_agents"] = "SYMBOTREE_RPC_TOKEN=" not in agents

    for name, ok in checks.items():
        if not ok:
            findings.append(name)
    return {"ok": not findings, "checks": checks, "findings": findings}


def _stop_pid(pid: int) -> None:
    try:
        os.kill(pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    for _ in range(40):
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return
        time.sleep(0.05)
    try:
        os.kill(pid, signal.SIGKILL)
    except ProcessLookupError:
        return


def isolated_live() -> dict[str, Any]:
    runtime = ROOT / ".symbotree" / "runtime-smoke-3734"
    runtime.mkdir(parents=True, exist_ok=True)
    sock = runtime / "mcp.sock"
    token_file = runtime / "rpc-token"
    for path in (sock, token_file):
        if path.exists():
            path.unlink()
    argv = [
        sys.executable,
        str(BRIDGE),
        "--ensure-soak",
        "--socket",
        str(sock),
        "--token-file",
        str(token_file),
        "--workspace",
        str(ROOT),
    ]
    first = json.loads(subprocess.check_output(argv, cwd=str(ROOT), text=True))
    pid = first.get("pid")
    try:
        if not (first.get("ok") and first.get("pack_context") and first.get("started")):
            _fail(f"first ensure-soak: {first}")
        inode = first.get("socket_inode")
        probe = json.loads(
            subprocess.check_output(
                [
                    sys.executable,
                    str(BRIDGE),
                    "--probe",
                    "--no-autostart",
                    "--socket",
                    str(sock),
                    "--token-file",
                    str(token_file),
                    "--workspace",
                    str(ROOT),
                ],
                cwd=str(ROOT),
                text=True,
            )
        )
        if not (probe.get("ok") and probe.get("pack_context")):
            _fail(f"probe --no-autostart: {probe}")
        second = json.loads(subprocess.check_output(argv, cwd=str(ROOT), text=True))
        if second.get("started") is not False:
            _fail(f"second ensure-soak spawned: {second}")
        if second.get("socket_inode") != inode:
            _fail(f"socket inode moved {inode} -> {second.get('socket_inode')}")
        os.kill(int(pid), 0)
        return {
            "ok": True,
            "started_first": True,
            "started_second": False,
            "socket_inode": inode,
            "pid": pid,
            "pack_context": True,
        }
    finally:
        if isinstance(pid, int) and pid > 0:
            _stop_pid(pid)


def workspace_start_idempotent() -> dict[str, Any]:
    sock = ROOT / ".symbotree" / "mcp.sock"
    before = sock.stat().st_ino if sock.exists() else None
    first = json.loads(
        subprocess.check_output(
            [sys.executable, str(BRIDGE), "--ensure-soak"],
            cwd=str(ROOT),
            text=True,
        )
    )
    inode = first.get("socket_inode")
    if not (first.get("ok") and first.get("pack_context")):
        _fail(f"workspace ensure-soak: {first}")
    second = json.loads(
        subprocess.check_output(
            [sys.executable, str(BRIDGE), "--ensure-soak"],
            cwd=str(ROOT),
            text=True,
        )
    )
    if second.get("started") is not False:
        _fail(f"workspace second soak spawned: {second}")
    if second.get("socket_inode") != inode:
        _fail("workspace socket inode changed")
    probe = json.loads(
        subprocess.check_output(
            [sys.executable, str(BRIDGE), "--probe", "--no-autostart"],
            cwd=str(ROOT),
            text=True,
        )
    )
    if not (probe.get("ok") and probe.get("pack_context")):
        _fail(f"workspace probe: {probe}")
    after = sock.stat().st_ino if sock.exists() else None
    if before is not None and after != before:
        _fail(f"workspace sock inode {before} -> {after}")
    return {
        "ok": True,
        "started": first.get("started"),
        "socket_inode": inode,
        "inode_stable": True,
        "pack_context": True,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--structural",
        action="store_true",
        help="Skip live soak (no daemon spawn)",
    )
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    structural = structural_checks()
    if not structural["ok"]:
        print(json.dumps(structural, indent=2))
        return 1
    if subprocess.call(["bash", str(VALIDATE)], cwd=str(ROOT)) != 0:
        _fail("validate_cursor_cloud_env.sh failed")

    out: dict[str, Any] = {"ok": True, "structural": structural}
    if args.structural:
        if args.json:
            print(json.dumps(out, indent=2))
        else:
            print("AGENT-3734 structural OK")
        return 0

    out["isolated"] = isolated_live()
    out["workspace"] = workspace_start_idempotent()
    if args.json:
        print(json.dumps(out, indent=2))
    else:
        print("AGENT-3734 pack harbor smoke OK")
        print(
            f"  isolated inode={out['isolated']['socket_inode']} "
            f"workspace inode={out['workspace']['socket_inode']}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
