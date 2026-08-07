#!/usr/bin/env python3
"""Cursor stdio MCP bridge to the AUTONOMY-1502 remote HTTP(S) gateway.

Cursor speaks MCP over stdio; soak / Cloud Run deployments expose CLI-1102
tools over authenticated HTTP JSON-RPC (`symbotreed --listen`). This bridge
adapts stdio MCP (`initialize`, `tools/list`, `tools/call`, `ping`) onto the
remote gateway while forwarding the Bearer token.

CLOUD-1605: HTTPS/TLS to Cloud Run, distinguish 401 (bad/missing token — no
retry) from cold-start retries/timeouts (scale-to-zero 502/503/504 + connect
errors).

CTXPACK-1804: scope `pack_context` to this bridge's own session, so a gateway
serving several clients never tells one to cite a static schema prefix it was
not sent. (`pack_context` is allowlisted on the private `autonomy` preset only;
it is deliberately absent from the public Cloud Run `autonomy-edge` set.)

CLOUD-1609: when `SYMBOTREE_WORKSPACE_SESSION` is set, multiplex
`workspace.fs.{stat,read,write,list}` so the remote PathResolver sees agent
`/workspace` bytes and plane-initiated `.symbotree/**` writes drain back here.
Stamps stay honest (`fs_identity=session`); never pretend-local on plane_split.

CTXPACK-2001: despite the `cursor_` filename (kept because `.cursor/mcp.json`
and four shipped docs reference it), this is a **generic stdio MCP server usable
by any spec-compliant client** — Cursor CLI, Gemini CLI, Claude Code CLI or your
own; see `docs/project-files/08-ctxpack/CTXPACK-2001-multi-client-mcp.md` for
each client's config shape.

Usage (see docs/project-files/05-autonomy-ops/cursor-remote-mcp.md and
docs/project-files/06-cloud-hosted/CLOUD-1605-cursor-https-pack.md):

  export SYMBOTREE_RPC_TOKEN=...
  python3 scripts/cursor_remote_mcp.py --url http://127.0.0.1:8741
  python3 scripts/cursor_remote_mcp.py --url https://<cloud-run-url>

  # CLOUD-1609 session FS-RPC (remote plane + live agent bytes):
  export SYMBOTREE_WORKSPACE_SESSION=agent-$(uuidgen)
  python3 scripts/cursor_remote_mcp.py --url http://127.0.0.1:8741

Cursor mcp.json snippet (private plane / Cloud Run + CLOUD-1609 session):

  {
    "mcpServers": {
      "symbotree-private-plane": {
        "command": "python3",
        "args": [
          "/path/to/symbotree/scripts/cursor_remote_mcp.py",
          "--url", "${env:SYMBOTREE_PRIVATE_PLANE_URL}"
        ],
        "env": {
          "SYMBOTREE_RPC_TOKEN": "${env:SYMBOTREE_RPC_TOKEN}",
          "SYMBOTREE_WORKSPACE_SESSION": "${env:SYMBOTREE_WORKSPACE_SESSION}",
          "SYMBOTREE_AGENT_WORKSPACE": "${workspaceFolder}"
        }
      }
    }
  }
"""

from __future__ import annotations

import argparse
import asyncio
import base64
import json
import os
import ssl
import sys
import time
import uuid
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

# Transient statuses typical of Cloud Run scale-to-zero cold starts.
COLD_START_HTTP_STATUSES = frozenset({502, 503, 504})

#: Prefix of the per-bridge `pack_context` session scope (CTXPACK-1804).
SESSION_ID_PREFIX = "cursor-remote"

# Default cold-start retry envelope (ADR D4: multi-second first call).
DEFAULT_CONNECT_TIMEOUT_S = 15.0
DEFAULT_READ_TIMEOUT_S = 60.0
DEFAULT_MAX_RETRIES = 4
DEFAULT_RETRY_BACKOFF_S = 1.5

#: Align with daemon response budget (~8000 tokens × 4 bytes).
DEFAULT_FS_BYTE_BUDGET = 32_000

#: Plane-initiated write allowlist (must match daemon workspace_fs.rs).
WRITE_ALLOW_PREFIXES = (".symbotree/", "artifacts/")
WRITE_DENY_PREFIXES = ("crates/", "agents/", ".git/")
READ_DENY_PREFIXES = (".git/", "target/")


