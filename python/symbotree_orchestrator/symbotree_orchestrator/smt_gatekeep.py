"""Async ENGINE-402 Z3 SMT structural gatekeeping dispatch.

Fans SurgeryIntent fixtures through `symbotree intent --smt-gate` without
blocking the LangGraph event loop. Covers both the sound accept path and the
malformed risk-check bypass reject path (decoder must not be admitted).
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: ENGINE-402 trade fixture with risk_check + order_execute boundaries.
SMT_ACCEPT_FIXTURE_FILES: list[str] = [
    "samples/intent/trade.cpp",
]

#: Same fixture, exercised with --inject-risk-bypass (malformed LLM intent).
SMT_REJECT_FIXTURE_FILES: list[str] = [
    "samples/intent/trade.cpp",
]

DEFAULT_CHUNK_SIZE = 1
DEFAULT_THRESHOLD_PERCENTILE = 40.0
SMT_VALIDATION_FAILURE = 2


def _smt_command(
    binary: str | None,
    files: list[str],
    *,
    cache: str | None,
    threshold_percentile: float,
    backend: str,
    inject_risk_bypass: bool,
    smt_threads: int | None,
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
    cmd.append("--smt-gate")
    cmd.extend(["--threshold-percentile", str(threshold_percentile)])
    if inject_risk_bypass:
        cmd.append("--inject-risk-bypass")
    if smt_threads is not None:
        cmd.extend(["--smt-threads", str(smt_threads)])
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    cmd.extend(files)
    return cmd


async def dispatch_smt_gatekeep(
    root: Path,
    files: list[str],
    *,
    cache: str | None = None,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    inject_risk_bypass: bool = False,
    smt_threads: int | None = None,
    threads: int | None = None,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Gate SurgeryIntents with Z3 without blocking the caller."""
    if not files:
        return {"ok": True, "skipped": True, "reason": "no files to SMT-gate"}

    binary = locate_symbotree_binary(root)
    cmd = _smt_command(
        binary,
        files,
        cache=cache,
        threshold_percentile=threshold_percentile,
        backend=backend,
        inject_risk_bypass=inject_risk_bypass,
        smt_threads=smt_threads,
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
        "inject_risk_bypass": inject_risk_bypass,
        "threshold_percentile": threshold_percentile,
        "backend": backend,
    }
    try:
        parsed = json.loads(stdout.decode("utf-8", "replace"))
        payload["total_intents"] = parsed.get("total_intents")
        payload["smt_rejected"] = parsed.get("smt_rejected")
        payload["decoder_admitted_intents"] = parsed.get("decoder_admitted_intents")
        payload["smt_gate"] = parsed.get("smt_gate")
        payload["results"] = parsed.get("results") or []

        verdicts: list[str] = []
        decoder_admitted = False
        risk_bypass_flagged = False
        cpu_threaded = False
        for result in payload["results"]:
            gate = result.get("gatekeeping") or {}
            verdict = gate.get("verdict")
            if isinstance(verdict, str):
                verdicts.append(verdict)
            if gate.get("decoder_admitted"):
                decoder_admitted = True
            if gate.get("cpu_threaded"):
                cpu_threaded = True
            for violation in gate.get("violations") or []:
                if isinstance(violation, str) and (
                    "risk_check" in violation or "bypass" in violation
                ):
                    risk_bypass_flagged = True

        payload["verdicts"] = verdicts
        payload["decoder_admitted"] = decoder_admitted
        payload["risk_bypass_flagged"] = risk_bypass_flagged
        payload["cpu_threaded"] = cpu_threaded

        if inject_risk_bypass:
            # DoD reject path: exit 2, rejected verdict, decoder blocked.
            payload["ok"] = (
                proc.returncode == SMT_VALIDATION_FAILURE
                and any(v == "rejected" for v in verdicts)
                and not decoder_admitted
                and risk_bypass_flagged
            )
        else:
            payload["ok"] = (
                proc.returncode == 0
                and any(v == "approved" for v in verdicts)
                and decoder_admitted
                and int(payload.get("smt_rejected") or 0) == 0
            )
    except (json.JSONDecodeError, UnicodeDecodeError):
        payload["stdout"] = stdout.decode("utf-8", "replace")[-4000:]
    return payload


async def smt_gatekeep_concurrently(
    root: Path,
    *,
    accept_files: list[str] | None = None,
    reject_files: list[str] | None = None,
    cache: str | None = None,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    threshold_percentile: float = DEFAULT_THRESHOLD_PERCENTILE,
    backend: str = "mock",
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan accept + reject SMT fixtures across concurrent CLI subprocesses."""
    accept_files = list(accept_files or SMT_ACCEPT_FIXTURE_FILES)
    reject_files = list(reject_files or SMT_REJECT_FIXTURE_FILES)

    accept_chunks = [
        accept_files[i : i + chunk_size] for i in range(0, len(accept_files), chunk_size)
    ] or [[]]
    reject_chunks = [
        reject_files[i : i + chunk_size] for i in range(0, len(reject_files), chunk_size)
    ] or [[]]

    accept_coros = [
        dispatch_smt_gatekeep(
            root,
            chunk,
            cache=cache,
            threshold_percentile=threshold_percentile,
            backend=backend,
            inject_risk_bypass=False,
            timeout_s=timeout_s,
        )
        for chunk in accept_chunks
        if chunk
    ]
    reject_coros = [
        dispatch_smt_gatekeep(
            root,
            chunk,
            cache=cache,
            threshold_percentile=threshold_percentile,
            backend=backend,
            inject_risk_bypass=True,
            timeout_s=timeout_s,
        )
        for chunk in reject_chunks
        if chunk
    ]

    accept_results, reject_results = await asyncio.gather(
        asyncio.gather(*accept_coros) if accept_coros else asyncio.sleep(0, result=[]),
        asyncio.gather(*reject_coros) if reject_coros else asyncio.sleep(0, result=[]),
    )

    accept_ok = (
        all(bool(r.get("ok") or r.get("skipped")) for r in accept_results)
        if accept_results
        else True
    )
    reject_ok = (
        all(bool(r.get("ok") or r.get("skipped")) for r in reject_results)
        if reject_results
        else True
    )
    skipped = (not accept_results and not reject_results) or (
        all(bool(r.get("skipped")) for r in accept_results + reject_results)
    )
    has_accept = any(bool(r.get("decoder_admitted")) for r in accept_results)
    has_reject = any(bool(r.get("risk_bypass_flagged")) for r in reject_results)

    return {
        "ok": (
            skipped
            or (accept_ok and reject_ok and (has_accept or skipped) and (has_reject or skipped))
        ),
        "skipped": skipped,
        "chunk_count": len(accept_coros) + len(reject_coros),
        "accept_ok": accept_ok,
        "reject_ok": reject_ok,
        "has_accept": has_accept,
        "has_reject": has_reject,
        "accept_results": accept_results,
        "reject_results": reject_results,
    }
