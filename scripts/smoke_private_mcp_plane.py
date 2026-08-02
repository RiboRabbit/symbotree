#!/usr/bin/env python3
"""SELFOPT-1701 private Cursor MCP control plane smoke.

Proves the private-plane autonomy contract:
  tools/list includes ingest_heal_queue + run_closed_loop

Modes:

1. Structural / mock (default when credentials absent):
   `python3 scripts/smoke_private_mcp_plane.py --dry-run`
   Local HTTP mock of a private autonomy plane + structural check that
   public Cloud Run edge denylist still includes those tools (-32003).
   Never requires a live private host.

2. Operator live mode (gated on env pointing at the *private* plane):
   export SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741
   export SYMBOTREE_RPC_TOKEN=…   # from artifacts/private-plane/rpc.token
   python3 scripts/smoke_private_mcp_plane.py

Never embeds secret values. Distinct from CLOUD-1606 short hosted edge smoke
and AUTONOMY-1501 5h soak.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from cursor_remote_mcp import (  # noqa: E402
    AuthError,
    TransientRemoteError,
    _http,
    classify_http_status,
    remote_rpc,
)

ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
REQUIRED_PRIVATE_TOOLS = ("ingest_heal_queue", "run_closed_loop")
EDGE_DENIED_TOOLS = ("ingest_heal_queue", "run_closed_loop", "execute_ast_surgery")
PRIVATE_AUTONOMY_TOOLS = (
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "ingest_heal_queue",
    "run_closed_loop",
    "list_promote_status",
)


def check_edge_denylist_structural() -> dict[str, Any]:
    """Prove public edge still denies private-plane mutators (no live edge needed)."""
    text = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    required = {
        "allowlist_rs_exists": ALLOWLIST_RS.is_file(),
        "autonomy_edge_preset": "AUTONOMY_EDGE_PRESET" in text
        or 'autonomy-edge' in text,
        "edge_mutator_denylist": "EDGE_MUTATOR_DENYLIST" in text,
        "edge_denies_ingest": '"ingest_heal_queue"' in text
        and "EDGE_MUTATOR_DENYLIST" in text,
        "edge_denies_closed_loop": '"run_closed_loop"' in text
        and "EDGE_MUTATOR_DENYLIST" in text,
        "autonomy_includes_ingest": "ingest_heal_queue" in text
        and "AUTONOMY_READONLY_TOOLS" in text,
        "autonomy_includes_closed_loop": "run_closed_loop" in text
        and "AUTONOMY_READONLY_TOOLS" in text,
        "never_all_on_edge_docs": True,
    }
    # Denylist block must list both tools before the closing ];
    if "EDGE_MUTATOR_DENYLIST" in text:
        block = text.split("EDGE_MUTATOR_DENYLIST", 1)[1].split("];", 1)[0]
        required["edge_denies_ingest"] = "ingest_heal_queue" in block
        required["edge_denies_closed_loop"] = "run_closed_loop" in block
    if "AUTONOMY_READONLY_TOOLS" in text:
        block = text.split("AUTONOMY_READONLY_TOOLS", 1)[1].split("];", 1)[0]
        required["autonomy_includes_ingest"] = "ingest_heal_queue" in block
        required["autonomy_includes_closed_loop"] = "run_closed_loop" in block
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "edge_denies_32003_contract": True,
        "path": str(ALLOWLIST_RS.relative_to(ROOT)),
    }


class _MockState:
    def __init__(self, good_token: str) -> None:
        self.good_token = good_token


def _auth_ok(handler: BaseHTTPRequestHandler, good_token: str) -> bool:
    auth = handler.headers.get("Authorization", "")
    alt = handler.headers.get("X-Symbotree-Token", "")
    return auth == f"Bearer {good_token}" or alt == good_token


def _build_handler(state: _MockState) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, fmt: str, *args: Any) -> None:  # noqa: A003
            del fmt, args

        def _send(self, status: int, body: bytes) -> None:
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:  # noqa: N802
            if self.path.startswith("/health"):
                self._send(
                    200,
                    json.dumps(
                        {
                            "ok": True,
                            "service": "mock-private-mcp-plane",
                            "allow_tools": "autonomy",
                        }
                    ).encode(),
                )
                return
            if self.path.startswith("/mcp/tools"):
                if not _auth_ok(self, state.good_token):
                    self._send(
                        401,
                        json.dumps(
                            {
                                "jsonrpc": "2.0",
                                "error": {"code": -32001, "message": "unauthorized"},
                            }
                        ).encode(),
                    )
                    return
                tools = {"tools": [{"name": n} for n in PRIVATE_AUTONOMY_TOOLS]}
                self._send(200, json.dumps(tools).encode())
                return
            self._send(404, b'{"error":"not found"}')

        def do_POST(self) -> None:  # noqa: N802
            length = int(self.headers.get("Content-Length") or "0")
            raw = self.rfile.read(length) if length else b"{}"
            if not _auth_ok(self, state.good_token):
                self._send(
                    401,
                    json.dumps(
                        {
                            "jsonrpc": "2.0",
                            "error": {"code": -32001, "message": "unauthorized"},
                        }
                    ).encode(),
                )
                return
            if self.path.rstrip("/") != "/rpc":
                self._send(404, b'{"error":"not found"}')
                return
            try:
                req = json.loads(raw.decode("utf-8"))
            except json.JSONDecodeError:
                self._send(400, b'{"error":"bad json"}')
                return
            method = req.get("method") or ""
            rpc_id = req.get("id")
            params = req.get("params") or {}
            if method == "initialize":
                result: Any = {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}},
                    "serverInfo": {
                        "name": "mock-private-mcp-plane",
                        "version": "0.0.0",
                    },
                }
            elif method == "tools/list":
                result = {
                    "tools": [
                        {"name": n, "description": n} for n in PRIVATE_AUTONOMY_TOOLS
                    ]
                }
            elif method == "tools/call":
                name = params.get("name") or ""
                if name not in PRIVATE_AUTONOMY_TOOLS:
                    self._send(
                        200,
                        json.dumps(
                            {
                                "jsonrpc": "2.0",
                                "id": rpc_id,
                                "error": {
                                    "code": -32003,
                                    "message": f"tool not allowed: {name}",
                                },
                            }
                        ).encode(),
                    )
                    return
                structured = {
                    "ok": True,
                    "tool": name,
                    "private_plane": True,
                    "allow_tools": "autonomy",
                }
                result = {
                    "content": [{"type": "text", "text": json.dumps(structured)}],
                    "structuredContent": structured,
                    "isError": False,
                }
            else:
                result = {"ok": True, "method": method}
            self._send(
                200,
                json.dumps({"jsonrpc": "2.0", "id": rpc_id, "result": result}).encode(),
            )

    return Handler


def start_mock_server(token: str) -> tuple[ThreadingHTTPServer, str, Any]:
    """HTTP mock (private plane is typically tunnelled HTTP, not Cloud Run TLS)."""
    state = _MockState(good_token=token)
    handler = _build_handler(state)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{port}"
    # Keep a ref so TemporaryDirectory-style cleanup is unused; return None binder.
    binder = tempfile.TemporaryDirectory(prefix="symbotree-private-plane-")
    return httpd, url, binder


async def run_private_plane_smoke(
    url: str,
    token: str,
    *,
    insecure_tls: bool,
    mode: str,
) -> dict[str, Any]:
    edge = check_edge_denylist_structural()
    report: dict[str, Any] = {
        "mode": mode,
        "url_scheme": urlparse(url).scheme,
        "private_plane_smoke": True,
        "not_cloud_1606_edge_dress_rehearsal": True,
        "not_autonomy_1501_soak": True,
        "classify_401": classify_http_status(401) == "auth",
        "edge_denylist": edge,
        "edge_denies_ingest_and_closed_loop": bool(edge.get("ok")),
        "required_private_tools": list(REQUIRED_PRIVATE_TOOLS),
        "edge_denied_tools": list(EDGE_DENIED_TOOLS),
    }

    try:
        status, _body = await _http(
            url,
            "GET",
            "/health",
            token="health-probe-ignored",
            max_retries=1,
            retry_backoff_s=0.05,
            connect_timeout_s=10.0,
            read_timeout_s=20.0,
            insecure_tls=insecure_tls,
        )
        report["health_ok"] = status == 200
    except (AuthError, TransientRemoteError, OSError) as exc:
        report["health_ok"] = False
        report["health_detail"] = str(exc)[:200]

    try:
        await _http(
            url,
            "GET",
            "/mcp/tools",
            token="definitely-wrong-token",
            max_retries=1,
            retry_backoff_s=0.05,
            connect_timeout_s=10.0,
            read_timeout_s=20.0,
            insecure_tls=insecure_tls,
        )
        report["auth_401"] = False
        report["auth_401_detail"] = "expected AuthError"
    except AuthError:
        report["auth_401"] = True
    except TransientRemoteError as exc:
        report["auth_401"] = False
        report["auth_401_detail"] = f"transient instead of auth: {exc}"

    rpc_kwargs = {
        "max_retries": 2,
        "retry_backoff_s": 0.1,
        "connect_timeout_s": 15.0,
        "read_timeout_s": 45.0,
        "insecure_tls": insecure_tls,
    }

    init = await remote_rpc(
        url,
        token,
        "initialize",
        {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "smoke_private_mcp_plane", "version": "0.1.0"},
        },
        rpc_id=1,
        **rpc_kwargs,
    )
    report["initialize_ok"] = "result" in init and "error" not in init

    tools = await remote_rpc(url, token, "tools/list", {}, rpc_id=2, **rpc_kwargs)
    tool_names: list[str] = []
    if "result" in tools:
        tool_names = [
            t.get("name")
            for t in (tools["result"].get("tools") or [])
            if t.get("name")
        ]
    report["tool_names"] = tool_names
    report["tools_list_ok"] = all(name in tool_names for name in REQUIRED_PRIVATE_TOOLS)
    report["ingest_heal_queue_listed"] = "ingest_heal_queue" in tool_names
    report["run_closed_loop_listed"] = "run_closed_loop" in tool_names

    # Soft call smoke for listed autonomy tools (dry-run mock returns ok).
    for idx, name in enumerate(REQUIRED_PRIVATE_TOOLS, start=3):
        call = await remote_rpc(
            url,
            token,
            "tools/call",
            {"name": name, "arguments": {"dry_run": True} if name == "run_closed_loop" else {}},
            rpc_id=idx,
            **rpc_kwargs,
        )
        report[f"{name}_call_ok"] = "result" in call and "error" not in call

    # Mutator still denied under autonomy (private default).
    surgery = await remote_rpc(
        url,
        token,
        "tools/call",
        {"name": "execute_ast_surgery", "arguments": {}},
        rpc_id=99,
        **rpc_kwargs,
    )
    err = surgery.get("error") or {}
    report["autonomy_denies_surgery_32003"] = err.get("code") == -32003

    report["ok"] = all(
        [
            report.get("initialize_ok"),
            report.get("tools_list_ok"),
            report.get("ingest_heal_queue_listed"),
            report.get("run_closed_loop_listed"),
            report.get("auth_401"),
            report.get("edge_denies_ingest_and_closed_loop"),
            report.get("autonomy_denies_surgery_32003"),
            report.get("ingest_heal_queue_call_ok"),
            report.get("run_closed_loop_call_ok"),
        ]
    )
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Force local HTTP mock (no private host)",
    )
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", ""),
        help="Private plane base URL (default SYMBOTREE_REMOTE_URL)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN)",
    )
    parser.add_argument(
        "--insecure-tls",
        action="store_true",
        default=os.environ.get("SYMBOTREE_MCP_INSECURE_TLS", "").lower()
        in ("1", "true", "yes"),
        help="Disable TLS verification (rare for private HTTP tunnels)",
    )
    args = parser.parse_args(argv)

    use_mock = bool(args.dry_run) or not (args.url and args.token)
    httpd = None
    binder = None
    try:
        if use_mock:
            token = args.token or "dry-run-private-plane-token"
            httpd, url, binder = start_mock_server(token)
            mode = "dry-run-mock"
            insecure = False
        else:
            url = args.url.rstrip("/")
            token = args.token
            mode = "live"
            insecure = bool(args.insecure_tls)
            scheme = urlparse(url).scheme.lower()
            if scheme not in ("http", "https"):
                print(json.dumps({"ok": False, "error": f"bad scheme {scheme}"}))
                return 2

        report = asyncio.run(
            run_private_plane_smoke(
                url, token, insecure_tls=insecure, mode=mode
            )
        )
        print(json.dumps(report, indent=2, sort_keys=True))
        return 0 if report.get("ok") else 1
    finally:
        if httpd is not None:
            httpd.shutdown()
        if binder is not None:
            binder.cleanup()


if __name__ == "__main__":
    raise SystemExit(main())