class AuthError(Exception):
    """HTTP 401 — bad or missing bearer; do not retry."""

    def __init__(self, status: int = 401, body: bytes = b"") -> None:
        super().__init__("unauthorized")
        self.status = status
        self.body = body


class TransientRemoteError(Exception):
    """Cold-start / connectivity failure eligible for retry."""

    def __init__(self, message: str, *, status: int | None = None) -> None:
        super().__init__(message)
        self.status = status


def is_cold_start_status(status: int) -> bool:
    return status in COLD_START_HTTP_STATUSES


def classify_http_status(status: int) -> str:
    """Return 'auth', 'cold_start', or 'ok_or_other' for a response status."""
    if status == 401:
        return "auth"
    if is_cold_start_status(status):
        return "cold_start"
    return "ok_or_other"


def workspace_session_id() -> str | None:
    raw = (os.environ.get("SYMBOTREE_WORKSPACE_SESSION") or "").strip()
    return raw or None


def agent_workspace_root() -> Path:
    for key in ("SYMBOTREE_AGENT_WORKSPACE", "SYMBOTREE_WORKSPACE"):
        raw = (os.environ.get(key) or "").strip()
        if raw:
            return Path(raw)
    return Path.cwd()


def _norm_rel(path: str, *, root: Path | None = None) -> str:
    root = root or agent_workspace_root()
    p = Path(path)
    if p.is_absolute():
        try:
            p = p.relative_to(root)
        except ValueError as exc:
            raise ValueError(f"path escapes workspace: {path}") from exc
    parts: list[str] = []
    for part in p.parts:
        if part in ("", "."):
            continue
        if part == "..":
            if not parts:
                raise ValueError(f"path escapes workspace via ..: {path}")
            parts.pop()
            continue
        parts.append(part)
    if not parts:
        raise ValueError("path resolves to workspace root")
    return "/".join(parts)


def _starts_with_prefix(path: str, prefix: str) -> bool:
    bare = prefix.rstrip("/")
    return path == bare or path.startswith(prefix)


def write_allowed(path: str) -> bool:
    for deny in WRITE_DENY_PREFIXES:
        if _starts_with_prefix(path, deny):
            return False
    return any(_starts_with_prefix(path, p) for p in WRITE_ALLOW_PREFIXES)


def read_allowed(path: str) -> bool:
    return not any(_starts_with_prefix(path, p) for p in READ_DENY_PREFIXES)


def extract_tool_paths(tool_name: str, arguments: dict[str, Any]) -> list[str]:
    """Collect repo-relative paths a tool is likely to open."""
    found: list[str] = []
    for key in ("path", "queue", "binary", "sandbox_dir", "artifact_dir", "status"):
        val = arguments.get(key)
        if isinstance(val, str) and val.strip():
            found.append(val.strip())
    paths = arguments.get("paths")
    if isinstance(paths, list):
        for p in paths:
            if isinstance(p, str) and p.strip():
                found.append(p.strip())
    sources = arguments.get("sources")
    if isinstance(sources, list):
        for p in sources:
            if isinstance(p, str) and p.strip():
                found.append(p.strip())
    root = arguments.get("root")
    if isinstance(root, str) and root.strip() and root.strip() not in (".", "./"):
        # Do not stage whole trees; only explicit file keys above.
        pass
    # Default heal-queue path when ingest/list omit `queue`.
    if tool_name in ("ingest_heal_queue", "list_heal_queue", "run_closed_loop") and not any(
        p.replace("\\", "/").endswith("heal-queue.json") for p in found
    ):
        found.append(".symbotree/heal-queue.json")
    # Dedup preserving order.
    out: list[str] = []
    seen: set[str] = set()
    for p in found:
        if p not in seen:
            seen.add(p)
            out.append(p)
    return out


def local_fs_stat(rel: str) -> dict[str, Any]:
    root = agent_workspace_root()
    abs_path = root / rel
    if not abs_path.exists():
        return {
            "path": rel,
            "exists": False,
            "is_dir": False,
            "size": 0,
        }
    is_dir = abs_path.is_dir()
    size = 0 if is_dir else abs_path.stat().st_size
    return {
        "path": rel,
        "exists": True,
        "is_dir": is_dir,
        "size": size,
        "mtime_ms": int(abs_path.stat().st_mtime * 1000),
    }


