#!/usr/bin/env python3
"""CIOPS-2604 smoke: ci-ops MCP plane manages GitHub Actions without shell gh.

Starts a local `symbotreed --allow-tools ci-ops` (or attaches to --url), then:

1. Authenticated GET /mcp/tools — expects CIOPS v1 tools only
2. tools/call list_workflow_runs on each allowlisted repo
3. tools/call get_workflow_run for one recent run
4. tools/call list_workflow_runs on a denied repo — must fail

Env (required for live GitHub calls):

  SYMBOTREE_GITHUB_TOKEN or GITHUB_TOKEN or GH_PAT
  SYMBOTREE_GITHUB_REPO_ALLOWLIST  (CSV owner/name; default below)

Never prints token values. Evidence JSON goes to --out (default under
artifacts/ciops/).

Usage:

  export GH_PAT=...   # or SYMBOTREE_GITHUB_TOKEN
  python3 scripts/smoke_ciops_mcp.py

  # Against a live cinf Tailscale session:
  export SYMBOTREE_RPC_TOKEN=...
  python3 scripts/smoke_ciops_mcp.py --url http://<TS_IP>:8741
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
DEFAULT_ALLOWLIST = "RiboRabbit/cinf,RiboRabbit/tinf,RiboRabbit/symbotree"
CIOPS_TOOLS = {
    "dispatch_workflow",
    "list_workflow_runs",
    "get_workflow_run",
    "get_workflow_logs",
    "cancel_workflow_run",
}
FORBIDDEN_ON_PLANE = {"execute_ast_surgery", "pack_context", "query_ast_node"}


def _resolve_token() -> str:
    for key in ("SYMBOTREE_GITHUB_TOKEN", "GITHUB_TOKEN", "GH_PAT"):
        val = os.environ.get(key, "").strip()
        if val:
            return val
    raise SystemExit(
        "missing GitHub token: set SYMBOTREE_GITHUB_TOKEN, GITHUB_TOKEN, or GH_PAT"
    )


def _http_json(
    method: str,
    url: str,
    *,
    token: str | None = None,
    body: dict[str, Any] | None = None,
    timeout: float = 30.0,
) -> tuple[int, Any]:
    data = None if body is None else json.dumps(body).encode()
    headers = {"Accept": "application/json", "User-Agent": "smoke-ciops-mcp"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    if data is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode()
            parsed: Any = json.loads(raw) if raw.strip() else {}
            return resp.status, parsed
    except urllib.error.HTTPError as err:
        raw = err.read().decode() if err.fp else ""
        try:
            parsed = json.loads(raw) if raw.strip() else {"message": raw}
        except json.JSONDecodeError:
            parsed = {"message": raw}
        return err.code, parsed


def _rpc(url: str, mcp_token: str, method: str, params: dict[str, Any]) -> Any:
    status, body = _http_json(
        "POST",
        f"{url.rstrip('/')}/rpc",
        token=mcp_token,
        body={"jsonrpc": "2.0", "id": 1, "method": method, "params": params},
    )
    if status != 200:
        raise RuntimeError(f"rpc HTTP {status}: {body}")
    if "error" in body and body["error"]:
        raise RuntimeError(f"rpc error: {body['error']}")
    return body.get("result", body)


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def _find_symbotreed() -> Path:
    for cand in (
        ROOT / "target" / "debug" / "symbotreed",
        ROOT / "target" / "release" / "symbotreed",
    ):
        if cand.is_file():
            return cand
    raise SystemExit("symbotreed binary not found; run: cargo build -p symbotree-daemon")


def _wait_health(url: str, timeout: float = 30.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            status, _ = _http_json("GET", f"{url.rstrip('/')}/health", timeout=2.0)
            if status == 200:
                return
        except Exception:
            pass
        time.sleep(0.2)
    raise RuntimeError(f"daemon health not ready at {url}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default="",
        help="Existing MCP base URL (e.g. Tailscale cinf session). "
        "If omitted, spawn local symbotreed.",
    )
    parser.add_argument(
        "--mcp-token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", "ciops-2604-smoke-token"),
        help="MCP bearer (default SYMBOTREE_RPC_TOKEN or fixed smoke token)",
    )
    parser.add_argument(
        "--allowlist",
        default=os.environ.get("SYMBOTREE_GITHUB_REPO_ALLOWLIST", DEFAULT_ALLOWLIST),
        help="CSV owner/name allowlist",
    )
    parser.add_argument(
        "--out",
        default=str(ROOT / "artifacts" / "ciops" / "CIOPS-2604-smoke.json"),
        help="Evidence JSON path (no secrets)",
    )
    parser.add_argument(
        "--deny-repo",
        default="octocat/Hello-World",
        help="Repo that must be rejected by allowlist",
    )
    args = parser.parse_args()

    gh_token = _resolve_token()
    allowlist = [r.strip() for r in args.allowlist.split(",") if r.strip()]
    if not allowlist:
        raise SystemExit("empty allowlist")

    child: subprocess.Popen[bytes] | None = None
    tmp: tempfile.TemporaryDirectory[str] | None = None
    base_url = args.url.strip()
    mcp_token = args.mcp_token.strip()

    evidence: dict[str, Any] = {
        "ticket": "CIOPS-2604",
        "ok": False,
        "base_url": None,
        "allowlist": allowlist,
        "tools": [],
        "list_runs": {},
        "get_run": None,
        "deny_rejected": False,
        "notes": [],
    }

    try:
        if not base_url:
            tmp = tempfile.TemporaryDirectory(prefix="ciops-smoke-")
            tdir = Path(tmp.name)
            token_file = tdir / "mcp.token"
            token_file.write_text(mcp_token)
            gh_file = tdir / "gh.token"
            gh_file.write_text(gh_token)
            port = _free_port()
            listen = f"127.0.0.1:{port}"
            base_url = f"http://{listen}"
            bin_path = _find_symbotreed()
            env = os.environ.copy()
            env["SYMBOTREE_GITHUB_TOKEN_FILE"] = str(gh_file)
            env["SYMBOTREE_GITHUB_REPO_ALLOWLIST"] = ",".join(allowlist)
            # Prefer file over ambient GH_PAT for the daemon process.
            env.pop("GH_PAT", None)
            env["SYMBOTREE_GITHUB_TOKEN"] = gh_token
            child = subprocess.Popen(
                [
                    str(bin_path),
                    "--socket",
                    str(tdir / "symbotree.sock"),
                    "--listen",
                    listen,
                    "--token-file",
                    str(token_file),
                    "--allow-tools",
                    "ci-ops",
                ],
                cwd=str(ROOT),
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
            )
            evidence["notes"].append(f"spawned local symbotreed listen={listen}")
            _wait_health(base_url)
        else:
            _wait_health(base_url)

        evidence["base_url"] = base_url

        # 1) tools/list
        status, tools_body = _http_json(
            "GET", f"{base_url.rstrip('/')}/mcp/tools", token=mcp_token
        )
        if status != 200:
            raise RuntimeError(f"/mcp/tools HTTP {status}: {tools_body}")
        tools = tools_body.get("tools") or []
        names = {t.get("name") for t in tools if isinstance(t, dict)}
        evidence["tools"] = sorted(n for n in names if isinstance(n, str))
        missing = sorted(CIOPS_TOOLS - names)
        if missing:
            raise RuntimeError(f"missing CIOPS tools: {missing}; have={sorted(names)}")
        leaked = sorted(names & FORBIDDEN_ON_PLANE)
        if leaked:
            raise RuntimeError(f"forbidden tools on ci-ops plane: {leaked}")
        evidence["notes"].append(f"tools/list ok count={len(names)}")

        # 2) list_workflow_runs per allowlisted repo
        sample_run_id: int | None = None
        sample_repo: str | None = None
        sample_url: str | None = None
        for repo in allowlist:
            result = _rpc(
                base_url,
                mcp_token,
                "tools/call",
                {
                    "name": "list_workflow_runs",
                    "arguments": {"repo": repo, "per_page": 5},
                },
            )
            # Handler returns structuredContent / text envelope depending on path.
            payload = result
            if isinstance(result, dict) and "structuredContent" in result:
                payload = result["structuredContent"]
            elif isinstance(result, dict) and "content" in result:
                # try parse text
                texts = [
                    c.get("text")
                    for c in result.get("content", [])
                    if isinstance(c, dict) and c.get("text")
                ]
                if texts:
                    try:
                        payload = json.loads(texts[0])
                    except json.JSONDecodeError:
                        payload = {"raw": texts[0][:500]}
            evidence["list_runs"][repo] = {
                "ok": bool(isinstance(payload, dict) and payload.get("ok", True)),
                "tool": (payload or {}).get("tool") if isinstance(payload, dict) else None,
            }
            runs = []
            if isinstance(payload, dict):
                runs = payload.get("workflow_runs") or []
                if not runs:
                    nested = payload.get("result") or {}
                    if isinstance(nested, dict):
                        runs = nested.get("workflow_runs") or []
            evidence["list_runs"][repo]["run_count"] = (
                len(runs) if isinstance(runs, list) else 0
            )
            if isinstance(payload, dict):
                evidence["list_runs"][repo]["total_count"] = payload.get("total_count")
            if runs and sample_run_id is None:
                sample_run_id = int(runs[0].get("id"))
                sample_repo = repo
                sample_url = runs[0].get("html_url")
            evidence["notes"].append(
                f"list_workflow_runs {repo} runs={len(runs) if isinstance(runs, list) else '?'}"
            )

        # 3) get_workflow_run
        if sample_run_id is not None and sample_repo is not None:
            result = _rpc(
                base_url,
                mcp_token,
                "tools/call",
                {
                    "name": "get_workflow_run",
                    "arguments": {"repo": sample_repo, "run_id": sample_run_id},
                },
            )
            payload = result.get("structuredContent", result) if isinstance(result, dict) else result
            evidence["get_run"] = {
                "repo": sample_repo,
                "run_id": sample_run_id,
                "html_url": sample_url,
                "ok": True,
            }
            evidence["notes"].append(
                f"get_workflow_run {sample_repo}#{sample_run_id} url={sample_url}"
            )
        else:
            evidence["notes"].append("no runs found to get_workflow_run (skipped)")

        # 4) deny non-allowlisted repo
        denied = False
        try:
            _rpc(
                base_url,
                mcp_token,
                "tools/call",
                {
                    "name": "list_workflow_runs",
                    "arguments": {"repo": args.deny_repo, "per_page": 1},
                },
            )
        except RuntimeError as err:
            denied = "not in SYMBOTREE_GITHUB_REPO_ALLOWLIST" in str(err) or "error" in str(
                err
            ).lower()
            evidence["notes"].append(f"deny {args.deny_repo}: {err}")
        evidence["deny_rejected"] = denied
        if not denied:
            raise RuntimeError(f"expected allowlist reject for {args.deny_repo}")

        evidence["ok"] = True
        print("CIOPS-2604 smoke OK")
        for note in evidence["notes"]:
            print(f"  - {note}")
        return 0
    except Exception as err:
        evidence["ok"] = False
        evidence["notes"].append(f"FAIL: {err}")
        print(f"CIOPS-2604 smoke FAILED: {err}", file=sys.stderr)
        if child is not None and child.stderr is not None:
            try:
                err_tail = child.stderr.read().decode(errors="replace")[-2000:]
                if err_tail.strip():
                    print(err_tail, file=sys.stderr)
            except Exception:
                pass
        return 1
    finally:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        # Never persist tokens.
        safe = dict(evidence)
        out_path.write_text(json.dumps(safe, indent=2) + "\n")
        print(f"evidence: {out_path}")
        if child is not None:
            child.send_signal(signal.SIGTERM)
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
        if tmp is not None:
            tmp.cleanup()


if __name__ == "__main__":
    sys.exit(main())
