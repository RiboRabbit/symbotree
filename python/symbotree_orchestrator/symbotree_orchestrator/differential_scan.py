"""Async differential-scan dispatch into the Rust AST cache (CACHE-202).

Structural hashing and cache invalidation live entirely in
`crates/symbotree-cache`; from Python they are reachable through the
`symbotree diff` subcommand, which parses a batch of files on the PARSER-103
worker pool and reports the subtrees whose \\(H_{node}\\) changed against the
cached tree.

Scanning a repository is I/O- and CPU-bound work that must not stall the
LangGraph event loop, so this module runs the CLI as an `asyncio` subprocess
and can fan a large file list out across several concurrent subprocesses.
Concurrent scans share one SQLite cache file, which is safe because
CACHE-201 configures WAL journalling plus a busy timeout: readers never
block, and the occasional overlapping writer retries instead of failing with
`SQLITE_BUSY`.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Fixtures scanned when verifying a CACHE-20x ticket: the dedicated
#: differential-scan pair plus a polyglot spread, so the scan exercises more
#: than one grammar.
CACHE_SCAN_FIXTURE_FILES: list[str] = [
    "samples/diff/file_A.cpp",
    "samples/diff/file_A_modified.cpp",
    "samples/hello/hello.py",
    "samples/hello/hello.rs",
    "samples/hello/hello.go",
    "samples/cpp-macros/nested_ifdef.hpp",
]

#: Files per subprocess when fanning a scan out concurrently.
DEFAULT_CHUNK_SIZE = 3


def _diff_command(
    binary: str | None,
    files: list[str],
    *,
    refresh: bool,
    structural: bool,
    cache: str | None,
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
    cmd.append("diff")
    if refresh:
        cmd.append("--refresh")
    if structural:
        cmd.append("--structural")
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_differential_scan(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    refresh: bool = True,
    structural: bool = False,
    threads: int | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Scan `files` for invalidated AST subtrees without blocking the caller.

    Never raises for expected failure modes (missing binary/toolchain,
    non-zero exit, timeout); returns a structured result instead, so this is
    safe to use directly as a LangGraph node body.
    """
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to scan"}

    cmd = _diff_command(
        locate_symbotree_binary(root),
        files,
        refresh=refresh,
        structural=structural,
        cache=cache,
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
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
        return payload

    payload["mode"] = parsed.get("mode")
    payload["total"] = parsed.get("total")
    payload["changed_files"] = parsed.get("changed_files")
    payload["failed"] = parsed.get("failed")
    payload["invalidated"] = [
        {
            "path": result.get("path"),
            "unchanged": result.get("unchanged"),
            "changed_subtrees": result.get("changed_subtrees"),
            "changed_node_ids": result.get("changed_node_ids"),
        }
        for result in parsed.get("results", [])
        if not result.get("unchanged", False)
    ]
    return payload


async def scan_files_concurrently(
    root: Path,
    files: list[str],
    *,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    **kwargs: Any,
) -> dict[str, Any]:
    """Fan a differential scan out across concurrently awaited subprocesses.

    Each chunk is an independent `symbotree diff` invocation; the coroutines
    are gathered, so the graph's event loop stays responsive for the whole
    batch instead of serializing on one long scan.
    """
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to scan", "chunks": []}

    size = max(1, chunk_size)
    chunks = [files[i : i + size] for i in range(0, len(files), size)]
    results = await asyncio.gather(
        *(dispatch_differential_scan(root, chunk, **kwargs) for chunk in chunks)
    )

    invalidated: list[dict[str, Any]] = []
    changed_files = 0
    for result in results:
        invalidated.extend(result.get("invalidated") or [])
        changed_files += result.get("changed_files") or 0

    return {
        "ok": all(result.get("ok") for result in results),
        "skipped": all(result.get("skipped") for result in results),
        "total": len(files),
        "chunk_count": len(chunks),
        "changed_files": changed_files,
        "invalidated": invalidated,
        "chunks": results,
    }
