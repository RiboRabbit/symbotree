"""Async dispatch hooks into the Rust CPU worker pool (PARSER-103).

Tree-sitter parsing itself never runs inside the orchestrator process: all
CPU-bound AST work lives in `crates/symbotree-parser`'s worker pool
(`symbotree-parser::ParserWorkerPool`), which is only reachable from Python
via the compiled `symbotree` CLI's `parse-batch` subcommand. This module
dispatches that subcommand as a non-blocking `asyncio` subprocess so a
LangGraph node can await parse results without blocking the graph's event
loop -- the same "never block the main execution thread" constraint the
Rust worker pool itself enforces for its callers.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

#: Polyglot + cpp-macros fixtures used to smoke-test worker pool dispatch
#: for PARSER-10x tickets, mirroring crates/symbotree-cli/tests/cli.rs.
PARSER_FIXTURE_FILES: list[str] = [
    "samples/hello/hello.py",
    "samples/hello/hello.rs",
    "samples/hello/hello.js",
    "samples/hello/hello.cpp",
    "samples/hello/hello.go",
    "samples/hello/Hello.java",
    "samples/hello/hello.kt",
    "samples/hello/hello.xml",
    "samples/hello/query.sql",
    "samples/cpp-macros/nested_ifdef.hpp",
    "samples/cpp-macros/header_guard.h",
    "samples/cpp-macros/defines_and_if.cpp",
]


def locate_symbotree_binary(root: Path) -> str | None:
    """Find a built `symbotree` binary, preferring release over debug."""
    for candidate in (
        root / "target" / "release" / "symbotree",
        root / "target" / "debug" / "symbotree",
    ):
        if candidate.exists():
            return str(candidate)
    return shutil.which("symbotree")


async def dispatch_parse_batch(
    root: Path,
    files: list[str],
    *,
    threads: int | None = None,
    timeout_s: float = 120.0,
) -> dict[str, Any]:
    """Dispatch a batch of files to the CPU worker pool without blocking the caller.

    Runs the `symbotree parse-batch` subcommand as an `asyncio` subprocess so
    the awaiting coroutine yields control back to the event loop while the
    Rust-side worker pool (dedicated OS threads) does the actual parsing.
    Never raises for expected failure modes (missing binary/toolchain,
    non-zero exit, timeout); instead returns a structured result so this is
    safe to use directly as a LangGraph node body.
    """
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to dispatch"}

    binary = locate_symbotree_binary(root)
    if binary is not None:
        cmd = [binary, "--format", "json", "parse-batch", *files]
    elif shutil.which("cargo") is not None:
        cmd = [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
            "--format",
            "json",
            "parse-batch",
            *files,
        ]
    else:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    if threads is not None:
        cmd.extend(["--threads", str(threads)])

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
        payload["threads"] = parsed.get("threads")
        payload["total"] = parsed.get("total")
        payload["succeeded"] = parsed.get("succeeded")
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload
