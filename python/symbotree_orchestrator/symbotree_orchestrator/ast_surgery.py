"""Async DECODER-501 subtree excision / node injection dispatch.

Fans RawSQLExecution fixtures through `symbotree decode --compile` without
blocking the LangGraph event loop. Asserts local codegen (LLM bypassed) and
native gcc/javac acceptance of the surgically rewritten AST.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: DECODER-501 RawSQLExecution → parameterized_query fixture.
SURGERY_FIXTURE_FILES: list[str] = [
    "samples/intent/raw_sql.c",
]

DEFAULT_CHUNK_SIZE = 1


def _decode_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    target_name: str,
    replacement_kind: str,
    compile_native: bool,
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
    cmd.append("decode")
    cmd.extend(["--target-name", target_name])
    cmd.extend(["--replacement-kind", replacement_kind])
    if compile_native:
        cmd.append("--compile")
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_ast_surgery(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    target_name: str = "RawSQLExecution",
    replacement_kind: str = "parameterized_query",
    compile_native: bool = True,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Run local AST surgery + native compile without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files for AST surgery"}

    binary = locate_symbotree_binary(root)
    cmd = _decode_command(
        binary,
        files,
        cache=cache,
        target_name=target_name,
        replacement_kind=replacement_kind,
        compile_native=compile_native,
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
        "ok": False,
        "skipped": False,
        "cmd": cmd,
        "returncode": proc.returncode,
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
        "files": files,
        "target_name": target_name,
        "replacement_kind": replacement_kind,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["llm_syntax_bypassed"] = parsed.get("llm_syntax_bypassed")
        payload["surgery_failed"] = parsed.get("surgery_failed")
        payload["results"] = parsed.get("results") or []

        excised_or_replaced = False
        compile_ok = False
        parameterized = False
        snprintf_gone = True
        for result in payload["results"]:
            if int(result.get("replaced") or 0) >= 1 or int(result.get("excised") or 0) >= 1:
                excised_or_replaced = True
            if int(result.get("injected") or 0) >= 1:
                excised_or_replaced = True
            modified = result.get("modified_source") or ""
            if "id=?" in modified or "prepareStatement" in modified:
                parameterized = True
            if "snprintf" in modified and "RawSQLExecution" in (result.get("path") or ""):
                # Vulnerable concatenation must not survive Replace.
                snprintf_gone = False
            elif "snprintf" in modified and replacement_kind == "parameterized_query":
                snprintf_gone = False
            compile_report = result.get("compile") or {}
            if compile_report.get("success"):
                compile_ok = True
            if result.get("llm_syntax_bypassed") is False:
                payload["llm_syntax_bypassed"] = False

        payload["excised_or_replaced"] = excised_or_replaced
        payload["parameterized"] = parameterized
        payload["snprintf_gone"] = snprintf_gone
        payload["compile_ok"] = compile_ok or not compile_native
        payload["ok"] = (
            proc.returncode == 0
            and bool(parsed.get("llm_syntax_bypassed"))
            and excised_or_replaced
            and parameterized
            and snprintf_gone
            and (compile_ok or not compile_native)
            and int(parsed.get("surgery_failed") or 0) == 0
        )
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def ast_surgery_concurrently(
    root: Path,
    files: list[str] | None = None,
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    target_name: str = "RawSQLExecution",
    replacement_kind: str = "parameterized_query",
    compile_native: bool = True,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan surgery fixtures across concurrent CLI subprocesses."""
    files = list(files or SURGERY_FIXTURE_FILES)
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_ast_surgery(
                root,
                chunk,
                cache=cache,
                target_name=target_name,
                replacement_kind=replacement_kind,
                compile_native=compile_native,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    ok = True
    skipped = True
    compile_ok = True
    parameterized = False
    excised_or_replaced = False
    llm_bypassed = True
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        compile_ok = compile_ok and bool(result.get("compile_ok") or result.get("skipped"))
        parameterized = parameterized or bool(result.get("parameterized"))
        excised_or_replaced = excised_or_replaced or bool(result.get("excised_or_replaced"))
        llm_bypassed = llm_bypassed and bool(
            result.get("llm_syntax_bypassed") or result.get("skipped")
        )

    return {
        "ok": ok
        and (skipped or (compile_ok and parameterized and excised_or_replaced and llm_bypassed)),
        "skipped": skipped,
        "chunk_count": len(chunks),
        "compile_ok": compile_ok,
        "parameterized": parameterized,
        "excised_or_replaced": excised_or_replaced,
        "llm_syntax_bypassed": llm_bypassed,
        "results": results,
    }
