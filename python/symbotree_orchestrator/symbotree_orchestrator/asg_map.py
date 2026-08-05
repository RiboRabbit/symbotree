"""Async ASG boundary-mapping dispatch (PARSER-104).

Cross-language FFI / import edges are discovered in
`crates/symbotree-parser` and persisted through the SQLite `edges` table
(`edge_type != ast_child`). From Python they are reachable via the
`symbotree asg` subcommand.

Mapping a polyglot fixture batch is I/O- and CPU-bound work that must not
stall the LangGraph event loop, so this module runs the CLI as an
`asyncio` subprocess and can fan fixture pairs out across concurrent
subprocesses.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Go web-server + C++ shared-memory fixture pair from the PARSER-104 DoD.
ASG_FIXTURE_FILES: list[str] = [
    "samples/asg/handler.go",
    "samples/asg/memory.cpp",
    "samples/asg/memory.h",
]

#: Optional second chunk: polyglot hello fixtures (should not invent false
#: Handler->MemoryPointer edges).
ASG_NEGATIVE_FIXTURE_FILES: list[str] = [
    "samples/hello/hello.go",
    "samples/hello/hello.cpp",
]

DEFAULT_CHUNK_SIZE = 3


def _asg_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    cache_write: bool,
    threads: int | None,
) -> list[str] | None:
    if binary is not None:
        cmd = [binary]
    elif cargo_available():
        cmd = [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    else:
        return None

    cmd.extend(["--format", "json"])
    if cache is not None:
        cmd.extend(["--cache", cache])
    cmd.append("asg")
    if cache_write:
        cmd.append("--cache-write")
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_asg_map(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    cache_write: bool = True,
    threads: int | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Map cross-language boundaries for `files` without blocking the caller.

    Never raises for expected failure modes; returns a structured result so
    this is safe to use directly as a LangGraph node body.
    """
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to map"}

    binary = locate_symbotree_binary(root)
    cmd = _asg_command(
        binary,
        files,
        cache=cache,
        cache_write=cache_write,
        threads=threads,
    )
    if cmd is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    try:
        proc = await asyncio.create_subprocess_exec(
            *cmd,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {"ok": False, "skipped": False, "reason": str(exc), "cmd": cmd}

    payload: dict[str, Any] = {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": cmd,
        "returncode": proc.returncode,
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
        "files": files,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["edge_count"] = parsed.get("edge_count")
        payload["symbol_count"] = parsed.get("symbol_count")
        payload["connections"] = parsed.get("connections") or []
        payload["cached_asg_edges"] = parsed.get("cached_asg_edges")
        payload["failed"] = parsed.get("failed")
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def map_asg_concurrently(
    root: Path,
    file_groups: list[list[str]],
    *,
    cache: str | None = None,
    cache_write: bool = True,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan ASG fixture groups across concurrently awaited CLI subprocesses."""
    if not file_groups:
        return {"ok": True, "skipped": True, "reason": "no fixture groups", "chunk_count": 0}

    results = await asyncio.gather(
        *(
            dispatch_asg_map(
                root,
                group,
                cache=cache,
                cache_write=cache_write,
                timeout_s=timeout_s,
            )
            for group in file_groups
        )
    )

    connections: list[str] = []
    edge_count = 0
    ok = True
    skipped = True
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        edge_count += int(result.get("edge_count") or 0)
        connections.extend(result.get("connections") or [])

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(file_groups),
        "edge_count": edge_count,
        "connections": connections,
        "results": results,
        "has_handler_memory_link": any(
            c == "Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)" for c in connections
        ),
    }
