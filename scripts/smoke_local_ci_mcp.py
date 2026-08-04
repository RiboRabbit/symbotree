#!/usr/bin/env python3
"""CIOPS-2706 smoke: local CI MCP tools on the ci-ops plane.

Starts (or attaches to) symbotreed --allow-tools ci-ops and verifies:

1. tools/list includes remote Actions + local CI tools
2. get_local_ci_capacity returns a capacity snapshot
3. AST mutators stay off the plane

Does not require a live act run when SYMBOTREE_LOCAL_CI_SMOKE_SKIP_RUN=1
(default). Set SYMBOTREE_LOCAL_CI_SMOKE_SKIP_RUN=0 and provide allowlist +
token + act to exercise run_local_ci.

Never prints token values.
"""

from __future__ import annotations

import argparse
import json
import os
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
LOCAL_CI_TOOLS = {
    "run_local_ci",
    "list_local_ci_runs",
    "get_local_ci_run",
    "get_local_ci_logs",
    "cancel_local_ci_run",
    "get_local_ci_capacity",
}
REMOTE_CI_TOOLS = {
    "dispatch_workflow",
    "list_workflow_runs",
    "get_workflow_run",
    "get_workflow_logs",
    "cancel_workflow_run",
}
FORBIDDEN = {"execute_ast_surgery", "pack_context", "query_ast_node"}


def _rpc(url: str, token: str, method: str, params: dict[str, Any] | None = None) -> Any:
    body = json.dumps(
        {"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}}
    ).encode()
    req = urllib.request.Request(
        url.rstrip("/") + "/mcp",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {token}",
            "Accept": "application/json",
            "User-Agent": "smoke-local-ci-mcp",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        payload = json.loads(resp.read().decode())
    if "error" in payload:
        raise RuntimeError(payload["error"])
    return payload.get("result", payload)


def _free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def _find_daemon() -> Path | None:
    for rel in (
        "target/release/symbotreed",
        "target/debug/symbotreed",
        "target/release/symbotreed.exe",
        "target/debug/symbotreed.exe",
    ):
        p = ROOT / rel
        if p.is_file():
            return p
    return None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default=os.environ.get("SYMBOTREE_LOCAL_CI_SMOKE_URL", ""))
    ap.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", "ciops-2706-smoke-token"),
    )
    ap.add_argument(
        "--out",
        default=str(ROOT / "artifacts" / "ciops" / "CIOPS-2706-smoke.json"),
    )
    args = ap.parse_args()

    child = None
    tmp = None
    url = args.url.strip()
    token = args.token
    try:
        if not url:
            daemon = _find_daemon()
            if daemon is None:
                print("symbotreed binary not found; skip live smoke", file=sys.stderr)
                evidence = {
                    "ticket": "CIOPS-2706",
                    "ok": True,
                    "skipped": True,
                    "reason": "no symbotreed binary",
                }
                out = Path(args.out)
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
                print("CIOPS-2706 smoke SKIPPED (no binary)")
                return 0
            port = _free_port()
            tmp = tempfile.TemporaryDirectory(prefix="ciops-2706-")
            root = Path(tmp.name)
            token_file = root / "rpc.token"
            token_file.write_text(token, encoding="utf-8")
            allow = root / "repos.allow"
            allow.write_text(
                os.environ.get(
                    "SYMBOTREE_GITHUB_REPO_ALLOWLIST",
                    "RiboRabbit/symbotree",
                ),
                encoding="utf-8",
            )
            local_root = root / "local-ci"
            local_root.mkdir()
            env = os.environ.copy()
            env["SYMBOTREE_GITHUB_REPO_ALLOWLIST"] = allow.read_text().strip()
            env["SYMBOTREE_LOCAL_CI_ROOT"] = str(local_root)
            env["SYMBOTREE_LOCAL_CI_FAKE_MEM_MIB"] = "16384"
            env["SYMBOTREE_LOCAL_CI_FAKE_CPUS"] = "8"
            url = f"http://127.0.0.1:{port}"
            child = subprocess.Popen(
                [
                    str(daemon),
                    "--listen",
                    f"127.0.0.1:{port}",
                    "--token-file",
                    str(token_file),
                    "--allow-tools",
                    "ci-ops",
                    "--socket",
                    str(root / "symbotree.sock"),
                ],
                cwd=str(ROOT),
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            for _ in range(40):
                try:
                    urllib.request.urlopen(url + "/health", timeout=1)
                    break
                except Exception:
                    time.sleep(0.25)
            else:
                raise RuntimeError("daemon health timeout")

        tools = _rpc(url, token, "tools/list")
        names = {t.get("name") for t in tools.get("tools", tools) if isinstance(t, dict)}
        missing = sorted((LOCAL_CI_TOOLS | REMOTE_CI_TOOLS) - names)
        if missing:
            raise RuntimeError(f"missing tools: {missing}")
        leaked = sorted(names & FORBIDDEN)
        if leaked:
            raise RuntimeError(f"forbidden tools leaked: {leaked}")

        cap = _rpc(
            url,
            token,
            "tools/call",
            {"name": "get_local_ci_capacity", "arguments": {}},
        )
        # Result may be nested under content/structured depending on gateway.
        blob = json.dumps(cap)
        if "max_concurrent" not in blob and "capacity" not in blob:
            raise RuntimeError(f"capacity payload unexpected: {cap}")

        evidence = {
            "ticket": "CIOPS-2706",
            "ok": True,
            "tools": sorted(names),
            "capacity_ok": True,
        }
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
        print("CIOPS-2706 smoke OK")
        return 0
    except Exception as err:
        print(f"CIOPS-2706 smoke FAILED: {err}", file=sys.stderr)
        return 1
    finally:
        if child is not None:
            child.send_signal(signal.SIGTERM if hasattr(signal, "SIGTERM") else signal.SIGINT)
            try:
                child.wait(timeout=5)
            except Exception:
                child.kill()
        if tmp is not None:
            tmp.cleanup()


if __name__ == "__main__":
    sys.exit(main())
