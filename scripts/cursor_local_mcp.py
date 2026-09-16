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

CTXPACK-2001: despite the `cursor_` filename (kept because `.cursor/mcp.json`,
both validation scripts, the orchestrator nodes and four shipped docs reference
it), this is a **generic stdio MCP server usable by any spec-compliant client** —
Cursor CLI, Gemini CLI, Claude Code CLI or your own. `--print-config` emits the
config shape each one expects; no client-side auth wiring is needed because the
bridge reads the 0600 workspace token itself.

Usage:

  python3 scripts/cursor_local_mcp.py --workspace /path/to/symbotree
  python3 scripts/cursor_local_mcp.py --socket .symbotree/mcp.sock --no-autostart
  python3 scripts/cursor_local_mcp.py --ensure-soak            # env start: UNIX soak, one daemon
  python3 scripts/cursor_local_mcp.py --print-config           # .cursor/mcp.json
  python3 scripts/cursor_local_mcp.py --print-config gemini    # ~/.gemini/settings.json
  python3 scripts/cursor_local_mcp.py --print-config claude    # .mcp.json ("type": "stdio")
  python3 scripts/cursor_local_mcp.py --print-config generic   # transport facts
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
    """Prefer a built binary, fall back to `cargo run` in the workspace.

    Search order (CLOUD-1608 Option A co-locate):
    1. `.symbotree/bin/symbotreed` — install target of `scripts/ensure_symbotreed.sh`
    2. `target/release` then `target/debug`
    3. `PATH` (`symbotreed`)
    4. `cargo run -p symbotree-daemon --bin symbotreed` when cargo exists
    """
    for candidate in (
        root / ".symbotree" / "bin" / "symbotreed",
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


#: Cloud Agent harbor for the workspace daemon bearer (never logged).
DEFAULT_CURSOR_ENV_BEARER = Path("/home/runner/work/_temp/cursor-env/mcp.bearer")


def cursor_env_token_files() -> list[Path]:
    """Extra token files the local soak may already be using.

    Cloud Agents often start `symbotreed` with `--token-file …/mcp.bearer`
    while `.symbotree/rpc-token` is empty. Probe those before declaring the
    soak down.
    """
    paths: list[Path] = []
    env_dir = os.environ.get("CURSOR_ENV_DIR", "").strip()
    if env_dir:
        paths.append(Path(env_dir).expanduser() / "mcp.bearer")
    if DEFAULT_CURSOR_ENV_BEARER not in paths:
        paths.append(DEFAULT_CURSOR_ENV_BEARER)
    return paths


def token_candidates(token_file: Path) -> list[str]:
    """Bearer values to try, first-wins, secrets never included in the list name."""
    seen: set[str] = set()
    out: list[str] = []

    def add(raw: str) -> None:
        token = raw.strip()
        if token and token not in seen:
            seen.add(token)
            out.append(token)

    add(os.environ.get("SYMBOTREE_RPC_TOKEN", ""))
    if token_file.is_file():
        add(token_file.read_text(encoding="utf-8"))
    for path in cursor_env_token_files():
        if path.is_file():
            add(path.read_text(encoding="utf-8"))
    return out


def read_token(token_file: Path) -> str:
    candidates = token_candidates(token_file)
    return candidates[0] if candidates else ""


def _tool_names(reply: dict[str, Any]) -> list[str]:
    result = reply.get("result")
    if not isinstance(result, dict):
        return []
    names: list[str] = []
    for item in result.get("tools") or []:
        if isinstance(item, dict):
            name = item.get("name")
            if isinstance(name, str) and name:
                names.append(name)
        elif isinstance(item, str) and item:
            names.append(item)
    return names


async def first_live_token(
    socket_path: Path,
    token_file: Path,
    *,
    timeout_s: float = 2.0,
) -> str:
    """Return the first candidate that can ping a live soak, else ''."""
    if not socket_path.exists():
        return ""
    for token in token_candidates(token_file):
        if await daemon_alive(str(socket_path), token, timeout_s=timeout_s):
            return token
    return ""


async def probe_local_soak(
    socket_path: Path,
    token_file: Path,
    *,
    timeout_s: float = 5.0,
) -> dict[str, Any]:
    """One-shot local-soak check. Never prints or returns the bearer."""
    report: dict[str, Any] = {
        "ok": False,
        "socket": str(socket_path),
        "socket_exists": socket_path.exists(),
        "pack_context": False,
        "query_ast_node": False,
        "tools": [],
        "error": None,
    }
    if not socket_path.exists():
        report["error"] = "no_socket"
        return report
    token = await first_live_token(socket_path, token_file, timeout_s=min(2.0, timeout_s))
    if not token:
        report["error"] = "no_live_token" if token_candidates(token_file) else "no_token"
        return report
    reply = await local_rpc(
        str(socket_path), token, "tools/list", {}, 1, timeout_s=timeout_s
    )
    if reply.get("error"):
        err = reply["error"]
        report["error"] = (
            err.get("message") if isinstance(err, dict) else "tools/list failed"
        )
        return report
    tools = _tool_names(reply)
    report["ok"] = True
    report["tools"] = tools
    report["pack_context"] = "pack_context" in tools
    report["query_ast_node"] = "query_ast_node" in tools
    report["error"] = None
    return report


async def ensure_daemon(
    root: Path,
    socket_path: Path,
    token_file: Path,
    *,
    autostart: bool,
    startup_timeout_s: float,
    detach: bool = False,
) -> tuple[str, subprocess.Popen[bytes] | None]:
    """Return a usable bearer token, starting `symbotreed` when needed.

    If the soak is already live, return its token and do not spawn a second
    daemon (AGENT-3734). ``detach=True`` (environment start) puts the child in
    a new session so it outlives the start script; the stdio bridge leaves
    this false and still terminates a daemon *it* started on exit.
    """
    token = await first_live_token(socket_path, token_file)
    if token:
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
    # CLOUD-1607: co-located stdio bridge ⇒ local FS identity. Tell the daemon
    # which workspace the agent edits so replies stamp fs_identity=local.
    env["SYMBOTREE_FS_IDENTITY"] = "local"
    env["SYMBOTREE_AGENT_WORKSPACE"] = str(root.resolve())
    env["SYMBOTREE_WORKSPACE"] = str(root.resolve())
    extra: dict[str, Any] = {}
    if detach:
        extra["start_new_session"] = True
    with open(log_path, "ab") as log:
        proc = subprocess.Popen(  # noqa: S603 - fixed argv, workspace-local binary
            args,
            cwd=str(root),
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=log,
            env=env,
            **extra,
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
    if method == "notifications/cancelled":
        # A notification: the spec forbids a response, and a client that
        # validates strictly rejects one.
        return
    if method == "ping":
        # CTXPACK-2001: MCP `ping` MUST return an *empty* result. Returning
        # `{"ok": true}` here was tolerated by Cursor but rejected by Gemini
        # CLI ("unrecognized_keys: ok"), which validates every reply against
        # the schema — found by connecting a real second client.
        write_message({"jsonrpc": "2.0", "id": rpc_id, "result": {}})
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


#: Client config shapes `--print-config` can emit (CTXPACK-2001).
CONFIG_CLIENTS = ("cursor", "gemini", "claude", "generic")

#: Server name every client registers the bridge under.
SERVER_NAME = "symbotree-local"

#: Gemini CLI request timeout, in milliseconds. A cold `cargo run` fallback pays
#: a full debug build on the first tool call, so the default 600s stays.
GEMINI_TIMEOUT_MS = 600_000

#: AGENT-3722: first-party compile-first ritual. Attached to every --print-config
#: snippet as JSON (stdout must stay parseable; not a comment block).
FLUENCY_RITUAL_CARD = (
    "docs/project-files/16-agent-fluency/AGENT-3722-agent-affinity-card.md"
)


def fluency_ritual() -> dict[str, Any]:
    """Portable SOP so a second MCP client can compile-first without FLUENCY.md."""
    return {
        "name": "Fluency",
        "role": "compiler_colleague",
        "mcp_tools_new": 0,
        "compile_first": [
            'cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"',
            "symbotree_orchestrator.mission_compiler.compile_mission(...)",
        ],
        "after_each_reply": (
            'cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- '
            'compile --goal "…" --last-reply \'<json>\''
        ),
        "follow": "next_calls[] in order; do not spray parallel tools",
        "lower": "face.lower is HTN (method=playbook, primitives=next_calls); cheaper_if rewrites unbound land to a lexicon pack",
        "card": FLUENCY_RITUAL_CARD,
        "self_evolve": [
            "lexicon product-ask (fluency/pack_context/world/allowlist/daemon/closed_loop) → council or Read",
            "same design last-reply → done",
            "new implement/yagni goal → ponytail (never surgery-first)",
            "verify_on_apply after Mut",
            "scheduled soak; pin only if Cal passes",
        ],
        "refuse": [
            "vendor leaked prompt bodies",
            "widening public autonomy-edge allowlists",
            "persona playbooks",
            "persona decision councils",
        ],
    }


def config_snippet(root: Path, client: str = "cursor") -> str:
    """Ready-to-paste MCP config for `client`, without secrets (CTXPACK-2001).

    The bridge is one generic stdio MCP server; only the *config shape* differs
    per client, and only in ways the clients actually require:

    * `cursor` — `.cursor/mcp.json`, shared verbatim by Cursor Desktop and
      Cursor CLI, using `${workspaceFolder}` interpolation. Byte-for-byte what
      CTXPACK-1802 shipped, so the docs and both validation scripts keep passing.
    * `gemini` — `mcpServers` in `~/.gemini/settings.json` or
      `.gemini/settings.json`. No `type` key, and no `${workspaceFolder}`
      interpolation exists there, so absolute paths.
    * `claude` — `.mcp.json` (or `claude mcp add-json`), which *requires* an
      explicit `"type": "stdio"`.
    * `generic` — the transport facts any other spec-compliant client needs.

    No client needs auth wiring: the bridge reads the gitignored 0600
    `.symbotree/rpc-token` itself, so no token ever reaches a config file.

    AGENT-3722: every client also receives a first-party `fluency_ritual`
    object (compile-first SOP). Cursor/Gemini/Claude `mcpServers` entries stay
    the CTXPACK-2001 shapes; the ritual is a sibling key so stdout stays JSON.
    """
    script = str((root / "scripts" / "cursor_local_mcp.py").resolve())
    workspace = str(root.resolve())
    if client == "cursor":
        entry: dict[str, Any] = {
            "command": "python3",
            "args": [
                "${workspaceFolder}/scripts/cursor_local_mcp.py",
                "--workspace",
                "${workspaceFolder}",
            ],
        }
    elif client == "gemini":
        entry = {
            "command": "python3",
            "args": [script, "--workspace", workspace],
            "cwd": workspace,
            "timeout": GEMINI_TIMEOUT_MS,
            "trust": False,
        }
    elif client == "claude":
        entry = {
            "type": "stdio",
            "command": "python3",
            "args": [script, "--workspace", workspace],
        }
    elif client == "generic":
        return json.dumps(
            {
                "name": SERVER_NAME,
                "transport": "stdio",
                "command": "python3",
                "args": [script, "--workspace", workspace],
                "protocol_version": "2024-11-05",
                "auth": "none required; the bridge reads the gitignored 0600 "
                ".symbotree/rpc-token itself",
                "tools": "pack_context (read-only) plus the CLI-1102 catalog",
                "fluency_ritual": fluency_ritual(),
            },
            indent=2,
        )
    else:  # pragma: no cover - argparse restricts the choices
        raise ValueError(f"unknown config client: {client}")
    return json.dumps(
        {"mcpServers": {SERVER_NAME: entry}, "fluency_ritual": fluency_ritual()},
        indent=2,
    )


def _resolve_paths(args: argparse.Namespace) -> tuple[Path, Path, Path]:
    root = workspace_root(args.workspace)
    env_socket = os.environ.get("SYMBOTREE_MCP_SOCKET", "").strip()
    socket_path = (
        Path(args.socket).expanduser()
        if args.socket
        else Path(env_socket).expanduser()
        if env_socket
        else root / RUNTIME_DIR / DEFAULT_SOCKET_NAME
    )
    token_file = (
        Path(args.token_file).expanduser()
        if args.token_file
        else root / RUNTIME_DIR / DEFAULT_TOKEN_NAME
    )
    return root, socket_path, token_file


async def run_probe(args: argparse.Namespace) -> int:
    _root, socket_path, token_file = _resolve_paths(args)
    report = await probe_local_soak(socket_path, token_file)
    print(json.dumps(report, indent=2))
    if report.get("ok") and report.get("pack_context"):
        return 0
    if report.get("ok"):
        return 1
    return 2


def _socket_inode(socket_path: Path) -> int | None:
    try:
        return socket_path.stat().st_ino
    except OSError:
        return None


async def run_ensure_soak(args: argparse.Namespace) -> int:
    """Environment start: one UNIX soak, no foreground, no second daemon.

    AGENT-3734 harbor. Not a new MCP tool. Never prints the bearer. The model
    prompt must keep using ``--no-autostart``; only start/image may call this.
    """
    root, socket_path, token_file = _resolve_paths(args)
    started_pid: int | None = None
    try:
        _token, started = await ensure_daemon(
            root,
            socket_path,
            token_file,
            autostart=True,
            startup_timeout_s=args.startup_timeout,
            detach=True,
        )
        if started is not None:
            started_pid = started.pid
    except BridgeError as exc:
        report = {
            "ok": False,
            "socket": str(socket_path),
            "socket_exists": socket_path.exists(),
            "pack_context": False,
            "query_ast_node": False,
            "tools": [],
            "started": False,
            "pid": None,
            "socket_inode": _socket_inode(socket_path),
            "error": str(exc),
        }
        print(json.dumps(report, indent=2))
        return 2
    report = await probe_local_soak(socket_path, token_file)
    report["started"] = started_pid is not None
    report["pid"] = started_pid
    report["socket_inode"] = _socket_inode(socket_path)
    print(json.dumps(report, indent=2))
    if report.get("ok") and report.get("pack_context"):
        return 0
    return 2


async def run_rpc(args: argparse.Namespace) -> int:
    _root, socket_path, token_file = _resolve_paths(args)
    try:
        params = json.loads(args.params)
    except json.JSONDecodeError as exc:
        print(json.dumps({"error": f"bad --params: {exc}"}), file=sys.stderr)
        return 2
    if not isinstance(params, dict):
        print(json.dumps({"error": "--params must be a JSON object"}), file=sys.stderr)
        return 2
    token = await first_live_token(socket_path, token_file)
    if not token:
        print(
            json.dumps(
                {
                    "error": "local daemon unavailable",
                    "socket": str(socket_path),
                    "socket_exists": socket_path.exists(),
                }
            ),
            file=sys.stderr,
        )
        return 2
    reply = await local_rpc(str(socket_path), token, args.rpc, params, 1)
    print(json.dumps(reply, indent=2))
    return 0 if reply.get("error") is None else 1


async def run(args: argparse.Namespace) -> int:
    root, socket_path, token_file = _resolve_paths(args)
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
        nargs="?",
        const="cursor",
        default=None,
        choices=CONFIG_CLIENTS,
        metavar="CLIENT",
        help=(
            "Print the MCP config snippet for a client and exit "
            f"({'|'.join(CONFIG_CLIENTS)}; default: cursor)"
        ),
    )
    parser.add_argument(
        "--ensure-soak",
        action="store_true",
        help=(
            "Idempotently start the workspace UNIX soak if it is not live "
            "(environment start/image; not the model prompt). Prints JSON: "
            "ok, pack_context, started, socket_inode. Never prints the bearer."
        ),
    )
    parser.add_argument(
        "--probe",
        action="store_true",
        help=(
            "Check the local MCP soak once (tools/list over the workspace "
            "socket, no autostart) and print JSON: ok, pack_context, tools"
        ),
    )
    parser.add_argument(
        "--rpc",
        default=None,
        metavar="METHOD",
        help="One-shot JSON-RPC method against the live soak (no autostart)",
    )
    parser.add_argument(
        "--params",
        default="{}",
        help="JSON object for --rpc (default: {})",
    )
    args = parser.parse_args(argv)
    if args.print_config:
        print(config_snippet(workspace_root(args.workspace), args.print_config))
        return 0
    if args.ensure_soak:
        return asyncio.run(run_ensure_soak(args))
    if args.probe:
        args.autostart = False
        return asyncio.run(run_probe(args))
    if args.rpc:
        args.autostart = False
        return asyncio.run(run_rpc(args))
    return asyncio.run(run(args))


if __name__ == "__main__":
    raise SystemExit(main())
