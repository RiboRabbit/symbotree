"""Async dispatch hooks into the Rust CPU worker pool (PARSER-103).

Tree-sitter parsing itself never runs inside the orchestrator process: all
CPU-bound AST work lives in `crates/symbotree-parser`'s worker pool
(`symbotree-parser::ParserWorkerPool`), which is only reachable from Python
via the compiled `symbotree` CLI's `parse-batch` subcommand. This module
dispatches that subcommand as a non-blocking `asyncio` subprocess so a
LangGraph node can await parse results without blocking the graph's event
loop -- the same "never block the main execution thread" constraint the
Rust worker pool itself enforces for its callers.

PARSER-101 additionally fans the polyglot corpus (≥10 files per language)
across concurrent per-language `parse-batch` subprocesses via
[`dispatch_polyglot_corpus`], so corpus verification does not stall the
event loop on a single monolithic batch.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.toolchain import cargo_available, live_tools_enabled

#: Smoke fixtures used to verify worker pool dispatch for PARSER-10x tickets,
#: mirroring crates/symbotree-cli/tests/cli.rs.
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
    "samples/hello/hello.html",
    "samples/hello/hello.css",
    "samples/hello/hello.json",
    "samples/hello/hello.yaml",
    "samples/hello/hello.php",
    "samples/hello/hello.rb",
    "samples/hello/hello.cs",
    "samples/hello/hello.ex",
    "samples/hello/hello.scala",
    "samples/hello/hello.lua",
    "samples/hello/hello.sh",
    "samples/hello/hello.toml",
    "samples/hello/hello.md",
    "samples/hello/hello.proto",
    "samples/hello/hello.svelte",
    "samples/hello/hello.erb",
    "samples/hello/hello.mk",
    "samples/hello/hello.properties",
    "samples/hello/hello.groovy",
    "samples/hello/hello.ini",
    "samples/hello/hello.hs",
    "samples/cpp-macros/nested_ifdef.hpp",
    "samples/cpp-macros/header_guard.h",
    "samples/cpp-macros/defines_and_if.cpp",
]

#: PARSER-101 target languages (plus the already-wired JavaScript sibling).
POLYGLOT_CORPUS_LANGUAGES: tuple[str, ...] = (
    "python",
    "cpp",
    "go",
    "kotlin",
    "java",
    "rust",
    "xml",
    "sql",
    "javascript",
    "html",
    "css",
    "json",
    "yaml",
    "php",
    "ruby",
    "csharp",
    "elixir",
    "scala",
    "lua",
    "bash",
    "toml",
    "markdown",
    "protobuf",
    "svelte",
    "embedded_template",
    "make",
    "properties",
    "groovy",
    "ini",
    "haskell",
)

POLYGLOT_CORPUS_ROOT = Path("samples/hello/corpus")
FILES_PER_LANGUAGE = 10


def locate_symbotree_binary(root: Path) -> str | None:
    """Find a built `symbotree` binary, preferring release over debug."""
    if not live_tools_enabled():
        return None
    for candidate in (
        root / "target" / "release" / "symbotree",
        root / "target" / "debug" / "symbotree",
    ):
        if candidate.exists():
            return str(candidate)
    return shutil.which("symbotree")


def discover_polyglot_corpus(root: Path) -> dict[str, list[str]]:
    """Return relative corpus paths grouped by language directory name."""
    corpus = root / POLYGLOT_CORPUS_ROOT
    by_lang: dict[str, list[str]] = {}
    if not corpus.is_dir():
        return by_lang
    for language in POLYGLOT_CORPUS_LANGUAGES:
        lang_dir = corpus / language
        if not lang_dir.is_dir():
            continue
        files = sorted(
            str(path.relative_to(root))
            for path in lang_dir.iterdir()
            if path.is_file() and path.name not in {"README.md", "MANIFEST.txt"}
        )
        if files:
            by_lang[language] = files
    return by_lang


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


async def dispatch_polyglot_corpus(
    root: Path,
    *,
    threads: int | None = None,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Fan concurrent per-language corpus parses without blocking the event loop.

    Each language directory (≥10 fixtures) is dispatched as its own
    `parse-batch` subprocess; `asyncio.gather` awaits them concurrently so the
    LangGraph runtime stays responsive while Tree-sitter work runs in the
    Rust CPU worker pools.
    """
    by_lang = discover_polyglot_corpus(root)
    if not by_lang:
        return {
            "ok": False,
            "skipped": True,
            "reason": f"no polyglot corpus found under {POLYGLOT_CORPUS_ROOT}",
        }

    missing = [lang for lang in POLYGLOT_CORPUS_LANGUAGES if lang not in by_lang]
    undersized = {
        lang: len(files) for lang, files in by_lang.items() if len(files) < FILES_PER_LANGUAGE
    }
    if missing or undersized:
        return {
            "ok": False,
            "skipped": False,
            "reason": "polyglot corpus incomplete",
            "missing_languages": missing,
            "undersized_languages": undersized,
        }

    languages = sorted(by_lang)
    results = await asyncio.gather(
        *[
            dispatch_parse_batch(
                root,
                by_lang[language],
                threads=threads,
                timeout_s=timeout_s,
            )
            for language in languages
        ]
    )

    per_language = {language: result for language, result in zip(languages, results, strict=True)}
    succeeded = sum(int(result.get("succeeded") or 0) for result in results)
    total = sum(len(by_lang[language]) for language in languages)
    ok = all(result.get("ok") for result in results) and succeeded == total
    return {
        "ok": ok,
        "skipped": False,
        "languages": languages,
        "per_language": per_language,
        "total": total,
        "succeeded": succeeded,
        "files_per_language": FILES_PER_LANGUAGE,
    }
