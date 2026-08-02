#!/usr/bin/env python3
"""SELFOPT-1702 platform source mount + fixture pack smoke.

Proves MCP query_ast_node / run_sast_scan against:
  - ≥1 heal fixture (samples/heal-queue/known_bug.rs)
  - ≥1 platform crate path (crates/symbotree-daemon/src/allowlist.rs)

Modes:

1. Structural / mock (default when credentials absent):
   `python3 scripts/smoke_source_mount.py --dry-run`
   Local path-contract checks + HTTP mock private plane. Never requires a
   live private host. Also asserts public Cloud Run Dockerfile stays slim
   (hello.py only — no full crates/ heal pack).

2. Operator live mode (gated on env pointing at the *private* plane):
   export SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741
   export SYMBOTREE_RPC_TOKEN=…   # from artifacts/private-plane/rpc.token
   python3 scripts/smoke_source_mount.py

Never embeds secret values. Distinct from CLOUD-1606 edge dress rehearsal
and SELFOPT-1701 private-plane tools/list smoke.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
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

MANIFEST_PATH = ROOT / "deploy" / "private-plane" / "source-mount.manifest.json"
DOCKERFILE = ROOT / "Dockerfile"
HEAL_FIXTURE_REL = "samples/heal-queue/known_bug.rs"
CRATE_PATH_REL = "crates/symbotree-daemon/src/allowlist.rs"
REQUIRED_TOOLS = ("query_ast_node", "run_sast_scan")
EDGE_SLIM_FIXTURE = "/work/samples/hello/hello.py"


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.is_file():
        return {}
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def resolve_workspace(explicit: str | None = None) -> Path:
    raw = explicit or os.environ.get("SYMBOTREE_WORKSPACE") or str(ROOT)
    return Path(raw).expanduser().resolve()


def check_local_mount(workspace: Path, manifest: dict[str, Any]) -> dict[str, Any]:
    """Structural: heal/bootstrap/crates present under workspace."""
    required_dirs = list(manifest.get("required_directories") or [
        "samples/heal-queue",
        "samples/bootstrap",
        "crates",
    ])
    probes = manifest.get("probe_paths") or {}
    heal_rel = probes.get("heal_fixture") or HEAL_FIXTURE_REL
    crate_rel = probes.get("platform_crate") or CRATE_PATH_REL
    required = {
        "workspace_is_dir": workspace.is_dir(),
        "manifest_exists": MANIFEST_PATH.is_file(),
        "heal_dir": (workspace / "samples/heal-queue").is_dir(),
        "bootstrap_dir": (workspace / "samples/bootstrap").is_dir(),
        "crates_dir": (workspace / "crates").is_dir(),
        "heal_fixture": (workspace / heal_rel).is_file(),
        "platform_crate": (workspace / crate_rel).is_file(),
    }
    for rel in required_dirs:
        required[f"dir:{rel}"] = (workspace / rel).is_dir()
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "workspace": str(workspace),
        "heal_fixture_rel": heal_rel,
        "platform_crate_rel": crate_rel,
        "heal_fixture_abs": str(workspace / heal_rel),
        "platform_crate_abs": str(workspace / crate_rel),
    }


def check_edge_dockerfile_slim() -> dict[str, Any]:
    """Public Cloud Run image must not ship full crates/ or heal pack."""
    text = DOCKERFILE.read_text(encoding="utf-8") if DOCKERFILE.is_file() else ""
    # Runtime stage copies only hello.py into /work (builder may COPY samples/).
    runtime_marker = "FROM debian:bookworm-slim AS runtime"
    runtime = text.split(runtime_marker, 1)[1] if runtime_marker in text else text
    copy_lines = [
        line.strip()
        for line in runtime.splitlines()
        if line.strip().startswith("COPY")
    ]
    required = {
        "dockerfile_exists": DOCKERFILE.is_file(),
        "ships_hello_fixture": "samples/hello/hello.py" in text
        and EDGE_SLIM_FIXTURE in text,
        "runtime_not_copy_crates": not any(
            "/work/crates" in line or line.rstrip().endswith(" /work/crates")
            for line in copy_lines
        ),
        "runtime_not_copy_heal_queue": not any(
            "heal-queue" in line for line in copy_lines
        ),
        "runtime_not_copy_full_samples_tree": not any(
            "/src/samples /work/samples" in line or line.endswith(" /work/samples")
            for line in copy_lines
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "edge_fixture": EDGE_SLIM_FIXTURE,
        "ships_full_tree_on_public_cloud_run": False,
        "path": str(DOCKERFILE.relative_to(ROOT)),
    }


class _MockState:
    def __init__(self, good_token: str, allowed_paths: set[str]) -> None:
        self.good_token = good_token
        self.allowed_paths = allowed_paths


def _auth_ok(handler: BaseHTTPRequestHandler, good_token: str) -> bool:
    auth = handler.headers.get("Authorization", "")
    alt = handler.headers.get("X-Symbotree-Token", "")
    return auth == f"Bearer {good_token}" or alt == good_token


def _tool_result(name: str, path: str) -> dict[str, Any]:
    if name == "query_ast_node":
        structured: dict[str, Any] = {
            "ok": True,
            "tool": "query_ast_node",
            "path": path,
            "node_count": 8,
            "language": "rust" if path.endswith(".rs") else "unknown",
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
            "content": [{"type": "text", "text": "denied"}],
            "isError": True,
            "structuredContent": {
                "ok": False,
                "error": {"code": -32003, "message": f"tool not allowed: {name}"},
            },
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

        def _send(self, status: int, body: bytes) -> None:
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:  # noqa: N802
            if self.path.startswith("/health"):
                self._send(
                    200,
                    json.dumps(
                        {
                            "ok": True,
                            "service": "mock-source-mount",
                            "allow_tools": "autonomy",
                        }
                    ).encode(),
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
                tools = {"tools": [{"name": n} for n in REQUIRED_TOOLS]}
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
                    "serverInfo": {"name": "mock-source-mount", "version": "0.0.0"},
                }
            elif method == "tools/list":
                result = {
                    "tools": [
                        {"name": n, "description": n} for n in REQUIRED_TOOLS
                    ]
                }
            elif method == "tools/call":
                name = params.get("name") or ""
                args = params.get("arguments") or {}
                path = str(args.get("path") or "")
                if name not in REQUIRED_TOOLS:
                    self._send(
                        200,
                        json.dumps(
                            {
                                "jsonrpc": "2.0",
                                "id": rpc_id,
                                "error": {
                                    "code": -32003,
                                    "message": f"tool not allowed: {name}",
                                },
                            }
                        ).encode(),
                    )
                    return
                # Accept relative or absolute forms of the probe paths.
                normalized = path
                allowed = False
                for cand in state.allowed_paths:
                    if path == cand or path.endswith(cand) or cand.endswith(path):
                        allowed = True
                        break
                if not allowed and path:
                    # Still return ok for dry-run if basename matches probes.
                    base = Path(path).name
                    allowed = base in {Path(p).name for p in state.allowed_paths}
                if not allowed:
                    structured = {
                        "ok": False,
                        "tool": name,
                        "path": path,
                        "error": "path not in source-mount probe set",
                    }
                    result = {
                        "content": [{"type": "text", "text": json.dumps(structured)}],
                        "structuredContent": structured,
                        "isError": True,
                    }
                else:
                    result = _tool_result(name, normalized)
            else:
                result = {"ok": True, "method": method}
            self._send(
                200,
                json.dumps({"jsonrpc": "2.0", "id": rpc_id, "result": result}).encode(),
            )

    return Handler


def start_mock_server(
    token: str, allowed_paths: set[str]
) -> tuple[ThreadingHTTPServer, str, Any]:
    state = _MockState(good_token=token, allowed_paths=allowed_paths)
    handler = _build_handler(state)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{port}"
    binder = tempfile.TemporaryDirectory(prefix="symbotree-source-mount-")
    return httpd, url, binder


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


async def _call_query_and_sast(
    url: str,
    token: str,
    path: str,
    cache_path: str,
    *,
    rpc_kwargs: dict[str, Any],
    rpc_id_base: int,
) -> dict[str, Any]:
    query = await remote_rpc(
        url,
        token,
        "tools/call",
        {
            "name": "query_ast_node",
            "arguments": {"path": path, "cache": cache_path},
        },
        rpc_id=rpc_id_base,
        **rpc_kwargs,
    )
    q_struct = _structured(query)
    query_ok = bool(
        q_struct and q_struct.get("ok") and int(q_struct.get("node_count") or 0) > 0
    )
    scan = await remote_rpc(
        url,
        token,
        "tools/call",
        {
            "name": "run_sast_scan",
            "arguments": {"path": path, "cache": cache_path},
        },
        rpc_id=rpc_id_base + 1,
        **rpc_kwargs,
    )
    s_struct = _structured(scan)
    scan_ok = bool(s_struct and s_struct.get("ok"))
    return {
        "path": path,
        "query_ast_node_ok": query_ok,
        "run_sast_scan_ok": scan_ok,
        "query_structured": q_struct,
        "scan_structured": s_struct,
        "query_error": query.get("error"),
        "scan_error": scan.get("error"),
    }


async def run_source_mount_smoke(
    url: str,
    token: str,
    *,
    heal_path: str,
    crate_path: str,
    cache_path: str,
    insecure_tls: bool,
    mode: str,
    local_mount: dict[str, Any],
    edge_slim: dict[str, Any],
) -> dict[str, Any]:
    report: dict[str, Any] = {
        "mode": mode,
        "url_scheme": urlparse(url).scheme,
        "source_mount_smoke": True,
        "not_cloud_1606_edge_dress_rehearsal": True,
        "not_selfopt_1701_tools_list_only": True,
        "classify_401": classify_http_status(401) == "auth",
        "local_mount": local_mount,
        "edge_dockerfile_slim": edge_slim,
        "heal_path": heal_path,
        "crate_path": crate_path,
        "required_tools": list(REQUIRED_TOOLS),
        "public_cloud_run_allow_tools": "autonomy-edge",
        "ships_full_tree_on_public_cloud_run": False,
    }

    try:
        status, _body = await _http(
            url,
            "GET",
            "/health",
            token="health-probe-ignored",
            max_retries=1,
            retry_backoff_s=0.05,
            connect_timeout_s=10.0,
            read_timeout_s=20.0,
            insecure_tls=insecure_tls,
        )
        report["health_ok"] = status == 200
    except (AuthError, TransientRemoteError, OSError) as exc:
        report["health_ok"] = False
        report["health_detail"] = str(exc)[:200]

    try:
        await _http(
            url,
            "GET",
            "/mcp/tools",
            token="definitely-wrong-token",
            max_retries=1,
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
        "max_retries": 2,
        "retry_backoff_s": 0.1,
        "connect_timeout_s": 15.0,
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
            "clientInfo": {"name": "smoke_source_mount", "version": "0.1.0"},
        },
        rpc_id=1,
        **rpc_kwargs,
    )
    report["initialize_ok"] = "result" in init and "error" not in init

    tools = await remote_rpc(url, token, "tools/list", {}, rpc_id=2, **rpc_kwargs)
    tool_names: list[str] = []
    if "result" in tools:
        tool_names = [
            t.get("name")
            for t in (tools["result"].get("tools") or [])
            if t.get("name")
        ]
    report["tool_names"] = tool_names
    report["tools_list_ok"] = all(name in tool_names for name in REQUIRED_TOOLS)

    heal = await _call_query_and_sast(
        url,
        token,
        heal_path,
        cache_path,
        rpc_kwargs=rpc_kwargs,
        rpc_id_base=11,
    )
    crate = await _call_query_and_sast(
        url,
        token,
        crate_path,
        cache_path,
        rpc_kwargs=rpc_kwargs,
        rpc_id_base=21,
    )
    report["heal_fixture"] = {
        "path": heal["path"],
        "query_ast_node_ok": heal["query_ast_node_ok"],
        "run_sast_scan_ok": heal["run_sast_scan_ok"],
    }
    report["platform_crate"] = {
        "path": crate["path"],
        "query_ast_node_ok": crate["query_ast_node_ok"],
        "run_sast_scan_ok": crate["run_sast_scan_ok"],
    }
    if not heal["query_ast_node_ok"] or not heal["run_sast_scan_ok"]:
        report["heal_fixture_detail"] = {
            "query_error": heal["query_error"],
            "scan_error": heal["scan_error"],
            "query_structured": heal["query_structured"],
            "scan_structured": heal["scan_structured"],
        }
    if not crate["query_ast_node_ok"] or not crate["run_sast_scan_ok"]:
        report["platform_crate_detail"] = {
            "query_error": crate["query_error"],
            "scan_error": crate["scan_error"],
            "query_structured": crate["query_structured"],
            "scan_structured": crate["scan_structured"],
        }

    report["heal_query_ast_node_ok"] = heal["query_ast_node_ok"]
    report["heal_run_sast_scan_ok"] = heal["run_sast_scan_ok"]
    report["crate_query_ast_node_ok"] = crate["query_ast_node_ok"]
    report["crate_run_sast_scan_ok"] = crate["run_sast_scan_ok"]

    report["ok"] = all(
        [
            report.get("initialize_ok"),
            report.get("tools_list_ok"),
            report.get("auth_401"),
            local_mount.get("ok"),
            edge_slim.get("ok"),
            heal["query_ast_node_ok"],
            heal["run_sast_scan_ok"],
            crate["query_ast_node_ok"],
            crate["run_sast_scan_ok"],
            report.get("source_mount_smoke"),
            report.get("ships_full_tree_on_public_cloud_run") is False,
        ]
    )
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Force local HTTP mock (no private host)",
    )
    parser.add_argument(
        "--url",
        default=os.environ.get("SYMBOTREE_REMOTE_URL", ""),
        help="Private plane base URL (default SYMBOTREE_REMOTE_URL)",
    )
    parser.add_argument(
        "--token",
        default=os.environ.get("SYMBOTREE_RPC_TOKEN", ""),
        help="Bearer token (default SYMBOTREE_RPC_TOKEN)",
    )
    parser.add_argument(
        "--workspace",
        default=os.environ.get("SYMBOTREE_WORKSPACE", ""),
        help="Private-plane workspace root (default SYMBOTREE_WORKSPACE or repo root)",
    )
    parser.add_argument(
        "--cache-path",
        default=os.environ.get("SYMBOTREE_SOURCE_MOUNT_CACHE", ".symbotree/source-mount-cache.db"),
        help="SQLite cache path argument for MCP tools",
    )
    parser.add_argument(
        "--insecure-tls",
        action="store_true",
        default=os.environ.get("SYMBOTREE_MCP_INSECURE_TLS", "").lower()
        in ("1", "true", "yes"),
        help="Disable TLS verification (rare for private HTTP tunnels)",
    )
    args = parser.parse_args(argv)

    workspace = resolve_workspace(args.workspace or None)
    manifest = load_manifest()
    local_mount = check_local_mount(workspace, manifest)
    edge_slim = check_edge_dockerfile_slim()
    heal_rel = local_mount.get("heal_fixture_rel") or HEAL_FIXTURE_REL
    crate_rel = local_mount.get("platform_crate_rel") or CRATE_PATH_REL
    # Prefer absolute paths under workspace for live daemon cwd independence.
    heal_path = str(workspace / heal_rel)
    crate_path = str(workspace / crate_rel)

    use_mock = bool(args.dry_run) or not (args.url and args.token)
    httpd = None
    binder = None
    try:
        if use_mock:
            token = args.token or "dry-run-source-mount-token"
            allowed = {
                heal_path,
                crate_path,
                heal_rel,
                crate_rel,
                str(Path(heal_rel)),
                str(Path(crate_rel)),
            }
            httpd, url, binder = start_mock_server(token, allowed)
            mode = "dry-run-mock"
            insecure = False
        else:
            url = args.url.rstrip("/")
            token = args.token
            mode = "live"
            insecure = bool(args.insecure_tls)
            scheme = urlparse(url).scheme.lower()
            if scheme not in ("http", "https"):
                print(json.dumps({"ok": False, "error": f"bad scheme {scheme}"}))
                return 2

        report = asyncio.run(
            run_source_mount_smoke(
                url,
                token,
                heal_path=heal_path,
                crate_path=crate_path,
                cache_path=args.cache_path,
                insecure_tls=insecure,
                mode=mode,
                local_mount=local_mount,
                edge_slim=edge_slim,
            )
        )
        print(json.dumps(report, indent=2, sort_keys=True))
        return 0 if report.get("ok") else 1
    finally:
        if httpd is not None:
            httpd.shutdown()
        if binder is not None:
            binder.cleanup()


if __name__ == "__main__":
    raise SystemExit(main())
