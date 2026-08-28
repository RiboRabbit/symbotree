"""WORLD-4002 site engram ledger — Python mirror (library, not an MCP tool).

Reads the per-locus JSON tree written by the Rust daemon:

    .symbotree/world/<world_id>/engrams/<H_node>/<node_id|na>/<seq>.json

Does not store source bytes. Tokenizer is STREAM-304 ``approx_cl100k_offline``.
"""

from __future__ import annotations

import hashlib
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

ENGRAM_TICKET = "WORLD-4002"
ENGRAM_SCHEMA = "symbotree-site-engram-v1"
SUMMARY_TOKEN_CAP = 80
TOKENIZER_ID = "approx_cl100k_offline"
GENESIS_PARENT_H = "0" * 64
DEFAULT_D = 8
FORBIDDEN_SOURCE_KEYS = ("source", "source_bytes", "diff", "diff_hunks", "hunk")


def approx_cl100k_count(text: str) -> int:
    """Match crates/symbotree-stream ApproxCl100kTokenizer::count."""
    tokens = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch.isspace():
            i += 1
            continue
        if ch.isalnum() or ch == "_":
            i += 1
            while i < n and (text[i].isalnum() or text[i] == "_"):
                i += 1
            tokens += 1
        else:
            tokens += 1
            i += 1
    return tokens


def hash_engram(parent_h: str, h_node: str, summary: str, git_sha: str) -> str:
    h = hashlib.sha256()
    h.update(parent_h.encode())
    h.update(b"||")
    h.update(h_node.encode())
    h.update(b"||")
    h.update(summary.encode())
    h.update(b"||")
    h.update(git_sha.encode())
    return h.hexdigest()


def summarize_surgery(kind: str, target_name: str, path: str) -> tuple[str, int, bool]:
    raw = f"op[ {kind}]\ncall[ {target_name}]\nident[ {path}]\n"
    return clamp_summary(raw, SUMMARY_TOKEN_CAP)


def clamp_summary(text: str, cap: int = SUMMARY_TOKEN_CAP) -> tuple[str, int, bool]:
    n = approx_cl100k_count(text)
    if n <= cap:
        return text, n, False
    marker = "\nident[ truncated]"
    budget = max(1, cap - approx_cl100k_count(marker))
    lo, hi = 0, len(text)
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if approx_cl100k_count(text[:mid]) <= budget:
            lo = mid
        else:
            hi = mid - 1
    out = text[:lo] + marker
    while approx_cl100k_count(out) > cap and out:
        out = out[:-1]
    return out, approx_cl100k_count(out), True


def _sanitize_world_id(world_id: str) -> str:
    return "".join(
        c if (c.isalnum() or c in "-_.") else "_" for c in (world_id or "")
    )


def _sanitize(h: str) -> str:
    trimmed = (h or "").strip() or "unknown"
    return "".join(
        c.lower() if (c.isalnum() or c in "-_") else "_" for c in trimmed[:128]
    )


def locus_dir(root: Path, world_id: str, h_node: str, node_id: int | None = None) -> Path:
    key = str(node_id) if node_id is not None else "na"
    safe = _sanitize_world_id(world_id)
    return Path(root) / ".symbotree" / "world" / safe / "engrams" / _sanitize(h_node) / key


@dataclass
class LoadLastResult:
    ok: bool
    records: list[dict[str, Any]]
    missing: bool
    refuse_code: str | None
    reason: str
    stored_source_bytes: int = 0


def load_last(
    root: Path,
    world_id: str,
    h_node: str,
    node_id: int | None = None,
    d: int = DEFAULT_D,
) -> LoadLastResult:
    """Last *d* engrams, oldest-first. Missing dir → empty honesty, not an exception."""
    directory = locus_dir(root, world_id, h_node, node_id)
    if not directory.is_dir():
        return LoadLastResult(
            ok=True,
            records=[],
            missing=True,
            refuse_code=None,
            reason="engram_ledger_absent",
        )
    head_path = directory / "HEAD.json"
    if not head_path.is_file():
        return LoadLastResult(
            ok=True,
            records=[],
            missing=True,
            refuse_code=None,
            reason="engram_ledger_empty",
        )
    try:
        head = json.loads(head_path.read_text())
    except json.JSONDecodeError as exc:
        return LoadLastResult(
            ok=False,
            records=[],
            missing=False,
            refuse_code="engram_corrupt",
            reason=f"engram_corrupt HEAD: {exc}",
        )
    seq = int(head.get("seq") or 0)
    if seq <= 0:
        return LoadLastResult(
            ok=True, records=[], missing=True, refuse_code=None, reason="engram_ledger_empty"
        )
    cap = d if d > 0 else DEFAULT_D
    start = max(1, seq - cap + 1)
    records: list[dict[str, Any]] = []
    for s in range(start, seq + 1):
        p = directory / f"{s}.json"
        try:
            rec = json.loads(p.read_text())
        except (OSError, json.JSONDecodeError) as exc:
            return LoadLastResult(
                ok=False,
                records=records,
                missing=False,
                refuse_code="engram_corrupt",
                reason=f"engram_corrupt {p}: {exc}",
            )
        for key in FORBIDDEN_SOURCE_KEYS:
            val = rec.get(key)
            if val:
                return LoadLastResult(
                    ok=False,
                    records=records,
                    missing=False,
                    refuse_code="engram_source_bytes_forbidden",
                    reason=f"engram must not store {key}",
                )
        expected = hash_engram(
            rec.get("parent_h", ""),
            rec.get("H_node", ""),
            rec.get("summary_stream", ""),
            rec.get("git_sha", ""),
        )
        if expected != rec.get("H(ε)"):
            return LoadLastResult(
                ok=False,
                records=records,
                missing=False,
                refuse_code="engram_hash_mismatch",
                reason=f"H(ε) mismatch seq={s}",
            )
        records.append(rec)
    return LoadLastResult(
        ok=True,
        records=records,
        missing=False,
        refuse_code=None,
        reason="loaded",
        stored_source_bytes=0,
    )
