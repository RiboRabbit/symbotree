#!/usr/bin/env python3
"""Cursor stdio MCP bridge to the AUTONOMY-1502 remote HTTP gateway.

Cursor speaks MCP over stdio; soak deployments expose CLI-1102 tools over
authenticated TCP HTTP JSON-RPC (`symbotreed --listen`). This bridge adapts
stdio MCP (`initialize`, `tools/list`, `tools/call`, `ping`) onto the remote
gateway while forwarding the Bearer token.

Usage (see docs/project-files/05-autonomy-ops/cursor-remote-mcp.md):

  export SYMBOTREE_RPC_TOKEN=...
  python3 scripts/cursor_remote_mcp.py --url http://127.0.0.1:8741

Cursor mcp.json snippet:

  {
    "mcpServers": {
      "symbotree-soak": {
        "command": "python3",
        "args": [
          "/path/to/symbotree/scripts/cursor_remote_mcp.py",
          "--url", "http://SOAK_HOST:8741"
        ],
        "env": { "SYMBOTREE_RPC_TOKEN": "<token>" }
      }
    }
  }
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import sys
from typing import Any
from urllib.parse import urlparse


async def _http(
    base: str,
    method: str,
    path: str,
    *,
    token: str,
    body: bytes | None = None,
    timeout_s: float = 120.0,
) -> tuple[int, bytes]:
    parsed = urlparse(base)
    host = parsed.hostname or "127.0.0.1"
    port = parsed.port or (443 if parsed.scheme == "https" else 80)
    if parsed.scheme == "https":
        raise SystemExit("HTTPS remote gateway is not implemented in this bridge; use HTTP")
    reader, writer = await asyncio.wait_for(
        asyncio.open_connection(host, port), timeout=timeout_s
    )
    try:
        headers = [
            f"{method} {path} HTTP/1.1",
            f"Host: {host}",
            f"Authorization: Bearer {token}",
            "Connection: close",
        ]
        if body is not None:
            headers.append("Content-Type: application/json")
            headers.append(f"Content-Length: {len(body)}")
        request = ("\r\n".join(headers) + "\r\n\r\n").encode("ascii")
        if body is not None:
            request += body
        writer.write(request)
        await writer.drain()
        header_bytes = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), timeout=timeout_s)
        header_text = header_bytes.decode("iso-8859-1", "replace")
        status = int(header_text.split(" ", 2)[1])
        content_length = 0
        for line in header_text.split("\r\n")[1:]:
            if line.lower().startswith("content-length:"):
                content_length = int(line.split(":", 1)[1].strip() or "0")
        body_bytes = b""
        if content_length > 0:
            body_bytes = await asyncio.wait_for(
                reader.readexactly(content_length), timeout=timeout_s
            )
        return status, body_bytes
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except (OSError, RuntimeError):
            pass


async def remote_rpc(
    base: str, token: str, method: str, params: dict[str, Any] | None, rpc_id: Any
) -> dict[str, Any]:
    payload = {
        "jsonrpc": "2.0",
        "id": rpc_id if rpc_id is not None else 1,
        "method": method,
        "params": params or {},
    }
    status, body = await _http(
        base, "POST", "/rpc", token=token, body=json.dumps(payload).encode("utf-8")
    )
    if status == 401:
        return {
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {"code": -32001, "message": "unauthorized"},
        }
    try:
        return json.loads(body.decode("utf-8"))
    except json.JSONDecodeError as exc:
        return {
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {"code": -32603, "message": f"bad remote body: {exc}"},
        }


def _write(msg: dict[str, Any]) -> None:
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


async def handle_line(base: str, token: str, line: str) -> None:
    line = line.strip()
    if not line:
        return
    try:
        req = json.loads(line)
    except json.JSONDecodeError:
        _write(
            {
                "jsonrpc": "2.0",
                "id": None,
                "error": {"code": -32700, "message": "parse error"},
            }
        )
        return

    rpc_id = req.get("id")
    method = req.get("method") or ""
    params = req.get("params") if isinstance(req.get("params"), dict) else {}

    # Notifications have no id; acknowledge silently for initialized.
    if rpc_id is None and method in ("notifications/initialized", "initialized"):
        return

    if method in ("initialize", "mcp/initialize"):
        remote = await remote_rpc(base, token, "initialize", params, rpc_id)
        _write(remote)
        return

    if method in ("ping", "notifications/cancelled"):
        _write({"jsonrpc": "2.0", "id": rpc_id, "result": {"ok": True}})
        return

    if method in ("tools/list", "mcp/tools/list"):
        remote = await remote_rpc(base, token, "tools/list", params or {}, rpc_id)
        _write(remote)
        return

    if method in ("tools/call", "mcp/tools/call"):
        remote = await remote_rpc(base, token, "tools/call", params or {}, rpc_id)
        _write(remote)
        return

    # Pass through other methods to the remote gateway.
    remote = await remote_rpc(base, token, method, params or {}, rpc_id)
    _write(remote)


async def amain(base: str, token: str) -> int:
    loop = asyncio.get_running_loop()
    while True:
        line = await loop.run_in_executor(None, sys.stdin.readline)
        if line == "":
            return 0
        await handle_line(base, token, line)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", "http://127.0.0.1:8741"),
        help="Remote gateway base URL (default SYMBOTREE_REMOTE_URL or http://127.0.0.1:8741)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN)",
    )
    args = parser.parse_args()
    if not args.token:
        print("SYMBOTREE_RPC_TOKEN / --token is required", file=sys.stderr)
        return 2
    return asyncio.run(amain(args.url.rstrip("/"), args.token))


if __name__ == "__main__":
    raise SystemExit(main())
