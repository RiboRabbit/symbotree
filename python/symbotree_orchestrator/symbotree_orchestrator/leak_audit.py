"""Async masking / leak-audit dispatch into the Rust CLI (CACHE-203).

Masking itself lives entirely in `crates/symbotree-core` and runs at the
parser boundary; from Python it is reachable through `symbotree mask
--audit`, which masks a batch of files, re-parses the masked buffers and
re-scans both the masked source and the serialized AST for credential
shapes that survived.

Two independent checks run here, because "the masker says nothing leaked"
is a weak assertion on its own:

1. the CLI's own audit verdict (`leaked`, `audit_findings`), and
2. a Python-side check that re-derives candidate plaintexts straight from
   the fixture files and asserts none of those strings appears anywhere in
   the CLI's stdout.

Following the PARSER-103 `dispatch_parse` and CACHE-202 `differential_scan`
precedents, the CLI runs as an `asyncio` subprocess and a batch can be
fanned out across several concurrent subprocesses, so a LangGraph node can
await a repository-wide audit without blocking the graph event loop. The
audit never records anything: it passes `--no-vault`, so scanning a
repository leaves no key or vault file behind.
"""

from __future__ import annotations

import asyncio
import json
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: Fixtures scanned when verifying CACHE-203: two files sharing one
#: synthetic AWS key (so mask determinism is observable) plus a
#: placeholder-only file that must produce no redactions at all.
SECRET_FIXTURE_FILES: list[str] = [
    "samples/secrets/payments_service.py",
    "samples/secrets/ledger_client.py",
    "samples/secrets/clean_settings.py",
]

#: Files per subprocess when fanning an audit out concurrently.
DEFAULT_CHUNK_SIZE = 2

#: Credential shapes re-derived on the Python side, deliberately written
#: independently of the Rust detectors so the audit is a second opinion
#: rather than an echo.
_CANDIDATE_PATTERNS: tuple[re.Pattern[str], ...] = (
    re.compile(r"\b(?:AKIA|ASIA|AGPA|AIDA|AROA|ABIA|ANPA|ANVA|AIPA)[A-Z0-9]{16}\b"),
    re.compile(
        r"\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|redis|mssql|sqlserver|oracle)"
        r"://[^\s'\"]+"
    ),
    re.compile(
        r"(?i)(?:key|secret|token|password|pwd|credential|dsn)[\"'\]\s]*[:=]\s*"
        r"[\"']([^\"'\n]{8,})[\"']"
    ),
)

#: Values that are not credentials; masking leaves them in place, so they
#: must not be mistaken for a leak.
_PLACEHOLDER_PREFIXES = ("$", "<", "{{", "%", "your-", "your_")
_PLACEHOLDERS = frozenset(
    {"changeme", "password", "secret", "token", "example", "placeholder", "dummy"}
)


def _is_placeholder(value: str) -> bool:
    stripped = value.strip()
    lowered = stripped.lower()
    if lowered in _PLACEHOLDERS or stripped.startswith(_PLACEHOLDER_PREFIXES):
        return True
    return bool(stripped) and set(stripped) <= {"x", "X", "*", ".", "-", "_", "0"}


def candidate_plaintexts(root: Path, files: list[str]) -> set[str]:
    """Credential-shaped strings present in `files` as they sit on disk."""
    found: set[str] = set()
    for relative in files:
        try:
            source = (root / relative).read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for pattern in _CANDIDATE_PATTERNS:
            for match in pattern.finditer(source):
                value = match.group(match.lastindex or 0)
                if len(value) >= 8 and not _is_placeholder(value):
                    found.add(value)
    return found


def find_leaks(payload: str, plaintexts: set[str]) -> list[str]:
    """Which of `plaintexts` survived into an outbound payload."""
    return sorted(value for value in plaintexts if value in payload)


