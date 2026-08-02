"""Async AUTONOMY-1502 remote MCP/API gateway verification (LangGraph node).

Starts `symbotreed` with an authenticated TCP `--listen` gateway and the
autonomy read-only allowlist, then fans concurrent contract checks without
blocking the event loop:

* auth failure (no token / wrong token → HTTP 401)
* tools/list under least-privilege allowlist
* mocked remote client: query_ast_node + run_sast_scan
* Cursor MCP config / docs present
"""

from __future__ import annotations

import asyncio
import json
import os
import shutil
import socket
import tempfile
from pathlib import Path
from typing import Any

from symbotree_orchestrator.rpc_daemon import locate_symbotreed_binary

#: Lightweight parse/hash/scan fixture for remote read-only tools.
QUERY_FIXTURE = "samples/hello/hello.py"

#: Autonomy allowlist must expose these read-only tools.
REQUIRED_REMOTE_TOOLS = {"query_ast_node", "run_sast_scan"}

#: Mutating tools must stay hidden under the autonomy allowlist.
FORBIDDEN_REMOTE_TOOLS = {"execute_ast_surgery", "attach_bpftime_probes"}

REMOTE_MCP_CHUNKS: list[str] = [
    "auth_failure",
    "tools_list",
    "remote_query_scan",
    "cursor_config",
]


def _daemon_command(
    binary: str | None,
    *,
    socket_path: str,
    listen: str,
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
            socket_path,
            "--listen",
            listen,
            "--token",
            token,
            "--token-file",
            token_file,
            "--allow-tools",
            "autonomy",
            "--max-concurrent",
            "32",
        ]
    )
    return cmd


def _free_listen() -> str:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    return f"127.0.0.1:{port}"