def local_fs_read(rel: str, *, budget: int = DEFAULT_FS_BYTE_BUDGET) -> bytes:
    root = agent_workspace_root()
    abs_path = root / rel
    data = abs_path.read_bytes()
    if len(data) > budget:
        raise ValueError(f"file exceeds byte budget {budget}: {rel}")
    return data


def local_fs_write(rel: str, data: bytes) -> None:
    if not write_allowed(rel):
        raise ValueError(f"write denied by allowlist: {rel}")
    root = agent_workspace_root()
    abs_path = root / rel
    abs_path.parent.mkdir(parents=True, exist_ok=True)
    abs_path.write_bytes(data)


def local_fs_list(prefix: str) -> list[dict[str, Any]]:
    if prefix.strip() in ("", ".", "/", "*"):
        raise ValueError("refusing whole-tree list")
    root = agent_workspace_root()
    abs_path = root / prefix
    if not abs_path.is_dir():
        return []
    entries: list[dict[str, Any]] = []
    for child in sorted(abs_path.iterdir()):
        entries.append(
            {
                "name": child.name,
                "path": f"{prefix.rstrip('/')}/{child.name}",
                "is_dir": child.is_dir(),
                "size": 0 if child.is_dir() else child.stat().st_size,
            }
        )
        if len(entries) >= 256:
            break
    return entries


async def stage_paths_for_session(
    base: str,
    token: str,
    session: str,
    paths: list[str],
    *,
    rpc_kwargs: dict[str, Any],
) -> None:
    """Push agent bytes into the daemon session mirror before tools/call."""
    rpc_id = 9000
    for raw in paths:
        try:
            rel = _norm_rel(raw)
        except ValueError:
            continue
        if not read_allowed(rel):
            continue
        st = local_fs_stat(rel)
        rpc_id += 1
        if not st["exists"]:
            continue
        if st["is_dir"]:
            try:
                entries = local_fs_list(rel)
            except ValueError:
                continue
            await remote_rpc(
                base,
                token,
                "workspace.fs.list",
                {
                    "session_id": session,
                    "prefix": rel,
                    "entries": entries,
                },
                rpc_id,
                **rpc_kwargs,
            )
            continue
        if st["size"] > DEFAULT_FS_BYTE_BUDGET:
            continue
        try:
            data = local_fs_read(rel)
        except (OSError, ValueError):
            continue
        await remote_rpc(
            base,
            token,
            "workspace.fs.read",
            {
                "session_id": session,
                "path": rel,
                "content_b64": base64.b64encode(data).decode("ascii"),
            },
            rpc_id,
            **rpc_kwargs,
        )


async def drain_session_writes(
    base: str,
    token: str,
    session: str,
    *,
    rpc_kwargs: dict[str, Any],
) -> list[str]:
    """Pull plane-initiated pending writes and apply under the allowlist."""
    remote = await remote_rpc(
        base,
        token,
        "workspace.fs.write",
        {"session_id": session, "drain": True},
        9100,
        **rpc_kwargs,
    )
    result = remote.get("result") if isinstance(remote, dict) else None
    if not isinstance(result, dict):
        return []
    applied: list[str] = []
    for item in result.get("writes") or []:
        if not isinstance(item, dict):
            continue
        path = item.get("path")
        b64 = item.get("content_b64")
        if not isinstance(path, str) or not isinstance(b64, str):
            continue
        try:
            rel = _norm_rel(path)
            if not write_allowed(rel):
                continue
            local_fs_write(rel, base64.b64decode(b64))
            applied.append(rel)
        except (OSError, ValueError):
            continue
    return applied


async def tools_call_with_workspace_session(
    base: str,
    token: str,
    params: dict[str, Any],
    rpc_id: Any,
    session: str,
    *,
    rpc_kwargs: dict[str, Any],
) -> dict[str, Any]:
    tool_name = str(params.get("name") or "")
    arguments = params.get("arguments") if isinstance(params.get("arguments"), dict) else {}
    paths = extract_tool_paths(tool_name, arguments)
    await stage_paths_for_session(base, token, session, paths, rpc_kwargs=rpc_kwargs)
    remote = await remote_rpc(base, token, "tools/call", params, rpc_id, **rpc_kwargs)
    applied = await drain_session_writes(base, token, session, rpc_kwargs=rpc_kwargs)
    if applied and isinstance(remote, dict):
        # Annotate structured content when present (best-effort; non-fatal).
        sc = None
        result = remote.get("result")
        if isinstance(result, dict):
            sc = result.get("structuredContent")
            if isinstance(sc, dict):
                sc = {**sc, "workspace_fs_applied_writes": applied}
                result = {**result, "structuredContent": sc}
                remote = {**remote, "result": result}
    return remote