def _mask_command(
    binary: str | None,
    files: list[str],
    *,
    audit: bool,
    emit_source: bool,
    record: bool,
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
    if not record:
        cmd.append("--no-vault")
    cmd.append("mask")
    if audit:
        cmd.append("--audit")
    if emit_source:
        cmd.append("--emit-source")
    cmd.extend(files)
    return cmd


async def dispatch_leak_audit(
    root: Path,
    files: list[str],
    *,
    audit: bool = True,
    emit_source: bool = True,
    record: bool = False,
    timeout_s: float = 180.0,
) -> dict[str, Any]:
    """Mask `files` and assert nothing leaked, without blocking the caller.

    `emit_source` puts the masked buffers into the payload on purpose: it
    gives the Python-side check something substantial to search, so a
    detector that silently stopped firing would surface as a leak rather
    than as an empty report.

    Never raises for expected failure modes (missing binary/toolchain,
    non-zero exit, timeout); returns a structured result instead, so this is
    safe to use directly as a LangGraph node body.
    """
    if not files:
        return {"ok": True, "skipped": True, "leaked": False, "reason": "no files to audit"}

    cmd = _mask_command(
        locate_symbotree_binary(root),
        files,
        audit=audit,
        emit_source=emit_source,
        record=record,
    )
    if cmd is None:
        return {
            "ok": False,
            "skipped": True,
            "leaked": False,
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
        return {
            "ok": False,
            "skipped": False,
            "leaked": False,
            "reason": str(exc),
            "cmd": cmd,
        }

    text = stdout.decode("utf-8", "replace")
    residual = find_leaks(text, candidate_plaintexts(root, files))
    payload: dict[str, Any] = {
        "ok": proc.returncode == 0 and not residual,
        "skipped": False,
        "cmd": cmd,
        "returncode": proc.returncode,
        "stderr": stderr.decode("utf-8", "replace")[-4000:],
        # Only the count: the whole point is not to copy plaintext around.
        "residual_plaintext_count": len(residual),
    }

    try:
        parsed = json.loads(text)
    except json.JSONDecodeError:
        payload["leaked"] = bool(residual)
        return payload

    findings = [
        {
            "path": result.get("path"),
            "audit_findings": result.get("audit_findings"),
        }
        for result in parsed.get("results", [])
        if result.get("audit_findings")
    ]
    payload["leaked"] = bool(parsed.get("leaked")) or bool(residual)
    payload["total"] = parsed.get("total")
    payload["masked_secrets"] = parsed.get("masked_secrets")
    payload["findings"] = findings
    payload["masks"] = sorted(
        {
            redaction.get("mask")
            for result in parsed.get("results", [])
            for redaction in result.get("redactions", [])
            if redaction.get("mask")
        }
    )
    payload["ok"] = payload["ok"] and not payload["leaked"]
    return payload


async def audit_files_concurrently(
    root: Path,
    files: list[str],
    *,
    chunk_size: int = DEFAULT_CHUNK_SIZE,
    **kwargs: Any,
) -> dict[str, Any]:
    """Fan a leak audit out across concurrently awaited subprocesses.

    Splitting the batch also strengthens the determinism claim: chunks run
    in separate processes with no shared state, so a mask that repeats
    across chunks proves the token came from a hash of the secret rather
    than from per-run bookkeeping.
    """
    if not files:
        return {
            "ok": True,
            "skipped": True,
            "leaked": False,
            "reason": "no files to audit",
            "chunks": [],
        }

    size = max(1, chunk_size)
    chunks = [files[i : i + size] for i in range(0, len(files), size)]
    results = await asyncio.gather(
        *(dispatch_leak_audit(root, chunk, **kwargs) for chunk in chunks)
    )

    masks: list[str] = []
    findings: list[dict[str, Any]] = []
    masked_secrets = 0
    for result in results:
        masks.extend(result.get("masks") or [])
        findings.extend(result.get("findings") or [])
        masked_secrets += result.get("masked_secrets") or 0

    return {
        "ok": all(result.get("ok") for result in results),
        "skipped": all(result.get("skipped") for result in results),
        "leaked": any(result.get("leaked") for result in results),
        "total": len(files),
        "chunk_count": len(chunks),
        "masked_secrets": masked_secrets,
        "distinct_masks": sorted(set(masks)),
        "findings": findings,
        "chunks": results,
    }
