#!/usr/bin/env python3
"""Cursor stdio MCP bridge to the *local workspace* `symbotreed` (CTXPACK-1802).

Cursor speaks MCP over stdio; `symbotreed` (CLI-1102) speaks JSON-RPC over an
authenticated UNIX domain socket. This bridge is the local, tunnel-free
counterpart of `scripts/cursor_remote_mcp.py` (AUTONOMY-1502 / SELFOPT-1701):
it adapts stdio MCP onto the workspace daemon socket and, when that socket is
not live, starts the *existing* `symbotreed` binary against the workspace. No
new server, no gateway, no HTTPS tunnel, no Cloud Run call.

Default-on wiring lives in `.cursor/mcp.json`; the agent rules that make the
model prefer `pack_context` over raw file reads live in
`.cursor/rules/symbotree-pack-context.mdc`.

Secret hygiene: the bearer token is read from `SYMBOTREE_RPC_TOKEN` or a
0600 token file under the gitignored `.symbotree/` workspace directory (the
daemon generates it on first start). The token is never logged, echoed, or
written to stdout.

CTXPACK-1804: the bridge also scopes `pack_context` to its own session, so a
daemon shared by two clients never tells the second one to cite a static schema
prefix it was not sent.

Usage:

  python3 scripts/cursor_local_mcp.py --workspace /path/to/symbotree
  python3 scripts/cursor_local_mcp.py --socket .symbotree/mcp.sock --no-autostart
  python3 scripts/cursor_local_mcp.py --print-config   # .cursor/mcp.json snippet
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import shutil
import subprocess
import sys
import uuid
from pathlib import Path
from typing import Any

#: Workspace-local runtime directory (gitignored).
RUNTIME_DIR = ".symbotree"

#: Default UNIX socket / token file / daemon log, all under RUNTIME_DIR.
DEFAULT_SOCKET_NAME = "mcp.sock"
DEFAULT_TOKEN_NAME = "rpc-token"
DEFAULT_LOG_NAME = "symbotreed-local.log"

#: Readiness envelope for an autostarted daemon (cold parse of nothing; fast).
DEFAULT_STARTUP_TIMEOUT_S = 30.0
DEFAULT_REQUEST_TIMEOUT_S = 180.0

#: Prefix of the per-bridge `pack_context` session scope (CTXPACK-1804).
SESSION_ID_PREFIX = "cursor-local"


class BridgeError(Exception):
    """Local bridge could not reach (or start) the workspace daemon."""


def workspace_root(explicit: str | None) -> Path:
    if explicit:
        return Path(explicit).expanduser().resolve()
    env = os.environ.get("SYMBOTREE_WORKSPACE", "").strip()
    if env:
        return Path(env).expanduser().resolve()
    return Path(__file__).resolve().parents[1]


def locate_symbotreed(root: Path) -> list[str] | None:
    """Prefer a built binary, fall back to `cargo run` in the workspace."""
    for candidate in (
        root / "target" / "release" / "symbotreed",
        root / "target" / "debug" / "symbotreed",
    ):
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return [str(candidate)]
    found = shutil.which("symbotreed")
    if found:
        return [found]
    if shutil.which("cargo"):
        return [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-daemon",
            "--bin",
            "symbotreed",
            "--",
        ]
    return None


async def http_over_uds(
    socket_path: str,
    method: str,
    path: str,
    *,
    token: str,
    body: bytes | None = None,
    timeout_s: float = DEFAULT_REQUEST_TIMEOUT_S,
) -> tuple[int, bytes]:
    """Minimal HTTP/1.1 request against the daemon's UNIX socket."""
    try:
        reader, writer = await asyncio.wait_for(
            asyncio.open_unix_connection(socket_path), timeout=timeout_s
        )
    except (OSError, TimeoutError, asyncio.TimeoutError) as exc:
        raise BridgeError(f"connect {socket_path}: {exc}") from exc
    try:
        headers = [
            f"{method} {path} HTTP/1.1",
            "Host: localhost",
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
        header_bytes = await asyncio.wait_for(
            reader.readuntil(b"\r\n\r\n"), timeout=timeout_s
        )
        header_text = header_bytes.decode("iso-8859-1", "replace")
        status = int(header_text.split(" ", 2)[1])
        content_length = 0
        for line in header_text.split("\r\n")[1:]:
            if line.lower().startswith("content-length:"):
                content_length = int(line.split(":", 1)[1].strip() or "0")
        payload = b""
        if content_length > 0:
            payload = await asyncio.wait_for(
                reader.readexactly(content_length), timeout=timeout_s
            )
        return status, payload
    except (OSError, asyncio.IncompleteReadError, TimeoutError, asyncio.TimeoutError) as exc:
        raise BridgeError(f"rpc over {socket_path}: {exc}") from exc
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except (OSError, RuntimeError):
            pass


async def local_rpc(
    socket_path: str,
    token: str,
    method: str,
    params: dict[str, Any] | None,
    rpc_id: Any,
    *,
    timeout_s: float = DEFAULT_REQUEST_TIMEOUT_S,
) -> dict[str, Any]:
    payload = {
        "jsonrpc": "2.0",
        "id": rpc_id if rpc_id is not None else 1,
        "method": method,
        "params": params or {},
    }
    try:
        status, body = await http_over_uds(
            socket_path,
            "POST",
            "/rpc",
            token=token,
            body=json.dumps(payload).encode("utf-8"),
            timeout_s=timeout_s,
        )
    except BridgeError as exc:
        return {
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {"code": -32002, "message": f"local daemon unavailable: {exc}"},
        }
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
            "error": {"code": -32603, "message": f"bad daemon body: {exc}"},
        }