async def _http_tcp(
    host: str,
    port: int,
    method: str,
    path: str,
    *,
    token: str | None = None,
    body: bytes | None = None,
    timeout_s: float = 60.0,
) -> tuple[int, dict[str, str], bytes]:
    """Minimal HTTP/1.1 client over TCP (mocked remote Cursor client)."""
    reader, writer = await asyncio.wait_for(
        asyncio.open_connection(host, port), timeout=timeout_s
    )
    try:
        headers = [
            f"{method} {path} HTTP/1.1",
            f"Host: {host}",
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
            body_bytes = await asyncio.wait_for(
                reader.readexactly(content_length), timeout=timeout_s
            )
        return status, header_map, body_bytes
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except (OSError, RuntimeError):
            _ = None


async def remote_rpc_call(
    host: str,
    port: int,
    token: str | None,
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
    status, _headers, body = await _http_tcp(
        host,
        port,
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


async def wait_for_remote(
    host: str, port: int, *, timeout_s: float = 30.0
) -> bool:
    deadline = asyncio.get_running_loop().time() + timeout_s
    while asyncio.get_running_loop().time() < deadline:
        try:
            status, _headers, body = await _http_tcp(
                host, port, "GET", "/health", timeout_s=2.0
            )
            if status == 200:
                payload = json.loads(body.decode("utf-8"))
                if payload.get("ok") is True and payload.get("remote_gateway") is True:
                    return True
        except (OSError, TimeoutError, asyncio.IncompleteReadError, json.JSONDecodeError):
            pass
        await asyncio.sleep(0.05)
    return False


async def dispatch_auth_failure(
    host: str, port: int, *, timeout_s: float = 30.0
) -> dict[str, Any]:
    missing = await remote_rpc_call(
        host, port, None, rpc_id=1, method="tools/list", timeout_s=timeout_s
    )
    wrong = await remote_rpc_call(
        host,
        port,
        "definitely-wrong-token",
        rpc_id=2,
        method="tools/list",
        timeout_s=timeout_s,
    )
    ok = bool(missing.get("unauthorized")) and bool(wrong.get("unauthorized"))
    return {
        "ok": ok,
        "missing_token": missing,
        "wrong_token": wrong,
    }


async def dispatch_tools_list(
    host: str, port: int, token: str, *, timeout_s: float = 60.0
) -> dict[str, Any]:
    result = await remote_rpc_call(
        host, port, token, rpc_id=3, method="tools/list", timeout_s=timeout_s
    )
    if not result.get("ok"):
        return result
    tools = ((result.get("response") or {}).get("result") or {}).get("tools") or []
    names = [t.get("name") for t in tools if isinstance(t, dict)]
    missing = sorted(REQUIRED_REMOTE_TOOLS - set(names))
    leaked = sorted(FORBIDDEN_REMOTE_TOOLS & set(names))
    result["tool_names"] = names
    result["missing"] = missing
    result["leaked_mutating"] = leaked
    result["ok"] = not missing and not leaked
    return result


async def dispatch_remote_query_scan(
    host: str,
    port: int,
    token: str,
    *,
    path: str,
    cache: str,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    query = await remote_rpc_call(
        host,
        port,
        token,
        rpc_id=11,
        method="tools/call",
        params={
            "name": "query_ast_node",
            "arguments": {"path": path, "cache": cache},
        },
        timeout_s=timeout_s,
    )
    scan = await remote_rpc_call(
        host,
        port,
        token,
        rpc_id=12,
        method="tools/call",
        params={
            "name": "run_sast_scan",
            "arguments": {"path": path, "cache": cache},
        },
        timeout_s=timeout_s,
    )
    denied = await remote_rpc_call(
        host,
        port,
        token,
        rpc_id=13,
        method="tools/call",
        params={
            "name": "execute_ast_surgery",
            "arguments": {"path": path},
        },
        timeout_s=timeout_s,
    )
    q_struct = _structured(query)
    s_struct = _structured(scan)
    denied_code = ((denied.get("response") or {}).get("error") or {}).get("code")
    ok = (
        bool(q_struct and q_struct.get("ok") and int(q_struct.get("node_count") or 0) > 0)
        and bool(s_struct and s_struct.get("ok"))
        and denied_code == -32003
    )
    return {
        "ok": ok,
        "query_ast_node": query,
        "run_sast_scan": scan,
        "mutating_denied": denied,
        "query_structured": q_struct,
        "scan_structured": s_struct,
    }


def _check_cursor_config(root: Path) -> dict[str, Any]:
    doc = root / "docs" / "project-files" / "05-autonomy-ops" / "cursor-remote-mcp.md"
    bridge = root / "scripts" / "cursor_remote_mcp.py"
    example = root / "docs" / "project-files" / "05-autonomy-ops" / "cursor-mcp.json.example"
    soak = root / "scripts" / "soak_runtime.sh"
    client = root / "scripts" / "agent_remote_mcp_client.py"
    checks = {
        "doc_exists": doc.is_file(),
        "bridge_exists": bridge.is_file(),
        "example_exists": example.is_file(),
        "remote_client_exists": client.is_file(),
        "soak_attaches_listen": False,
    }
    if doc.is_file():
        text = doc.read_text(encoding="utf-8")
        checks["mentions_token"] = "Bearer" in text or "SYMBOTREE_RPC_TOKEN" in text
        checks["mentions_allowlist"] = "allow" in text.lower() and "autonomy" in text.lower()
        checks["mentions_query_ast"] = "query_ast_node" in text
    else:
        checks["mentions_token"] = False
        checks["mentions_allowlist"] = False
        checks["mentions_query_ast"] = False
    if example.is_file():
        ex = example.read_text(encoding="utf-8")
        checks["example_has_mcp_servers"] = "mcpServers" in ex
        checks["example_has_bridge"] = "cursor_remote_mcp" in ex
    else:
        checks["example_has_mcp_servers"] = False
        checks["example_has_bridge"] = False
    if soak.is_file():
        sh = soak.read_text(encoding="utf-8")
        checks["soak_attaches_listen"] = "--listen" in sh and "allow-tools" in sh
    missing = [name for name, ok in checks.items() if not ok]
    return {
        "ok": not missing,
        "checks": checks,
        "missing": missing,
        "doc": str(doc),
        "bridge": str(bridge),
        "example": str(example),
    }


async def dispatch_cursor_config(
    root: Path, *, timeout_s: float = 30.0
) -> dict[str, Any]:
    del timeout_s
    return await asyncio.to_thread(_check_cursor_config, root)


async def verify_remote_mcp(
    root: Path,
    *,
    timeout_s: float = 240.0,
) -> dict[str, Any]:
    """Fan AUTONOMY-1502 remote MCP contract checks against a live gateway."""
    binary = locate_symbotreed_binary(root)
    if binary is None and shutil.which("cargo") is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotreed binary nor cargo is available",
            "chunk_count": len(REMOTE_MCP_CHUNKS),
        }

    cursor_task = asyncio.create_task(dispatch_cursor_config(root))

    tmp = tempfile.TemporaryDirectory(prefix="symbotree-remote-mcp-")
    try:
        tmp_path = Path(tmp.name)
        socket_path = str(tmp_path / "symbotree.sock")
        token_file = str(tmp_path / "symbotree.token")
        cache_path = str(tmp_path / "cache.db")
        token = "autonomy-1502-orchestrator-token"
        listen = _free_listen()
        host, port_s = listen.split(":", 1)
        port = int(port_s)

        cmd = _daemon_command(
            binary,
            socket_path=socket_path,
            listen=listen,
            token=token,
            token_file=token_file,
        )
        if cmd is None:
            cursor_r = await cursor_task
            return {
                "ok": False,
                "skipped": True,
                "reason": "neither a built symbotreed binary nor cargo is available",
                "chunks": {"cursor_config": cursor_r},
                "chunk_count": len(REMOTE_MCP_CHUNKS),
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
            ready = await wait_for_remote(host, port, timeout_s=min(60.0, timeout_s))
            if not ready:
                stderr = b""
                try:
                    stderr = await asyncio.wait_for(proc.stderr.read(), timeout=1.0)  # type: ignore[union-attr]
                except (OSError, TimeoutError, asyncio.IncompleteReadError):
                    stderr = b""
                cursor_r = await cursor_task
                return {
                    "ok": False,
                    "skipped": False,
                    "reason": "remote gateway failed to become ready",
                    "stderr": stderr.decode("utf-8", "replace")[-4000:],
                    "chunks": {"cursor_config": cursor_r},
                    "chunk_count": len(REMOTE_MCP_CHUNKS),
                }

            auth_task = asyncio.create_task(
                dispatch_auth_failure(host, port, timeout_s=timeout_s)
            )
            tools_task = asyncio.create_task(
                dispatch_tools_list(host, port, token, timeout_s=timeout_s)
            )
            query_task = asyncio.create_task(
                dispatch_remote_query_scan(
                    host,
                    port,
                    token,
                    path=str(root / QUERY_FIXTURE),
                    cache=cache_path,
                    timeout_s=timeout_s,
                )
            )
            auth_r, tools_r, query_r, cursor_r = await asyncio.gather(
                auth_task, tools_task, query_task, cursor_task
            )
            chunks = {
                "auth_failure": auth_r,
                "tools_list": tools_r,
                "remote_query_scan": query_r,
                "cursor_config": cursor_r,
            }
            ok = all(bool(chunks[name].get("ok")) for name in REMOTE_MCP_CHUNKS)
            return {
                "ok": ok,
                "skipped": False,
                "chunk_count": len(REMOTE_MCP_CHUNKS),
                "chunks": chunks,
                "listen": listen,
                "allowlist": "autonomy",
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
