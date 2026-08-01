#!/usr/bin/env python3
"""Simulate an external AI agent calling Symbotree MCP tools over a UNIX socket.

CLI-1102 testing strategy: connect to `symbotreed`, invoke tools/list +
execute_ast_surgery / query_ast_node / run_sast_scan, and assert valid
JSON-RPC responses. Concurrent requests must succeed without dropped
connections.

Usage:
  python scripts/agent_mcp_client.py --socket /tmp/symbotree.sock --token SECRET \\
      --surgery samples/intent/raw_sql.c --query samples/hello/hello.py
"""

from __future__ import annotations

import argparse
import asyncio
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python" / "symbotree_orchestrator"))

from symbotree_orchestrator.rpc_daemon import (  # noqa: E402
    dispatch_concurrent_scans,
    dispatch_execute_ast_surgery,
    dispatch_mcp_tools_list,
    dispatch_query_ast_node,
    rpc_call,
)


async def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--socket", required=True, help="UNIX domain socket path")
    parser.add_argument("--token", required=True, help="Bearer token")
    parser.add_argument(
        "--surgery",
        default=str(ROOT / "samples/intent/raw_sql.c"),
        help="Source file for execute_ast_surgery",
    )
    parser.add_argument(
        "--query",
        default=str(ROOT / "samples/hello/hello.py"),
        help="Source file for query_ast_node / run_sast_scan",
    )
    parser.add_argument(
        "--cache",
        default="",
        help="Optional SQLite cache path (defaults to a temp file beside the socket)",
    )
    parser.add_argument("--concurrent", type=int, default=8)
    args = parser.parse_args()

    cache = args.cache or str(Path(args.socket).with_suffix(".cache.db"))
    surgery_cache = str(Path(cache).with_name("surgery-cache.db"))

    init = await rpc_call(
        args.socket,
        args.token,
        rpc_id=1,
        method="initialize",
        params={
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "agent_mcp_client", "version": "0.1.0"},
        },
    )
    if not init.get("ok"):
        print("initialize failed:", init, file=sys.stderr)
        return 1

    tools = await dispatch_mcp_tools_list(args.socket, args.token)
    query = await dispatch_query_ast_node(
        args.socket, args.token, path=args.query, cache=cache
    )
    surgery = await dispatch_execute_ast_surgery(
        args.socket, args.token, path=args.surgery, cache=surgery_cache
    )
    concurrent = await dispatch_concurrent_scans(
        args.socket,
        args.token,
        path=args.query,
        cache=cache,
        clients=args.concurrent,
    )

    report = {
        "initialize": init.get("ok"),
        "tools": tools.get("ok"),
        "query_ast_node": query.get("ok"),
        "execute_ast_surgery": surgery.get("ok"),
        "concurrent": concurrent,
    }
    print(report)
    ok = all(
        [
            init.get("ok"),
            tools.get("ok"),
            query.get("ok"),
            surgery.get("ok"),
            concurrent.get("ok"),
        ]
    )
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main()))
