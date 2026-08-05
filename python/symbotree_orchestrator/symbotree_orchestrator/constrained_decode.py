"""Async ENGINE-404 constrained decoding & logit masking dispatch.

Fans high-temperature intent fixtures through
`symbotree intent --constrained-decoding --temperature 1.5` without blocking
the LangGraph event loop. Asserts 100% SurgeryIntent schema compliance with
no Markdown / raw-syntax hallucinations.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: ENGINE-404 high-temperature hallucination stress fixtures.
CONSTRAINED_FIXTURE_FILES: list[str] = [
    "samples/intent/hallucinate.cpp",
    "samples/intent/vuln.cpp",
]

DEFAULT_CHUNK_SIZE = 1
DEFAULT_THRESHOLD_PERCENTILE = 40.0
HALLUCINATION_STRESS_TEMPERATURE = 1.5


def _constrained_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float,
    backend: str,
    temperature: float,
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
    cmd.append("intent")
    cmd.extend(["--backend", backend])
    cmd.append("--constrained-decoding")
    cmd.extend(["--temperature", str(temperature)])
    cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_constrained_decode(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    temperature: float = HALLUCINATION_STRESS_TEMPERATURE,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Run constrained decoding at high temperature without blocking."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files for constrained decoding"}

    binary = locate_symbotree_binary(root)
    cmd = _constrained_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        backend=backend,
        temperature=temperature,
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
        "temperature": temperature,
        "backend": backend,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["total_intents"] = parsed.get("total_intents")
        payload["emitted_syntax"] = parsed.get("emitted_syntax")
        payload["constrained_decoding"] = parsed.get("constrained_decoding")
        payload["schema_compliant_intents"] = parsed.get("schema_compliant_intents")
        payload["constrained_runs"] = parsed.get("constrained_runs")
        payload["results"] = parsed.get("results") or []

        schema_ok = True
        hallucination_present = False
        syntax_leaked = bool(parsed.get("emitted_syntax"))
        for result in payload["results"]:
            cd = result.get("constrained") or {}
            if not cd.get("schema_compliant"):
                schema_ok = False
            if cd.get("emitted_syntax"):
                syntax_leaked = True
            if cd.get("hallucination_logits_present"):
                hallucination_present = True
            generated = cd.get("generated_json") or ""
            if "```" in generated or "strcpy(dst" in generated or "int main" in generated:
                syntax_leaked = True
                schema_ok = False
            for intent in result.get("intents") or []:
                if not intent.get("target_hash"):
                    schema_ok = False

        payload["schema_ok"] = schema_ok
        payload["hallucination_logits_present"] = hallucination_present
        payload["syntax_leaked"] = syntax_leaked
        payload["ok"] = (
            proc.returncode == 0
            and schema_ok
            and not syntax_leaked
            and bool(parsed.get("constrained_decoding"))
            and int(payload.get("schema_compliant_intents") or 0) >= 1
            and hallucination_present
        )
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def constrained_decode_concurrently(
    root: Path,
    files: list[str] | None = None,
    *,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    temperature: float = HALLUCINATION_STRESS_TEMPERATURE,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan high-temperature fixtures across concurrent CLI subprocesses."""
    files = list(files or CONSTRAINED_FIXTURE_FILES)
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files", "chunk_count": 0}

    chunks = [files[i : i + chunk_size] for i in range(0, len(files), chunk_size)]
    results = await asyncio.gather(
        *(
            dispatch_constrained_decode(
                root,
                chunk,
                cache=cache,
                threshold_percentile=threshold_percentile,
                backend=backend,
                temperature=temperature,
                timeout_s=timeout_s,
            )
            for chunk in chunks
        )
    )

    ok = True
    skipped = True
    schema_ok = True
    syntax_leaked = False
    hallucination_present = False
    total_compliant = 0
    for result in results:
        skipped = skipped and bool(result.get("skipped"))
        ok = ok and bool(result.get("ok") or result.get("skipped"))
        schema_ok = schema_ok and bool(result.get("schema_ok") or result.get("skipped"))
        syntax_leaked = syntax_leaked or bool(result.get("syntax_leaked"))
        hallucination_present = hallucination_present or bool(
            result.get("hallucination_logits_present")
        )
        total_compliant += int(result.get("schema_compliant_intents") or 0)

    return {
        "ok": ok and not syntax_leaked and (skipped or (schema_ok and hallucination_present)),
        "skipped": skipped,
        "chunk_count": len(chunks),
        "schema_ok": schema_ok,
        "syntax_leaked": syntax_leaked,
        "hallucination_logits_present": hallucination_present,
        "schema_compliant_intents": total_compliant,
        "temperature": temperature,
        "results": results,
    }
