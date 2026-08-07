#!/usr/bin/env python3
"""CLOUD-1608 — co-located local FS identity smoke (Option A).

Starts (or reuses) a workspace `symbotreed` with `SYMBOTREE_FS_IDENTITY=local`,
packs an agent-written fixture via UDS MCP, and asserts the tool reply carries
`fs_identity=local`.

Structural mode (`--dry-run`) only checks wiring (mcp.json, bridge env force,
fs_identity module, edge freeze) and never needs a live daemon.

Usage:
  python3 scripts/smoke_cloud_1608_local_fs_identity.py --dry-run
  python3 scripts/smoke_cloud_1608_local_fs_identity.py --cold-path
  python3 scripts/smoke_cloud_1608_local_fs_identity.py
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import cursor_local_mcp as bridge

RUNTIME = ROOT / ".symbotree" / "runtime-smoke-1608"
SOCKET = RUNTIME / "mcp.sock"
TOKEN_FILE = RUNTIME / "rpc-token"
LOG = RUNTIME / "symbotreed.log"
FIXTURE = ROOT / ".symbotree" / "smoke-1608-fixture.rs"
MCP_JSON = ROOT / ".cursor" / "mcp.json"
FS_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "fs_identity.rs"
ALLOW = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
LOCAL_BRIDGE = ROOT / "scripts" / "cursor_local_mcp.py"
ENSURE_SH = ROOT / "scripts" / "ensure_symbotreed.sh"
TICKET_DOC = (
    ROOT
    / "docs"
    / "project-files"
    / "06-cloud-hosted"
    / "CLOUD-1608-colocate-local-identity.md"
)
ENV_SNIPPET = (
    ROOT
    / "docs"
    / "project-files"
    / "06-cloud-hosted"
    / "CLOUD-1608-environment-install.md"
)


def _fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    raise SystemExit(1)


def structural_checks() -> dict[str, Any]:
    findings: list[str] = []
    checks: dict[str, bool] = {}

    mcp = json.loads(MCP_JSON.read_text(encoding="utf-8"))
    local = (mcp.get("mcpServers") or {}).get("symbotree-local") or {}
    checks["mcp_symbotree_local"] = bool(local.get("command") and local.get("args"))
    if not checks["mcp_symbotree_local"]:
        findings.append("mcp.json missing symbotree-local")

    bridge_text = LOCAL_BRIDGE.read_text(encoding="utf-8")
    checks["bridge_forces_local"] = (
        'SYMBOTREE_FS_IDENTITY"] = "local"' in bridge_text
        or "SYMBOTREE_FS_IDENTITY'] = 'local'" in bridge_text
        or 'env["SYMBOTREE_FS_IDENTITY"] = "local"' in bridge_text
    )
    if not checks["bridge_forces_local"]:
        findings.append("cursor_local_mcp does not force SYMBOTREE_FS_IDENTITY=local")

    fs_text = FS_RS.read_text(encoding="utf-8")
    checks["fs_module"] = "plane_split" in fs_text and "attach_fs_identity" in fs_text
    if not checks["fs_module"]:
        findings.append("fs_identity.rs missing contract markers")

    allow_text = ALLOW.read_text(encoding="utf-8")
    checks["edge_freeze"] = "cloud_1607_keeps_pack_context_off_autonomy_edge" in allow_text
    if not checks["edge_freeze"]:
        findings.append("allowlist missing cloud_1607 edge freeze test")

    checks["ticket_doc"] = TICKET_DOC.is_file()
    if not checks["ticket_doc"]:
        findings.append("CLOUD-1608 ticket doc missing")

    checks["ensure_script"] = ENSURE_SH.is_file() and os.access(ENSURE_SH, os.X_OK)
    if not checks["ensure_script"]:
        findings.append("scripts/ensure_symbotreed.sh missing or not executable")

    ensure_text = ENSURE_SH.read_text(encoding="utf-8") if ENSURE_SH.is_file() else ""
    checks["ensure_installs_symbotree_bin"] = ".symbotree/bin" in ensure_text
    if not checks["ensure_installs_symbotree_bin"]:
        findings.append("ensure_symbotreed.sh must install to .symbotree/bin")

    checks["bridge_locates_symbotree_bin"] = (
        '.symbotree" / "bin" / "symbotreed"' in bridge_text
        or ".symbotree/bin/symbotreed" in bridge_text
    )
    if not checks["bridge_locates_symbotree_bin"]:
        findings.append("cursor_local_mcp must locate .symbotree/bin/symbotreed")

    checks["env_snippet_doc"] = ENV_SNIPPET.is_file()
    if not checks["env_snippet_doc"]:
        findings.append("CLOUD-1608 environment install doc missing")

    return {"ok": not findings, "checks": checks, "findings": findings}


def locate_or_build(*, skip_build: bool, cold_path: bool) -> list[str]:
    """Resolve argv for symbotreed.

    ``cold_path`` runs ``scripts/ensure_symbotreed.sh`` first (documented
    one-shot / env-install), then requires a real binary (no ``cargo run``).
    ``skip_build`` refuses to cargo-build when the binary is already present.
    """
    if cold_path:
        subprocess.check_call(["bash", str(ENSURE_SH)], cwd=ROOT)
    cmd = bridge.locate_symbotreed(ROOT)
    if cmd is None:
        _fail("symbotreed not found and cargo unavailable")
    if cold_path or skip_build:
        if cmd[0] == "cargo" or not Path(cmd[0]).is_file():
            _fail(
                "cold/skip-build path requires a real symbotreed binary "
                "(run bash scripts/ensure_symbotreed.sh or env install)"
            )
        return cmd
    # Prefer a fresh build so the stamp code is in the binary under test.
    if cmd[0] == "cargo" or not Path(cmd[0]).is_file():
        subprocess.check_call(["bash", str(ENSURE_SH), "--force"], cwd=ROOT)
        cmd = bridge.locate_symbotreed(ROOT)
        if cmd is None or cmd[0] == "cargo":
            _fail("symbotreed still missing after ensure")
    else:
        # Rebuild when sources are newer than the binary (best-effort).
        bin_path = Path(cmd[0])
        src = ROOT / "crates" / "symbotree-daemon" / "src" / "fs_identity.rs"
        if src.is_file() and src.stat().st_mtime > bin_path.stat().st_mtime:
            subprocess.check_call(["bash", str(ENSURE_SH), "--force"], cwd=ROOT)
            cmd = bridge.locate_symbotreed(ROOT) or cmd
    return cmd


def _unwrap_tool_result(reply: dict[str, Any]) -> dict[str, Any]:
    """Best-effort unwrap of MCP tools/call → JSON object with fs_identity."""
    if "error" in reply:
        return reply
    result = reply.get("result")
    if isinstance(result, dict):
        # structuredContent preferred
        sc = result.get("structuredContent")
        if isinstance(sc, dict):
            return sc
        content = result.get("content")
        if isinstance(content, list):
            for part in content:
                if isinstance(part, dict) and part.get("type") == "text":
                    text = part.get("text") or ""
                    try:
                        parsed = json.loads(text)
                        if isinstance(parsed, dict):
                            return parsed
                    except json.JSONDecodeError:
                        pass
        if "fs_identity" in result:
            return result
    if isinstance(reply, dict) and "fs_identity" in reply:
        return reply
    return reply if isinstance(reply, dict) else {"raw": reply}


async def live_smoke(*, skip_build: bool, cold_path: bool) -> dict[str, Any]:
    RUNTIME.mkdir(parents=True, exist_ok=True)
    FIXTURE.parent.mkdir(parents=True, exist_ok=True)
    FIXTURE.write_text(
        "fn smoke_cloud_1608_marker() {\n    let _x = 1 + 1;\n}\n",
        encoding="utf-8",
    )
    if SOCKET.exists():
        SOCKET.unlink()
    if TOKEN_FILE.exists():
        TOKEN_FILE.unlink()

    cmd = locate_or_build(skip_build=skip_build, cold_path=cold_path)
    env = dict(os.environ)
    env.pop("SYMBOTREE_RPC_TOKEN", None)
    env["SYMBOTREE_FS_IDENTITY"] = "local"
    env["SYMBOTREE_AGENT_WORKSPACE"] = str(ROOT.resolve())
    env["SYMBOTREE_WORKSPACE"] = str(ROOT.resolve())

    args = [
        *cmd,
        "--socket",
        str(SOCKET),
        "--token-file",
        str(TOKEN_FILE),
        "--allow-tools",
        "autonomy",
    ]
    with LOG.open("ab") as log:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=str(ROOT),
            stdin=asyncio.subprocess.DEVNULL,
            stdout=log,
            stderr=log,
            env=env,
        )

    token = ""
    try:
        deadline = time.monotonic() + 45.0
        while time.monotonic() < deadline:
            if proc.returncode is not None:
                _fail(f"daemon exited {proc.returncode}; see {LOG}")
            if TOKEN_FILE.is_file():
                token = TOKEN_FILE.read_text(encoding="utf-8").strip()
                if token and await bridge.daemon_alive(str(SOCKET), token):
                    break
            await asyncio.sleep(0.2)
        else:
            _fail(f"daemon not ready; see {LOG}")

        rel = str(FIXTURE.relative_to(ROOT))
        reply = await bridge.local_rpc(
            str(SOCKET),
            token,
            "tools/call",
            {
                "name": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "paths": [rel],
                    "session_id": "smoke-1608",
                },
            },
            7,
            timeout_s=120.0,
        )
        payload = _unwrap_tool_result(reply)
        blob = json.dumps(payload)
        identity = payload.get("fs_identity") if isinstance(payload, dict) else None
        if identity != "local" and '"fs_identity": "local"' not in blob and '"fs_identity":"local"' not in blob:
            _fail(f"expected fs_identity=local, got: {blob[:800]}")
        return {
            "ok": True,
            "fs_identity": "local",
            "fixture": rel,
            "binary": cmd[0],
            "cold_path": cold_path,
            "detection": payload.get("fs_identity_detection")
            if isinstance(payload, dict)
            else None,
        }
    finally:
        if proc.returncode is None:
            proc.terminate()
            try:
                await asyncio.wait_for(proc.wait(), timeout=5)
            except (asyncio.TimeoutError, TimeoutError):
                proc.kill()
                await proc.wait()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural checks only (no daemon)",
    )
    parser.add_argument(
        "--skip-build",
        action="store_true",
        help="Do not cargo build even if binary is stale",
    )
    parser.add_argument(
        "--cold-path",
        action="store_true",
        help="Run ensure_symbotreed.sh then require a real binary (DoD path)",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Print machine-readable summary",
    )
    args = parser.parse_args()

    structural = structural_checks()
    if not structural["ok"]:
        print(json.dumps(structural, indent=2))
        return 1

    if args.dry_run:
        out = {"mode": "dry-run", **structural}
        print(json.dumps(out, indent=2) if args.json else "CLOUD-1608 dry-run OK")
        if not args.json:
            for k, v in structural["checks"].items():
                print(f"  ok: {k}={v}")
        return 0

    live = asyncio.run(
        live_smoke(skip_build=args.skip_build, cold_path=args.cold_path)
    )
    out = {"mode": "live", **structural, "live": live}
    if args.json:
        print(json.dumps(out, indent=2))
    else:
        print("CLOUD-1608 local FS identity smoke OK")
        print(
            f"  fs_identity={live.get('fs_identity')} "
            f"fixture={live.get('fixture')} binary={live.get('binary')}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
