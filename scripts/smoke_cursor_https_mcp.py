#!/usr/bin/env python3
"""CLOUD-1605 local smoke for Cursor HTTPS MCP connectivity.

Exercises TLS + Bearer auth against either:

1. `--mock` — ephemeral local HTTPS server (self-signed) that simulates
   Cloud Run cold-start (503 then 200) and 401 for bad tokens.
2. `--url https://…` — operator-provided staged Cloud Run / tunnel URL.

Never embeds secret values. Token comes from `--token` or
`SYMBOTREE_RPC_TOKEN` (env / secret store only).

Usage:

  # Offline mock (no GCP / no live deploy):
  python3 scripts/smoke_cursor_https_mcp.py --mock

  # Staged URL (operator supplies URL + token via env):
  export SYMBOTREE_RPC_TOKEN=...   # from Secret Manager / local store
  python3 scripts/smoke_cursor_https_mcp.py \\
      --url https://symbotreed-xxxxx-uc.a.run.app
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


def _make_self_signed_cert(tmpdir: Path) -> tuple[Path, Path]:
    """Create a short-lived self-signed cert for local mock HTTPS."""
    try:
        from cryptography import x509
        from cryptography.hazmat.primitives import hashes, serialization
        from cryptography.hazmat.primitives.asymmetric import rsa
        from cryptography.x509.oid import NameOID
        import datetime
    except ImportError:
        # Fallback: openssl CLI (usually present in the Dev Container).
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
        self.rpc_hits = 0
        self.cold_start_remaining = 1  # first /rpc returns 503 once


def _auth_ok(handler: BaseHTTPRequestHandler, good_token: str) -> bool:
    auth = handler.headers.get("Authorization", "")
    alt = handler.headers.get("X-Symbotree-Token", "")
    if auth == f"Bearer {good_token}":
        return True
    if alt == good_token:
        return True
    return False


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
                body = json.dumps({"ok": True, "service": "mock-cloud-run"}).encode()
                self._send(200, body)
                return
            if self.path.startswith("/mcp/tools"):
                if not _auth_ok(self, state.good_token):
                    self._send(
                        401,
                        json.dumps(
                            {"jsonrpc": "2.0", "error": {"code": -32001, "message": "unauthorized"}}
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
                        {"jsonrpc": "2.0", "error": {"code": -32001, "message": "unauthorized"}}
                    ).encode(),
                )
                return
            if self.path.rstrip("/") != "/rpc":
                self._send(404, b'{"error":"not found"}')
                return
            state.rpc_hits += 1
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
            if method == "initialize":
                result = {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "mock-cloud-run", "version": "0.0.0"},
                }
            elif method == "tools/list":
                result = {
                    "tools": [
                        {"name": "query_ast_node", "description": "query"},
                        {"name": "run_sast_scan", "description": "sast"},
                    ]
                }
            else:
                result = {"ok": True, "method": method}
            self._send(
                200,
                json.dumps({"jsonrpc": "2.0", "id": rpc_id, "result": result}).encode(),
            )

    return Handler


def start_mock_server(token: str) -> tuple[ThreadingHTTPServer, str, tempfile.TemporaryDirectory]:
    tmp = tempfile.TemporaryDirectory(prefix="symbotree-mcp-smoke-")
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
    # Keep tmp alive for cert files for the lifetime of the server.
    httpd._symbotree_tmpdir = tmp  # type: ignore[attr-defined]
    return httpd, url, tmp


async def run_smoke(
    url: str,
    token: str,
    *,
    insecure_tls: bool,
    expect_cold_start_retry: bool,
) -> dict[str, Any]:
    report: dict[str, Any] = {
        "url_scheme": urlparse(url).scheme,
        "tls": urlparse(url).scheme == "https",
        "classify_401": classify_http_status(401) == "auth",
        "classify_503": classify_http_status(503) == "cold_start",
    }

    # 1) Bad token → 401, no retry success path.
    try:
        await _http(
            url,
            "GET",
            "/mcp/tools",
            token="definitely-wrong-token",
            max_retries=2,
            retry_backoff_s=0.05,
            connect_timeout_s=5.0,
            read_timeout_s=10.0,
            insecure_tls=insecure_tls,
        )
        report["auth_401"] = False
        report["auth_401_detail"] = "expected AuthError"
    except AuthError:
        report["auth_401"] = True
    except TransientRemoteError as exc:
        report["auth_401"] = False
        report["auth_401_detail"] = f"transient instead of auth: {exc}"

    # 2) Good token: cold-start retry then success (mock) or direct success (live).
    init = await remote_rpc(
        url,
        token,
        "initialize",
        {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "smoke_cursor_https_mcp", "version": "0.1.0"},
        },
        rpc_id=1,
        max_retries=4,
        retry_backoff_s=0.1,
        connect_timeout_s=10.0,
        read_timeout_s=30.0,
        insecure_tls=insecure_tls,
    )
    report["initialize_ok"] = "result" in init and "error" not in init
    if "error" in init:
        report["initialize_error"] = init["error"]

    tools = await remote_rpc(
        url,
        token,
        "tools/list",
        {},
        rpc_id=2,
        max_retries=2,
        retry_backoff_s=0.1,
        connect_timeout_s=10.0,
        read_timeout_s=30.0,
        insecure_tls=insecure_tls,
    )
    tool_names: list[str] = []
    if "result" in tools:
        tool_names = [t.get("name") for t in (tools["result"].get("tools") or []) if t.get("name")]
    report["tools_list_ok"] = "query_ast_node" in tool_names and "run_sast_scan" in tool_names
    report["tool_names"] = tool_names
    report["expect_cold_start_retry"] = expect_cold_start_retry
    report["ok"] = bool(
        report.get("tls")
        and report.get("classify_401")
        and report.get("classify_503")
        and report.get("auth_401")
        and report.get("initialize_ok")
        and report.get("tools_list_ok")
    )
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", ""),
        help="Staged HTTPS Cloud Run URL (or set SYMBOTREE_REMOTE_URL)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN); never commit",
    )
    parser.add_argument(
        "--mock",
        action="store_true",
        help="Run against a local self-signed HTTPS mock (no GCP required)",
    )
    parser.add_argument(
        "--insecure-tls",
        action="store_true",
        help="Disable TLS verification (required for --mock self-signed cert)",
    )
    args = parser.parse_args(argv)

    httpd = None
    tmp_keep = None
    expect_cold = False
    if args.mock:
        mock_token = args.token or "mock-smoke-token-not-for-production"
        httpd, url, tmp_keep = start_mock_server(mock_token)
        token = mock_token
        insecure = True
        expect_cold = True
    else:
        if not args.url:
            print("provide --url or --mock (and SYMBOTREE_RPC_TOKEN)", file=sys.stderr)
            return 2
        if not args.token:
            print("SYMBOTREE_RPC_TOKEN / --token is required for staged URL", file=sys.stderr)
            return 2
        url = args.url.rstrip("/")
        token = args.token
        insecure = args.insecure_tls
        if urlparse(url).scheme != "https":
            print("staged smoke expects an https:// URL (Cloud Run)", file=sys.stderr)
            return 2

    try:
        report = asyncio.run(
            run_smoke(url, token, insecure_tls=insecure, expect_cold_start_retry=expect_cold)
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