async def daemon_alive(socket_path: str, token: str, *, timeout_s: float = 2.0) -> bool:
    if not Path(socket_path).exists():
        return False
    reply = await local_rpc(socket_path, token, "ping", {}, 0, timeout_s=timeout_s)
    return "error" not in reply or reply.get("error") is None


def read_token(token_file: Path) -> str:
    env_token = os.environ.get("SYMBOTREE_RPC_TOKEN", "").strip()
    if env_token:
        return env_token
    if token_file.is_file():
        return token_file.read_text(encoding="utf-8").strip()
    return ""


async def ensure_daemon(
    root: Path,
    socket_path: Path,
    token_file: Path,
    *,
    autostart: bool,
    startup_timeout_s: float,
) -> tuple[str, subprocess.Popen[bytes] | None]:
    """Return a usable bearer token, starting `symbotreed` when needed."""
    token = read_token(token_file)
    if token and await daemon_alive(str(socket_path), token):
        return token, None
    if not autostart:
        raise BridgeError(
            f"no live symbotreed on {socket_path} (autostart disabled); "
            f"start it with: symbotreed --socket {socket_path} "
            f"--token-file {token_file}"
        )

    command = locate_symbotreed(root)
    if command is None:
        raise BridgeError(
            "symbotreed binary not found: build it with "
            "`cargo build -p symbotree-daemon --bin symbotreed`"
        )
    socket_path.parent.mkdir(parents=True, exist_ok=True)
    if socket_path.exists():
        socket_path.unlink()
    log_path = socket_path.parent / DEFAULT_LOG_NAME
    args = [*command, "--socket", str(socket_path), "--token-file", str(token_file)]
    env = dict(os.environ)
    # The daemon persists a generated token into --token-file; a stale env
    # token would silently win and desynchronize the bridge.
    env.pop("SYMBOTREE_RPC_TOKEN", None)
    with open(log_path, "ab") as log:
        proc = subprocess.Popen(  # noqa: S603 - fixed argv, workspace-local binary
            args,
            cwd=str(root),
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=log,
            env=env,
        )

    loop = asyncio.get_running_loop()
    deadline = loop.time() + startup_timeout_s
    while loop.time() < deadline:
        if proc.poll() is not None:
            raise BridgeError(
                f"symbotreed exited with code {proc.returncode}; see {log_path}"
            )
        token = read_token(token_file)
        if token and await daemon_alive(str(socket_path), token):
            return token, proc
        await asyncio.sleep(0.2)
    proc.terminate()
    raise BridgeError(f"symbotreed did not become ready in {startup_timeout_s:.0f}s")


def default_session_id() -> str:
    """A fresh `pack_context` session scope for this bridge process.

    `pack_context` sends the ~1.9k-token static schema prefix once per
    `session_id` and only references it (`schema_ref`) afterwards. The daemon
    speaks one short-lived HTTP request per call over the socket, so it cannot
    tell two clients apart and falls back to one shared default scope: with a
    long-lived daemon serving a second client, that client is told to cite a
    schema it never received. The client side is where the identity exists, and
    an MCP host starts one bridge process per server per session.
    """
    return f"{SESSION_ID_PREFIX}-{uuid.uuid4().hex[:12]}"


