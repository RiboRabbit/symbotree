"""Async AST→symbol-stream dispatch (STREAM-301).

Flattens cached SQLite ASTs into LLM-readable structural intent markers via
the `symbotree stream` CLI. Fan-out across fixture files must not stall the
LangGraph event loop, so this module awaits CLI subprocesses with
`asyncio` and can chunk work across concurrent gathers.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Polyglot + differential fixtures useful for stream smoke coverage.
STREAM_FIXTURE_FILES: list[str] = [
    "samples/diff/file_A.cpp",
    "samples/hello/hello.py",
    "samples/hello/hello.cpp",
]

DEFAULT_CHUNK_SIZE = 2


def _stream_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    literals: bool,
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
    cmd.append("stream")
    if literals:
        cmd.append("--literals")
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_symbol_stream(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    literals: bool = False,
    threads: int | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Stream ASTs for `files` without blocking the caller.

    Never raises for expected failure modes; returns a structured result so
    this is safe to use directly as a LangGraph node body.
    """
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to stream"}

    binary = locate_symbotree_binary(root)
    cmd = _stream_command(
        binary,
        files,
        cache=cache,
        literals=literals,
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
        payload["total_symbols"] = parsed.get("total_symbols")
        payload["failed"] = parsed.get("failed")
        results = parsed.get("results") or []
        payload["results"] = results
        # Structural DoD signals for the C++ fixture: no raw punctuation ops,
        # and function / control-flow markers present.
        punctuation = {"{", "}", ";", "(", ")", ",", "if", "return", "def"}
        sugar_leaked = False
        has_func = False
        has_if = False
        has_return = False
        for result in results:
            for symbol in result.get("symbols") or []:
                kind = symbol.get("kind") or ""
                op = symbol.get("op") or ""
                if kind in punctuation:
                    sugar_leaked = True
                if op == "func":
                    has_func = True
                elif op == "if":
                    has_if = True
                elif op == "return":
                    has_return = True
        payload["sugar_leaked"] = sugar_leaked
        payload["has_func"] = has_func
        payload["has_if"] = has_if
        payload["has_return"] = has_return
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def stream_files_concurrently(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan stream fixture files across concurrently awaited CLI subprocesses."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_symbol_stream(
                root,
                chunk,
                cache=cache,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    total_symbols = 0
    ok = True
    skipped = True
    sugar_leaked = False
    has_func = False
    has_if = False
    has_return = False
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        total_symbols += int(result.get("total_symbols") or 0)
        sugar_leaked = sugar_leaked or bool(result.get("sugar_leaked"))
        has_func = has_func or bool(result.get("has_func"))
        has_if = has_if or bool(result.get("has_if"))
        has_return = has_return or bool(result.get("has_return"))

    return {
        "ok": ok and not sugar_leaked,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "total_symbols": total_symbols,
        "sugar_leaked": sugar_leaked,
        "has_func": has_func,
        "has_if": has_if,
        "has_return": has_return,
        "results": results,
    }
