#!/usr/bin/env python3
"""CLOUD-1606 live dress rehearsal: tools/list → query_ast_node → run_sast_scan.

Short hosted smoke only (distinct from AUTONOMY-1501 5h soak).

Modes:

1. Structural / mock (default when credentials absent):
   `python3 scripts/smoke_live_dress_rehearsal.py --dry-run`
   Exercises a local HTTPS mock through the CLOUD-1605 bridge helpers.
   Never requires GCP credentials or a live Cloud Run URL.

2. Operator live mode (gated on env):
   export SYMBOTREE_REMOTE_URL=https://…run.app
   export SYMBOTREE_RPC_TOKEN=…   # from Secret Manager / local store — never commit
   python3 scripts/smoke_live_dress_rehearsal.py

Default remote fixture path (must exist in the runtime image):
  /work/samples/hello/hello.py

Never embeds secret values. Token comes from `--token` or
`SYMBOTREE_RPC_TOKEN` only.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import ssl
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

DEFAULT_FIXTURE_PATH = "/work/samples/hello/hello.py"
DEFAULT_CACHE_PATH = "/tmp/symbotree-dress-rehearsal-cache.db"
REQUIRED_TOOLS = ("query_ast_node", "run_sast_scan")


def _make_self_signed_cert(tmpdir: Path) -> tuple[Path, Path]:
    """Create a short-lived self-signed cert for local mock HTTPS."""
    try:
        from cryptography import x509
        from cryptography.hazmat.primitives import hashes, serialization
        from cryptography.hazmat.primitives.asymmetric import rsa
        from cryptography.x509.oid import NameOID
        import datetime
    except ImportError:
        cert = tmpdir / "mock.crt"
        key = tmpdir / "mock.key"
        import subprocess

        subprocess.run(
            [
                "openssl",
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-keyout",
                str(key),
                "-out",
                str(cert),
                "-days",
                "1",
                "-nodes",
                "-subj",
                "/CN=localhost",
            ],
            check=True,
            capture_output=True,
        )
        return cert, key

    key_obj = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    subject = issuer = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "localhost")])
    cert_obj = (
        x509.CertificateBuilder()
        .subject_name(subject)
        .issuer_name(issuer)
        .public_key(key_obj.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(datetime.datetime.now(datetime.timezone.utc))
        .not_valid_after(
            datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(days=1)
        )
        .add_extension(
            x509.SubjectAlternativeName([x509.DNSName("localhost")]),
            critical=False,
        )
        .sign(key_obj, hashes.SHA256())
    )
    cert = tmpdir / "mock.crt"
    key = tmpdir / "mock.key"
    cert.write_bytes(cert_obj.public_bytes(serialization.Encoding.PEM))
    key.write_bytes(
        key_obj.private_bytes(
            encoding=serialization.Encoding.PEM,
            format=serialization.PrivateFormat.TraditionalOpenSSL,
            encryption_algorithm=serialization.NoEncryption(),
        )
    )
    return cert, key


class _MockState:
    def __init__(self, good_token: str) -> None:
        self.good_token = good_token
        self.cold_start_remaining = 1


def _auth_ok(handler: BaseHTTPRequestHandler, good_token: str) -> bool:
    auth = handler.headers.get("Authorization", "")
    alt = handler.headers.get("X-Symbotree-Token", "")
    return auth == f"Bearer {good_token}" or alt == good_token


def _tool_result(name: str, path: str) -> dict[str, Any]:
    if name == "query_ast_node":
        structured = {
            "ok": True,
            "tool": "query_ast_node",
            "path": path,
            "node_count": 12,
            "language": "python",
        }
    elif name == "run_sast_scan":
        structured = {
            "ok": True,
            "tool": "run_sast_scan",
            "path": path,
            "findings": [],
        }
    else:
        return {
            "jsonrpc": "2.0",
            "error": {"code": -32003, "message": f"tool not allowed: {name}"},
        }
    return {
        "content": [{"type": "text", "text": json.dumps(structured)}],
        "structuredContent": structured,
        "isError": False,
    }


def _build_handler(state: _MockState) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, fmt: str, *args: Any) -> None:  # noqa: A003
            del fmt, args

        def _send(self, status: int, body: bytes, content_type: str = "application/json") -> None:
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:  # noqa: N802
            if self.path.startswith("/health"):
                self._send(
                    200,
                    json.dumps({"ok": True, "service": "mock-dress-rehearsal"}).encode(),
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
                tools = {
                    "tools": [
                        {"name": "query_ast_node"},
                        {"name": "run_sast_scan"},
                        {"name": "list_heal_queue"},
                    ]
                }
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
            if state.cold_start_remaining > 0:
                state.cold_start_remaining -= 1
                self._send(503, b'{"error":"cold start"}')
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
                    "serverInfo": {"name": "mock-dress-rehearsal", "version": "0.0.0"},
                }
            elif method == "tools/list":
                result = {
                    "tools": [
                        {"name": "query_ast_node", "description": "query"},
                        {"name": "run_sast_scan", "description": "sast"},
                        {"name": "list_heal_queue", "description": "queue"},
                    ]
                }
            elif method == "tools/call":
                name = params.get("name") or ""
                args = params.get("arguments") or {}
                path = args.get("path") or DEFAULT_FIXTURE_PATH
                if name == "execute_ast_surgery":
                    self._send(
                        200,
                        json.dumps(
                            {
                                "jsonrpc": "2.0",
                                "id": rpc_id,
                                "error": {
                                    "code": -32003,
                                    "message": "tool not allowed: execute_ast_surgery",
                                },
                            }
                        ).encode(),
                    )
                    return
                result = _tool_result(name, path)
                if "error" in result:
                    self._send(
                        200,
                        json.dumps(
                            {"jsonrpc": "2.0", "id": rpc_id, "error": result["error"]}
                        ).encode(),
                    )
                    return
            else:
                result = {"ok": True, "method": method}
            self._send(
                200,
                json.dumps({"jsonrpc": "2.0", "id": rpc_id, "result": result}).encode(),
            )

    return Handler


def start_mock_server(token: str) -> tuple[ThreadingHTTPServer, str, tempfile.TemporaryDirectory]:
    tmp = tempfile.TemporaryDirectory(prefix="symbotree-dress-rehearsal-")
    tmpdir = Path(tmp.name)
    cert, key = _make_self_signed_cert(tmpdir)
    state = _MockState(good_token=token)
    handler = _build_handler(state)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(certfile=str(cert), keyfile=str(key))
    httpd.socket = ctx.wrap_socket(httpd.socket, server_side=True)
    port = httpd.server_address[1]
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    url = f"https://127.0.0.1:{port}"
    httpd._symbotree_tmpdir = tmp  # type: ignore[attr-defined]
    return httpd, url, tmp


def _structured(rpc: dict[str, Any]) -> dict[str, Any] | None:
    result = rpc.get("result")
    if not isinstance(result, dict):
        return None
    structured = result.get("structuredContent")
    if isinstance(structured, dict):
        return structured
    content = result.get("content")
    if isinstance(content, list) and content:
        text = content[0].get("text") if isinstance(content[0], dict) else None
        if isinstance(text, str):
            try:
                parsed = json.loads(text)
            except json.JSONDecodeError:
                return None
            if isinstance(parsed, dict):
                return parsed
    if result.get("ok") is True:
        return result
    return None


async def run_dress_rehearsal(
    url: str,
    token: str,
    *,
    fixture_path: str,
    cache_path: str,
    insecure_tls: bool,
    mode: str,
) -> dict[str, Any]:
    report: dict[str, Any] = {
        "mode": mode,
        "url_scheme": urlparse(url).scheme,
        "tls": urlparse(url).scheme == "https",
        "fixture_path": fixture_path,
        "cache_path": cache_path,
        "classify_401": classify_http_status(401) == "auth",
        "classify_503": classify_http_status(503) == "cold_start",
        "not_autonomy_1501_soak": True,
        "short_hosted_smoke": True,
    }

    # Optional health (unauthenticated) — soft signal for live edge.
    # Bridge always sends Authorization; /health ignores it.
    try:
        status, _body = await _http(
            url,
            "GET",
            "/health",
            token="health-probe-ignored",
            max_retries=2,
            retry_backoff_s=0.1,
            connect_timeout_s=15.0,
            read_timeout_s=30.0,
            insecure_tls=insecure_tls,
        )
        report["health_ok"] = status == 200
    except (AuthError, TransientRemoteError, OSError) as exc:
        report["health_ok"] = False
        report["health_detail"] = str(exc)[:200]

    # Bad token → 401 (no retry success).
    try:
        await _http(
            url,
            "GET",
            "/mcp/tools",
            token="definitely-wrong-token",
            max_retries=2,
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
        "max_retries": 4,
        "retry_backoff_s": 0.2,
        "connect_timeout_s": 20.0,
        "read_timeout_s": 60.0,
        "insecure_tls": insecure_tls,
    }

    init = await remote_rpc(
        url,
        token,
        "initialize",
        {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "smoke_live_dress_rehearsal", "version": "0.1.0"},
        },
        rpc_id=1,
        **rpc_kwargs,
    )
    report["initialize_ok"] = "result" in init and "error" not in init

    tools = await remote_rpc(url, token, "tools/list", {}, rpc_id=2, **rpc_kwargs)
    tool_names: list[str] = []
    if "result" in tools:
        tool_names = [
            t.get("name") for t in (tools["result"].get("tools") or []) if t.get("name")
        ]
    report["tool_names"] = tool_names
    report["tools_list_ok"] = all(name in tool_names for name in REQUIRED_TOOLS)

    query = await remote_rpc(
        url,
        token,
        "tools/call",
        {
            "name": "query_ast_node",
            "arguments": {"path": fixture_path, "cache": cache_path},
        },
        rpc_id=11,
        **rpc_kwargs,
    )
    q_struct = _structured(query)
    report["query_ast_node_ok"] = bool(
        q_struct and q_struct.get("ok") and int(q_struct.get("node_count") or 0) > 0
    )
    if not report["query_ast_node_ok"]:
        report["query_ast_node_detail"] = {
            "error": query.get("error"),
            "structured": q_struct,
        }

    scan = await remote_rpc(
        url,
        token,
        "tools/call",
        {
            "name": "run_sast_scan",
            "arguments": {"path": fixture_path, "cache": cache_path},
        },
        rpc_id=12,
        **rpc_kwargs,
    )
    s_struct = _structured(scan)
    report["run_sast_scan_ok"] = bool(s_struct and s_struct.get("ok"))
    if not report["run_sast_scan_ok"]:
        report["run_sast_scan_detail"] = {
            "error": scan.get("error"),
            "structured": s_struct,
        }

    denied = await remote_rpc(
        url,
        token,
        "tools/call",
        {
            "name": "execute_ast_surgery",
            "arguments": {"path": fixture_path},
        },
        rpc_id=13,
        **rpc_kwargs,
    )
    denied_code = (denied.get("error") or {}).get("code")
    report["mutator_denied_32003"] = denied_code == -32003

    report["ok"] = bool(
        report.get("tls")
        and report.get("classify_401")
        and report.get("classify_503")
        and report.get("auth_401")
        and report.get("initialize_ok")
        and report.get("tools_list_ok")
        and report.get("query_ast_node_ok")
        and report.get("run_sast_scan_ok")
        and report.get("mutator_denied_32003")
        and report.get("short_hosted_smoke")
        and report.get("not_autonomy_1501_soak")
    )
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", ""),
        help="Live Cloud Run HTTPS URL (or set SYMBOTREE_REMOTE_URL)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN); never commit",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural mock rehearsal (no GCP / no live URL required)",
    )
    parser.add_argument(
        "--fixture-path",
        default=os.environ.get("SYMBOTREE_DRESS_FIXTURE", DEFAULT_FIXTURE_PATH),
        help=f"Remote source path for query/SAST (default {DEFAULT_FIXTURE_PATH})",
    )
    parser.add_argument(
        "--cache-path",
        default=os.environ.get("SYMBOTREE_DRESS_CACHE", DEFAULT_CACHE_PATH),
        help=f"Remote SQLite cache path (default {DEFAULT_CACHE_PATH})",
    )
    parser.add_argument(
        "--insecure-tls",
        action="store_true",
        help="Disable TLS verification (required for --dry-run self-signed cert)",
    )
    args = parser.parse_args(argv)

    httpd = None
    tmp_keep = None
    # Prefer explicit --dry-run; otherwise auto dry-run when credentials absent.
    want_live = bool(args.url and args.token) and not args.dry_run
    if not want_live:
        mock_token = args.token or "mock-dress-rehearsal-token-not-for-production"
        httpd, url, tmp_keep = start_mock_server(mock_token)
        token = mock_token
        insecure = True
        mode = "dry-run-mock"
        # Dry-run mock still uses the hosted fixture path contract.
        fixture_path = args.fixture_path or DEFAULT_FIXTURE_PATH
    else:
        url = args.url.rstrip("/")
        token = args.token
        insecure = args.insecure_tls
        mode = "live"
        fixture_path = args.fixture_path
        if urlparse(url).scheme != "https":
            print("live dress rehearsal expects an https:// Cloud Run URL", file=sys.stderr)
            return 2

    try:
        report = asyncio.run(
            run_dress_rehearsal(
                url,
                token,
                fixture_path=fixture_path,
                cache_path=args.cache_path,
                insecure_tls=insecure,
                mode=mode,
            )
        )
    finally:
        if httpd is not None:
            httpd.shutdown()
        if tmp_keep is not None:
            tmp_keep.cleanup()

    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