def _ssl_context_for(url: str, *, insecure: bool = False) -> ssl.SSLContext | None:
    parsed = urlparse(url)
    if parsed.scheme != "https":
        return None
    ctx = ssl.create_default_context()
    if insecure:
        ctx.check_hostname = False
        ctx.verify_mode = ssl.CERT_NONE
    return ctx


def _host_header(parsed: Any) -> str:
    host = parsed.hostname or "127.0.0.1"
    default_port = 443 if parsed.scheme == "https" else 80
    if parsed.port and parsed.port != default_port:
        return f"{host}:{parsed.port}"
    return host


async def _http_once(
    base: str,
    method: str,
    path: str,
    *,
    token: str,
    body: bytes | None = None,
    connect_timeout_s: float = DEFAULT_CONNECT_TIMEOUT_S,
    read_timeout_s: float = DEFAULT_READ_TIMEOUT_S,
    insecure_tls: bool = False,
) -> tuple[int, bytes]:
    parsed = urlparse(base)
    host = parsed.hostname or "127.0.0.1"
    use_tls = parsed.scheme == "https"
    port = parsed.port or (443 if use_tls else 80)
    ssl_ctx = _ssl_context_for(base, insecure=insecure_tls)

    try:
        open_kwargs: dict[str, Any] = {}
        if ssl_ctx is not None:
            open_kwargs["ssl"] = ssl_ctx
            open_kwargs["server_hostname"] = host
        reader, writer = await asyncio.wait_for(
            asyncio.open_connection(host, port, **open_kwargs),
            timeout=connect_timeout_s,
        )
    except (TimeoutError, asyncio.TimeoutError, OSError, ssl.SSLError) as exc:
        raise TransientRemoteError(f"connect failed: {exc}") from exc

    try:
        headers = [
            f"{method} {path} HTTP/1.1",
            f"Host: {_host_header(parsed)}",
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
        try:
            header_bytes = await asyncio.wait_for(
                reader.readuntil(b"\r\n\r\n"), timeout=read_timeout_s
            )
        except (TimeoutError, asyncio.TimeoutError, asyncio.IncompleteReadError) as exc:
            raise TransientRemoteError(f"read headers failed: {exc}") from exc
        header_text = header_bytes.decode("iso-8859-1", "replace")
        status = int(header_text.split(" ", 2)[1])
        content_length = 0
        for line in header_text.split("\r\n")[1:]:
            if line.lower().startswith("content-length:"):
                content_length = int(line.split(":", 1)[1].strip() or "0")
        body_bytes = b""
        if content_length > 0:
            try:
                body_bytes = await asyncio.wait_for(
                    reader.readexactly(content_length), timeout=read_timeout_s
                )
            except (TimeoutError, asyncio.TimeoutError, asyncio.IncompleteReadError) as exc:
                raise TransientRemoteError(f"read body failed: {exc}") from exc
        kind = classify_http_status(status)
        if kind == "auth":
            raise AuthError(status=status, body=body_bytes)
        if kind == "cold_start":
            raise TransientRemoteError(
                f"cold-start HTTP {status}", status=status
            )
        return status, body_bytes
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except (OSError, RuntimeError):
            pass


async def _http(
    base: str,
    method: str,
    path: str,
    *,
    token: str,
    body: bytes | None = None,
    connect_timeout_s: float = DEFAULT_CONNECT_TIMEOUT_S,
    read_timeout_s: float = DEFAULT_READ_TIMEOUT_S,
    max_retries: int = DEFAULT_MAX_RETRIES,
    retry_backoff_s: float = DEFAULT_RETRY_BACKOFF_S,
    insecure_tls: bool = False,
) -> tuple[int, bytes]:
    """HTTP(S) request with cold-start retries; never retries HTTP 401."""
    attempts = max(1, max_retries + 1)
    last_exc: BaseException | None = None
    for attempt in range(attempts):
        try:
            return await _http_once(
                base,
                method,
                path,
                token=token,
                body=body,
                connect_timeout_s=connect_timeout_s,
                read_timeout_s=read_timeout_s,
                insecure_tls=insecure_tls,
            )
        except AuthError:
            raise
        except TransientRemoteError as exc:
            last_exc = exc
            if attempt + 1 >= attempts:
                break
            delay = retry_backoff_s * (2**attempt)
            await asyncio.sleep(delay)
    assert last_exc is not None
    raise last_exc


async def remote_rpc(
    base: str,
    token: str,
    method: str,
    params: dict[str, Any] | None,
    rpc_id: Any,
    *,
    connect_timeout_s: float = DEFAULT_CONNECT_TIMEOUT_S,
    read_timeout_s: float = DEFAULT_READ_TIMEOUT_S,
    max_retries: int = DEFAULT_MAX_RETRIES,
    retry_backoff_s: float = DEFAULT_RETRY_BACKOFF_S,
    insecure_tls: bool = False,
) -> dict[str, Any]:
    payload = {
        "jsonrpc": "2.0",
        "id": rpc_id if rpc_id is not None else 1,
        "method": method,
        "params": params or {},
    }
    try:
        _status, body = await _http(
            base,
            "POST",
            "/rpc",
            token=token,
            body=json.dumps(payload).encode("utf-8"),
            connect_timeout_s=connect_timeout_s,
            read_timeout_s=read_timeout_s,
            max_retries=max_retries,
            retry_backoff_s=retry_backoff_s,
            insecure_tls=insecure_tls,
        )
    except AuthError:
        return {
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {"code": -32001, "message": "unauthorized"},
        }
    except TransientRemoteError as exc:
        return {
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {
                "code": -32002,
                "message": f"remote unavailable (cold-start/timeout): {exc}",
            },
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


def default_session_id() -> str:
    """A fresh `pack_context` session scope for this bridge process.

    `pack_context` sends the ~1.9k-token static schema prefix once per
    `session_id` and only references it (`schema_ref`) afterwards. A gateway
    handles one stateless request per call and so cannot tell its clients
    apart, falling back to one shared default scope — under which the second
    client is told to cite a schema it never received. An MCP host starts one
    bridge process per server per session, so this is where the identity is.
    """
    return f"{SESSION_ID_PREFIX}-{uuid.uuid4().hex[:12]}"


def scope_pack_session(
    method: str, params: dict[str, Any], session_id: str
) -> dict[str, Any]:
    """Default `pack_context`'s `session_id` to this bridge's own scope.

    A caller-supplied `session_id` always wins, and every other tool is passed
    through untouched.
    """
    if method in ("tools/call", "mcp/tools/call"):
        if (params.get("name") or "") != "pack_context":
            return params
        arguments = params.get("arguments")
        arguments = arguments if isinstance(arguments, dict) else {}
        if str(arguments.get("session_id") or "").strip():
            return params
        return {**params, "arguments": {**arguments, "session_id": session_id}}
    if method in ("pack_context", "mcp/pack_context"):
        if str(params.get("session_id") or "").strip():
            return params
        return {**params, "session_id": session_id}
    return params


async def handle_line(
    base: str,
    token: str,
    line: str,
    *,
    session_id: str,
    connect_timeout_s: float = DEFAULT_CONNECT_TIMEOUT_S,
    read_timeout_s: float = DEFAULT_READ_TIMEOUT_S,
    max_retries: int = DEFAULT_MAX_RETRIES,
    retry_backoff_s: float = DEFAULT_RETRY_BACKOFF_S,
    insecure_tls: bool = False,
) -> None:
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

    rpc_kwargs = {
        "connect_timeout_s": connect_timeout_s,
        "read_timeout_s": read_timeout_s,
        "max_retries": max_retries,
        "retry_backoff_s": retry_backoff_s,
        "insecure_tls": insecure_tls,
    }

    if method in ("initialize", "mcp/initialize"):
        remote = await remote_rpc(base, token, "initialize", params, rpc_id, **rpc_kwargs)
        _write(remote)
        return

    if method == "notifications/cancelled":
        # A notification: the spec forbids a response, and a client that
        # validates strictly rejects one.
        return

    if method == "ping":
        # CTXPACK-2001: MCP `ping` MUST return an *empty* result. `{"ok": true}`
        # was tolerated by Cursor but rejected by Gemini CLI, which validates
        # every reply against the schema.
        _write({"jsonrpc": "2.0", "id": rpc_id, "result": {}})
        return

    if method in ("tools/list", "mcp/tools/list"):
        remote = await remote_rpc(base, token, "tools/list", params or {}, rpc_id, **rpc_kwargs)
        _write(remote)
        return

    if method in ("tools/call", "mcp/tools/call"):
        scoped = scope_pack_session(method, params or {}, session_id)
        ws = workspace_session_id()
        if ws:
            remote = await tools_call_with_workspace_session(
                base, token, scoped, rpc_id, ws, rpc_kwargs=rpc_kwargs
            )
        else:
            remote = await remote_rpc(base, token, "tools/call", scoped, rpc_id, **rpc_kwargs)
        _write(remote)
        return

    # Pass through other methods to the remote gateway (incl. workspace.fs.*).
    scoped = scope_pack_session(method, params or {}, session_id)
    remote = await remote_rpc(base, token, method, scoped, rpc_id, **rpc_kwargs)
    _write(remote)


async def amain(
    base: str,
    token: str,
    *,
    session_id: str | None = None,
    connect_timeout_s: float = DEFAULT_CONNECT_TIMEOUT_S,
    read_timeout_s: float = DEFAULT_READ_TIMEOUT_S,
    max_retries: int = DEFAULT_MAX_RETRIES,
    retry_backoff_s: float = DEFAULT_RETRY_BACKOFF_S,
    insecure_tls: bool = False,
) -> int:
    scope = session_id or default_session_id()
    loop = asyncio.get_running_loop()
    while True:
        line = await loop.run_in_executor(None, sys.stdin.readline)
        if line == "":
            return 0
        await handle_line(
            base,
            token,
            line,
            session_id=scope,
            connect_timeout_s=connect_timeout_s,
            read_timeout_s=read_timeout_s,
            max_retries=max_retries,
            retry_backoff_s=retry_backoff_s,
            insecure_tls=insecure_tls,
        )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", "http://127.0.0.1:8741"),
        help="Remote gateway base URL (HTTP soak or HTTPS Cloud Run)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN)",
    )
    parser.add_argument(
        "--connect-timeout",
        type=float,
        default=float(
            os.environ.get("SYMBOTREE_MCP_CONNECT_TIMEOUT_S", DEFAULT_CONNECT_TIMEOUT_S)
        ),
        help="TCP/TLS connect timeout seconds (cold-start sensitive)",
    )
    parser.add_argument(
        "--read-timeout",
        type=float,
        default=float(os.environ.get("SYMBOTREE_MCP_READ_TIMEOUT_S", DEFAULT_READ_TIMEOUT_S)),
        help="Per-request read timeout seconds",
    )
    parser.add_argument(
        "--max-retries",
        type=int,
        default=int(os.environ.get("SYMBOTREE_MCP_MAX_RETRIES", DEFAULT_MAX_RETRIES)),
        help="Retries for cold-start / transient errors (never retries 401)",
    )
    parser.add_argument(
        "--retry-backoff",
        type=float,
        default=float(
            os.environ.get("SYMBOTREE_MCP_RETRY_BACKOFF_S", DEFAULT_RETRY_BACKOFF_S)
        ),
        help="Base backoff seconds (doubles each attempt)",
    )
    parser.add_argument(
        "--insecure-tls",
        action="store_true",
        default=os.environ.get("SYMBOTREE_MCP_INSECURE_TLS", "").lower()
        in ("1", "true", "yes"),
        help="Disable TLS cert verification (local mock smoke only)",
    )
    parser.add_argument(
        "--session-id",
        default=os.environ.get("SYMBOTREE_PACK_SESSION_ID", "").strip() or None,
        help="pack_context session scope for this bridge (default: one per process)",
    )
    args = parser.parse_args(argv)
    if not args.token:
        print("SYMBOTREE_RPC_TOKEN / --token is required", file=sys.stderr)
        return 2
    scheme = urlparse(args.url).scheme.lower()
    if scheme not in ("http", "https"):
        print(f"unsupported URL scheme: {scheme!r} (need http or https)", file=sys.stderr)
        return 2
    # Touch time for cold-start diagnostics without logging secrets.
    _ = time.monotonic()
    return asyncio.run(
        amain(
            args.url.rstrip("/"),
            args.token,
            session_id=args.session_id,
            connect_timeout_s=args.connect_timeout,
            read_timeout_s=args.read_timeout,
            max_retries=args.max_retries,
            retry_backoff_s=args.retry_backoff,
            insecure_tls=args.insecure_tls,
        )
    )


if __name__ == "__main__":
    raise SystemExit(main())
