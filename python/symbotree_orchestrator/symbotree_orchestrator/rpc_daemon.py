"""Async CLI-1102 MCP/RPC daemon verification.

Starts `symbotreed` on a private UNIX domain socket, then fans concurrent
JSON-RPC / MCP client fixtures (tools/list, query_ast_node, run_sast_scan,
execute_ast_surgery) without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
import os
import shutil
import tempfile
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary

#: DECODER-501 fixture used for execute_ast_surgery over MCP.
SURGERY_FIXTURE = "samples/intent/raw_sql.c"

#: Lightweight parse/hash/scan fixture.
QUERY_FIXTURE = "samples/hello/hello.py"

#: Concurrent client count for the connection-drop DoD.
CONCURRENT_CLIENTS = 8


def locate_symbotreed_binary(root: Path) -> str | None:
    """Find a built `symbotreed` binary, preferring release over debug."""
    for candidate in (
        root / "target" / "release" / "symbotreed",
        root / "target" / "debug" / "symbotreed",
    ):
        if candidate.is_file():
            return str(candidate)
    return shutil.which("symbotreed")


def _daemon_command(
    binary: str | None,
    *,
    socket: str,
    token: str,
    token_file: str,
) -> list[str] | None:
    if binary is not None:
        cmd = [binary]
    elif shutil.which("cargo") is not None:
        cmd = [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-daemon",
            "--bin",
            "symbotreed",
            "--",
        ]
    else:
        return None
    cmd.extend(
        [
            "--socket",
            socket,
            "--token",
            token,
            "--token-file",
            token_file,
            "--max-concurrent",
            "64",
        ]
    )
    return cmd


async def _http_over_uds(
    socket_path: str,
    method: str,
    path: str,
    *,
    token: str | None,
    body: bytes | None = None,
    timeout_s: float = 60.0,
) -> tuple[int, dict[str, str], bytes]:
    """Minimal HTTP/1.1 client over a UNIX domain socket."""
    reader, writer = await asyncio.wait_for(
        asyncio.open_unix_connection(socket_path), timeout=timeout_s
    )
    try:
        headers = [
            f"{method} {path} HTTP/1.1",
            "Host: localhost",
            "Connection: close",
        ]
        if token is not None:
            headers.append(f"Authorization: Bearer {token}")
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
        status_line, *header_lines = header_text.split("\r\n")
        status = int(status_line.split(" ", 2)[1])
        header_map: dict[str, str] = {}
        for line in header_lines:
            if not line or ":" not in line:
                continue
            key, value = line.split(":", 1)
            header_map[key.strip().lower()] = value.strip()
        content_length = int(header_map.get("content-length", "0") or "0")
        body_bytes = b""
        if content_length > 0:
            body_bytes = await asyncio.wait_for(reader.readexactly(content_length), timeout=timeout_s)
        return status, header_map, body_bytes
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except (OSError, RuntimeError):
            # Best-effort close on a Connection: close exchange.
            _ = None


async def rpc_call(
    socket_path: str,
    token: str,
    *,
    rpc_id: int,
    method: str,
    params: dict[str, Any] | None = None,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    payload = {
        "jsonrpc": "2.0",
        "id": rpc_id,
        "method": method,
        "params": params or {},
    }
    status, _headers, body = await _http_over_uds(
        socket_path,
        "POST",
        "/rpc",
        token=token,
        body=json.dumps(payload).encode("utf-8"),
        timeout_s=timeout_s,
    )
    try:
        parsed = json.loads(body.decode("utf-8"))
    except json.JSONDecodeError as exc:
        return {
            "ok": False,
            "status": status,
            "reason": f"non-JSON response: {exc}",
            "body": body.decode("utf-8", "replace")[:2000],
        }
    if status == 401:
        return {"ok": False, "status": status, "unauthorized": True, "response": parsed}
    if "error" in parsed and parsed["error"] is not None:
        return {"ok": False, "status": status, "response": parsed}
    return {"ok": True, "status": status, "response": parsed}


def _structured(result: dict[str, Any]) -> dict[str, Any] | None:
    response = result.get("response") or {}
    payload = response.get("result")
    if isinstance(payload, dict) and "structuredContent" in payload:
        structured = payload.get("structuredContent")
        return structured if isinstance(structured, dict) else None
    return payload if isinstance(payload, dict) else None


async def wait_for_daemon(socket_path: str, token: str, *, timeout_s: float = 30.0) -> bool:
    deadline = asyncio.get_running_loop().time() + timeout_s
    while asyncio.get_running_loop().time() < deadline:
        if Path(socket_path).exists():
            try:
                ping = await rpc_call(
                    socket_path, token, rpc_id=0, method="ping", timeout_s=2.0
                )
                if ping.get("ok"):
                    return True
            except (OSError, TimeoutError, asyncio.IncompleteReadError):
                pass
        await asyncio.sleep(0.05)
    return False


async def dispatch_mcp_tools_list(
    socket_path: str, token: str, *, timeout_s: float = 60.0
) -> dict[str, Any]:
    result = await rpc_call(
        socket_path, token, rpc_id=1, method="tools/list", timeout_s=timeout_s
    )
    if not result.get("ok"):
        return result
    tools = ((result.get("response") or {}).get("result") or {}).get("tools") or []
    names = [t.get("name") for t in tools if isinstance(t, dict)]
    required = {"execute_ast_surgery", "query_ast_node", "run_sast_scan"}
    missing = sorted(required - set(names))
    result["tool_names"] = names
    result["missing"] = missing
    result["ok"] = not missing
    return result


async def dispatch_query_ast_node(
    socket_path: str,
    token: str,
    *,
    path: str,
    cache: str,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    result = await rpc_call(
        socket_path,
        token,
        rpc_id=2,
        method="query_ast_node",
        params={"path": path, "cache": cache},
        timeout_s=timeout_s,
    )
    structured = _structured(result)
    if structured is None:
        result["ok"] = False
        return result
    result["structured"] = structured
    result["ok"] = bool(structured.get("ok")) and int(structured.get("node_count") or 0) > 0
    return result


async def dispatch_execute_ast_surgery(
    socket_path: str,
    token: str,
    *,
    path: str,
    cache: str,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    result = await rpc_call(
        socket_path,
        token,
        rpc_id=3,
        method="tools/call",
        params={
            "name": "execute_ast_surgery",
            "arguments": {
                "path": path,
                "target_name": "RawSQLExecution",
                "replacement_kind": "parameterized_query",
                "compile": True,
                "cache": cache,
            },
        },
        timeout_s=timeout_s,
    )
    structured = _structured(result)
    if structured is None:
        result["ok"] = False
        return result
    result["structured"] = structured
    result["ok"] = (
        bool(structured.get("ok"))
        and bool(structured.get("reparsed_ok"))
        and bool(structured.get("llm_syntax_bypassed"))
    )
    return result


async def dispatch_concurrent_scans(
    socket_path: str,
    token: str,
    *,
    path: str,
    cache: str,
    clients: int = CONCURRENT_CLIENTS,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    async def one(idx: int) -> dict[str, Any]:
        result = await rpc_call(
            socket_path,
            token,
            rpc_id=100 + idx,
            method="tools/call",
            params={
                "name": "run_sast_scan",
                "arguments": {"path": path, "cache": cache},
            },
            timeout_s=timeout_s,
        )
        structured = _structured(result)
        result["structured"] = structured
        result["ok"] = bool(structured and structured.get("ok"))
        return result

    gathered = await asyncio.gather(
        *[asyncio.create_task(one(i)) for i in range(clients)],
        return_exceptions=True,
    )
    successes = 0
    failures: list[str] = []
    for idx, item in enumerate(gathered):
        if isinstance(item, Exception):
            failures.append(f"client-{idx}: {item}")
            continue
        if item.get("ok"):
            successes += 1
        else:
            failures.append(f"client-{idx}: {item}")
    return {
        "ok": successes == clients and not failures,
        "clients": clients,
        "successes": successes,
        "failures": failures,
        "dropped_connections": clients - successes,
    }


async def verify_rpc_daemon(
    root: Path,
    *,
    timeout_s: float = 240.0,
) -> dict[str, Any]:
    """Fan CLI-1102 MCP client fixtures against a live `symbotreed` daemon."""
    binary = locate_symbotreed_binary(root)
    # Also accept a cargo-run fallback when no prebuilt binary exists.
    if binary is None and shutil.which("cargo") is None:
        # Fall back: if only the CLI binary exists, still skip rather than hang.
        _ = locate_symbotree_binary(root)
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotreed binary nor cargo is available",
        }

    tmp = tempfile.TemporaryDirectory(prefix="symbotree-rpc-")
    try:
        tmp_path = Path(tmp.name)
        socket_path = str(tmp_path / "symbotree.sock")
        token_file = str(tmp_path / "symbotree.token")
        cache_path = str(tmp_path / "cache.db")
        token = "cli-1102-orchestrator-token"

        cmd = _daemon_command(
            binary, socket=socket_path, token=token, token_file=token_file
        )
        if cmd is None:
            return {
                "ok": False,
                "skipped": True,
                "reason": "neither a built symbotreed binary nor cargo is available",
            }

        env = os.environ.copy()
        proc = await asyncio.create_subprocess_exec(
            *cmd,
            cwd=root,
            env=env,
            stdout=asyncio.subprocess.DEVNULL,
            stderr=asyncio.subprocess.PIPE,
        )
        try:
            ready = await wait_for_daemon(socket_path, token, timeout_s=min(60.0, timeout_s))
            if not ready:
                stderr = b""
                try:
                    stderr = await asyncio.wait_for(proc.stderr.read(), timeout=1.0)  # type: ignore[union-attr]
                except (OSError, TimeoutError, asyncio.IncompleteReadError):
                    stderr = b""
                return {
                    "ok": False,
                    "skipped": False,
                    "reason": "daemon failed to become ready",
                    "stderr": stderr.decode("utf-8", "replace")[-4000:],
                }

            tools_task = asyncio.create_task(
                dispatch_mcp_tools_list(socket_path, token, timeout_s=timeout_s)
            )
            query_task = asyncio.create_task(
                dispatch_query_ast_node(
                    socket_path,
                    token,
                    path=str(root / QUERY_FIXTURE),
                    cache=cache_path,
                    timeout_s=timeout_s,
                )
            )
            surgery_task = asyncio.create_task(
                dispatch_execute_ast_surgery(
                    socket_path,
                    token,
                    path=str(root / SURGERY_FIXTURE),
                    cache=str(tmp_path / "surgery-cache.db"),
                    timeout_s=timeout_s,
                )
            )
            tools_r, query_r, surgery_r = await asyncio.gather(
                tools_task, query_task, surgery_task
            )

            concurrent_r = await dispatch_concurrent_scans(
                socket_path,
                token,
                path=str(root / QUERY_FIXTURE),
                cache=cache_path,
                timeout_s=timeout_s,
            )

            ok = all(
                bool(r.get("ok"))
                for r in (tools_r, query_r, surgery_r, concurrent_r)
            )
            return {
                "ok": ok,
                "skipped": False,
                "chunk_count": 4,
                "tools": tools_r,
                "query_ast_node": query_r,
                "execute_ast_surgery": surgery_r,
                "concurrent": concurrent_r,
                "socket": socket_path,
            }
        finally:
            proc.terminate()
            try:
                await asyncio.wait_for(proc.wait(), timeout=5.0)
            except TimeoutError:
                proc.kill()
                await proc.wait()
    finally:
        tmp.cleanup()
