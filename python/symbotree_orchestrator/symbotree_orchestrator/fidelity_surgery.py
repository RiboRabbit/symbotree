"""Async DECODER-502 strict-fidelity surgery dispatch.

Fans poorly-formatted legacy fixtures through `symbotree decode` and asserts
outside-span identity + diff locality without blocking the LangGraph event loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: DECODER-502 poorly-formatted legacy fixture (irregular tabs/spaces/comments).
FIDELITY_FIXTURE_FILES: list[str] = [
    "samples/intent/legacy_messy.c",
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


def _outside_regions_identical(original: str, modified: str, edit: dict[str, Any]) -> bool:
    """Strict string comparison of bytes outside the mapped surgery span."""
    try:
        start = int(edit["start_byte"])
        end = int(edit["end_byte"])
        injected_len = int(edit["injected_len"])
    except (KeyError, TypeError, ValueError):
        return False
    if end < start or end > len(original):
        return False
    expected_len = len(original) - (end - start) + injected_len
    if len(modified) != expected_len:
        return False
    prefix_ok = original[:start] == modified[:start]
    suffix_ok = original[end:] == modified[start + injected_len :]
    return prefix_ok and suffix_ok


async def dispatch_fidelity_surgery(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    target_name: str = "RawSQLExecution",
    replacement_kind: str = "parameterized_query",
    compile_native: bool = False,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Run surgery + strict outside-span identity checks without blocking."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files for fidelity surgery"}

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

        outside_identical = True
        diff_local = True
        sibling_markers_ok = True
        excised_or_replaced = False

        for result in payload["results"]:
            path = result.get("path") or ""
            modified = result.get("modified_source") or ""
            fidelity = result.get("fidelity") or {}
            if not fidelity.get("outside_identical", False):
                outside_identical = False
            if not fidelity.get("diff_local_to_targets", False):
                diff_local = False
            if int(result.get("replaced") or 0) >= 1 or int(result.get("excised") or 0) >= 1:
                excised_or_replaced = True

            # Independent Python-side strict comparison against on-disk fixture.
            rel = path
            for prefix in (str(root) + "/", str(root)):
                if rel.startswith(prefix):
                    rel = rel[len(prefix) :]
                    break
            fixture_path = root / rel
            if not fixture_path.is_file():
                # CLI may emit absolute or relative paths; fall back to files list.
                for candidate in files:
                    cand = root / candidate
                    if cand.is_file() and candidate in path:
                        fixture_path = cand
                        break
            if fixture_path.is_file():
                original = fixture_path.read_text(encoding="utf-8")
                edits = result.get("edits") or []
                if not edits:
                    outside_identical = False
                for edit in edits:
                    if not _outside_regions_identical(original, modified, edit):
                        outside_identical = False
                # Sibling formatting markers from the DECODER-502 fixture.
                if "legacy_messy" in str(fixture_path):
                    markers = [
                        "int\tsibling_keep(void)\t{",
                        "/* tab-indented block comment inside sibling */",
                        "int  sibling_also(void)",
                        "    /* four-space indent in a tab-heavy file */",
                    ]
                    if not all(m in modified for m in markers):
                        sibling_markers_ok = False

        payload["outside_identical"] = outside_identical
        payload["diff_local_to_targets"] = diff_local
        payload["sibling_markers_ok"] = sibling_markers_ok
        payload["excised_or_replaced"] = excised_or_replaced
        payload["ok"] = (
            proc.returncode == 0
            and bool(parsed.get("llm_syntax_bypassed"))
            and excised_or_replaced
            and outside_identical
            and diff_local
            and sibling_markers_ok
            and int(parsed.get("surgery_failed") or 0) == 0
        )
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def fidelity_surgery_concurrently(
    root: Path,
    files: list[str] | None = None,
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    target_name: str = "RawSQLExecution",
    replacement_kind: str = "parameterized_query",
    compile_native: bool = False,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan fidelity fixtures across concurrent CLI subprocesses."""
    files = list(files or FIDELITY_FIXTURE_FILES)
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_fidelity_surgery(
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
    outside_identical = True
    diff_local = True
    sibling_markers_ok = True
    excised_or_replaced = False
    llm_bypassed = True
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        outside_identical = outside_identical and bool(
            result.get("outside_identical") or result.get("skipped")
        )
        diff_local = diff_local and bool(
            result.get("diff_local_to_targets") or result.get("skipped")
        )
        sibling_markers_ok = sibling_markers_ok and bool(
            result.get("sibling_markers_ok") or result.get("skipped")
        )
        excised_or_replaced = excised_or_replaced or bool(result.get("excised_or_replaced"))
        llm_bypassed = llm_bypassed and bool(
            result.get("llm_syntax_bypassed") or result.get("skipped")
        )

    return {
        "ok": ok
        and (
            skipped
            or (
                outside_identical
                and diff_local
                and sibling_markers_ok
                and excised_or_replaced
                and llm_bypassed
            )
        ),
        "skipped": skipped,
        "chunk_count": len(chunks),
        "outside_identical": outside_identical,
        "diff_local_to_targets": diff_local,
        "sibling_markers_ok": sibling_markers_ok,
        "excised_or_replaced": excised_or_replaced,
        "llm_syntax_bypassed": llm_bypassed,
        "results": results,
    }
