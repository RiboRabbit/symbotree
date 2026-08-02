#!/usr/bin/env python3
"""Mocked remote MCP client for AUTONOMY-1502 DoD checks.

Connects to the authenticated TCP gateway (not the UNIX socket), lists tools,
invokes query_ast_node + run_sast_scan, and asserts unauthenticated calls fail.

Usage:
  python3 scripts/agent_remote_mcp_client.py \\
      --url http://127.0.0.1:8741 --token SECRET \\
      --query samples/hello/hello.py
"""

from __future__ import annotations

import argparse
import asyncio
import sys
import tempfile
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python" / "symbotree_orchestrator"))

from symbotree_orchestrator.remote_mcp import (  # noqa: E402
    dispatch_auth_failure,
    dispatch_remote_query_scan,
    dispatch_tools_list,
    remote_rpc_call,
)


async def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default="http://127.0.0.1:8741",
        help="Remote gateway base URL",
    )
    parser.add_argument("--token", required=True, help="Bearer token")
    parser.add_argument(
        "--query",
        default=str(ROOT / "samples/hello/hello.py"),
        help="Source file for query_ast_node / run_sast_scan",
    )
    parser.add_argument("--cache", default="", help="Optional SQLite cache path")
    args = parser.parse_args()

    parsed = urlparse(args.url)
    host = parsed.hostname or "127.0.0.1"
    port = parsed.port or 8741

    init = await remote_rpc_call(
        host,
        port,
        args.token,
        rpc_id=1,
        method="initialize",
        params={
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "agent_remote_mcp_client", "version": "0.1.0"},
        },
    )
    auth = await dispatch_auth_failure(host, port)
    tools = await dispatch_tools_list(host, port, args.token)
    cache = args.cache or str(Path(tempfile.mkdtemp(prefix="remote-mcp-")) / "cache.db")
    query_scan = await dispatch_remote_query_scan(
        host, port, args.token, path=args.query, cache=cache
    )

    report = {
        "initialize": init.get("ok"),
        "auth_failure": auth.get("ok"),
        "tools": tools.get("ok"),
        "tool_names": tools.get("tool_names"),
        "query_and_scan": query_scan.get("ok"),
    }
    print(report)
    ok = all(
        [
            init.get("ok"),
            auth.get("ok"),
            tools.get("ok"),
            query_scan.get("ok"),
        ]
    )
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main()))