def scope_pack_session(
    method: str, params: dict[str, Any], session_id: str
) -> dict[str, Any]:
    """Default `pack_context`'s `session_id` to this bridge's own scope.

    A caller-supplied `session_id` always wins (a host that tracks its own chat
    ids should keep them), and every other tool is passed through untouched.
    """
    if method == "tools/call":
        if (params.get("name") or "") != "pack_context":
            return params
        arguments = params.get("arguments")
        arguments = arguments if isinstance(arguments, dict) else {}
        if str(arguments.get("session_id") or "").strip():
            return params
        return {**params, "arguments": {**arguments, "session_id": session_id}}
    if method == "pack_context":
        if str(params.get("session_id") or "").strip():
            return params
        return {**params, "session_id": session_id}
    return params


def write_message(msg: dict[str, Any]) -> None:
    sys.stdout.write(json.dumps(msg, separators=(",", ":")) + "\n")
    sys.stdout.flush()


async def handle_line(socket_path: str, token: str, line: str, session_id: str) -> None:
    line = line.strip()
    if not line:
        return
    try:
        req = json.loads(line)
    except json.JSONDecodeError:
        write_message(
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

    if rpc_id is None and method in ("notifications/initialized", "initialized"):
        return
    if method in ("ping", "notifications/cancelled"):
        write_message({"jsonrpc": "2.0", "id": rpc_id, "result": {"ok": True}})
        return

    canonical = {
        "mcp/initialize": "initialize",
        "mcp/tools/list": "tools/list",
        "mcp/tools/call": "tools/call",
    }.get(method, method)
    scoped = scope_pack_session(canonical, params or {}, session_id)
    write_message(await local_rpc(socket_path, token, canonical, scoped, rpc_id))


async def amain(socket_path: str, token: str, session_id: str) -> int:
    loop = asyncio.get_running_loop()
    while True:
        line = await loop.run_in_executor(None, sys.stdin.readline)
        if line == "":
            return 0
        await handle_line(socket_path, token, line, session_id)


def config_snippet(root: Path) -> str:
    """`.cursor/mcp.json` entry for the local workspace daemon (no secrets)."""
    return json.dumps(
        {
            "mcpServers": {
                "symbotree-local": {
                    "command": "python3",
                    "args": [
                        "${workspaceFolder}/scripts/cursor_local_mcp.py",
                        "--workspace",
                        "${workspaceFolder}",
                    ],
                }
            }
        },
        indent=2,
    )


async def run(args: argparse.Namespace) -> int:
    root = workspace_root(args.workspace)
    socket_path = (
        Path(args.socket).expanduser()
        if args.socket
        else root / RUNTIME_DIR / DEFAULT_SOCKET_NAME
    )
    token_file = (
        Path(args.token_file).expanduser()
        if args.token_file
        else root / RUNTIME_DIR / DEFAULT_TOKEN_NAME
    )
    started: subprocess.Popen[bytes] | None = None
    try:
        token, started = await ensure_daemon(
            root,
            socket_path,
            token_file,
            autostart=args.autostart,
            startup_timeout_s=args.startup_timeout,
        )
    except BridgeError as exc:
        print(f"symbotree-local bridge: {exc}", file=sys.stderr)
        return 2
    try:
        return await amain(
            str(socket_path), token, args.session_id or default_session_id()
        )
    finally:
        if started is not None and started.poll() is None:
            started.terminate()
            try:
                started.wait(timeout=5)
            except subprocess.TimeoutExpired:
                started.kill()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", default=None, help="Workspace root (default: repo root)")
    parser.add_argument("--socket", default=None, help="UNIX socket (default: .symbotree/mcp.sock)")
    parser.add_argument(
        "--token-file",
        default=None,
        help="0600 bearer token file (default: .symbotree/rpc-token)",
    )
    parser.add_argument(
        "--no-autostart",
        dest="autostart",
        action="store_false",
        default=True,
        help="Fail instead of starting the workspace symbotreed",
    )
    parser.add_argument(
        "--startup-timeout",
        type=float,
        default=DEFAULT_STARTUP_TIMEOUT_S,
        help="Seconds to wait for an autostarted daemon",
    )
    parser.add_argument(
        "--session-id",
        default=os.environ.get("SYMBOTREE_PACK_SESSION_ID", "").strip() or None,
        help="pack_context session scope for this bridge (default: one per process)",
    )
    parser.add_argument(
        "--print-config",
        action="store_true",
        help="Print the .cursor/mcp.json snippet and exit",
    )
    args = parser.parse_args(argv)
    if args.print_config:
        print(config_snippet(workspace_root(args.workspace)))
        return 0
    return asyncio.run(run(args))


if __name__ == "__main__":
    raise SystemExit(main())
