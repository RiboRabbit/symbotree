"""WORLD-4006 fail-closed Hess/NLI on engram STREAM summaries (not an MCP tool).

Mirrors crates/symbotree-daemon/src/engram_meaning.rs.

Default backend: SYMBODOC-3805 exact CACHE content-hash equality
(``content_hash("evidence", text, [])``). Neural NLI is unshipped.

Decision rule τ_hess = exact equality. Admitted iff label == support
(score 1.0). Unknown / contradict / empty / malformed / missing gold /
disabled Hess / required-but-missing NLI → refuse. P(accept|unavailable)=0.

Hamming (WORLD-4004, τ=0 on the identity triple) is a different metric and
remains the PEG emit predicate. This module does not retune PEG_TAU.

Complexity: O(|ε| + |locus_stream|) SHA-256; |ε| ≤ 80 tokens. Not Θ(N).
Hash equality sits inside the 3805 50 ms SMT envelope. Neural NLI p95
200 ms is unshipped and must not claim 50 ms.
"""

from __future__ import annotations

import hashlib
import os
from typing import Any

from .engram_ledger import SUMMARY_TOKEN_CAP, TOKENIZER_ID, approx_cl100k_count

MEANING_TICKET = "WORLD-4006"
MEANING_CLAIM_BOUND = (
    "fail_closed_hess_nli_on_engram_stream_summaries_hamming_emit_unchanged"
)
HESS_BACKEND = "exact_hash_3805"
NLI_BACKEND = "unshipped"
HESS_TAU = "exact_equality"
CONTENT_DOMAIN = b"symbotree/h_node/content/v1"
NLI_P95_MS = 200
MCP_TOOLS_NEW = 0


def _write_field(hasher: Any, data: bytes) -> None:
    hasher.update(len(data).to_bytes(8, "little"))
    hasher.update(data)


def evidence_content_hash(text: str) -> str:
    """CACHE-202 content_hash("evidence", Some(text), []). Matches 3805."""
    h = hashlib.sha256()
    _write_field(h, CONTENT_DOMAIN)
    _write_field(h, b"evidence")
    h.update(b"\x01")
    _write_field(h, text.encode("utf-8"))
    h.update((0).to_bytes(8, "little"))
    return h.hexdigest()


def _hess_enabled() -> bool:
    v = os.environ.get("SYMBOTREE_ENGRAM_HESS", "").strip()
    return v not in ("0", "off", "false", "FALSE")


def _nli_required(require_nli: bool) -> bool:
    if require_nli:
        return True
    v = os.environ.get("SYMBOTREE_ENGRAM_NLI", "").strip()
    return v in ("1", "true", "TRUE", "required")


def _parse_ident(summary: str) -> tuple[str | None, str | None]:
    for line in summary.splitlines():
        t = line.strip()
        if not t.startswith("ident["):
            continue
        rest = t[len("ident[") :].lstrip()
        end = rest.find("]")
        if end < 0:
            return None, "engram_summary_malformed"
        path = rest[:end].strip()
        if path:
            return path, None
    return None, None


def _base(
    *,
    ok: bool = False,
    hess_ok: bool = False,
    meaning_refused: bool = True,
    refuse_code: str | None = None,
    score: float = 0.0,
    hess_label: str = "unknown",
    skipped: bool = False,
    summary_tokens: int = 0,
    nli_ok: bool | None = None,
    nli_runtime: str = "unshipped",
) -> dict[str, Any]:
    return {
        "ok": ok,
        "ticket": MEANING_TICKET,
        "claim_bound": MEANING_CLAIM_BOUND,
        "hess_ok": hess_ok,
        "nli_ok": nli_ok,
        "meaning_refused": meaning_refused,
        "refuse_code": refuse_code,
        "score": score,
        "hess_label": hess_label,
        "hess_backend": HESS_BACKEND,
        "hess_tau": HESS_TAU,
        "nli_runtime": nli_runtime,
        "nli_backend": NLI_BACKEND,
        "skipped": skipped,
        "mcp_tools_new": MCP_TOOLS_NEW,
        "chat_used": False,
        "tokenizer": TOKENIZER_ID,
        "summary_tokens": summary_tokens,
        "schema": "symbotree-world-commit-v1",
    }


def check_engram_meaning(
    summary: str,
    *,
    h_node: str,
    path: str,
    git_sha: str,
    locus_stream: str | None = None,
    gold_content_hash: str | None = None,
    stream_digest_c: str | None = None,
    require_nli: bool = False,
    force_hess_unavailable: bool = False,
) -> dict[str, Any]:
    """Fail-closed Hess check. Never generates a replacement summary."""
    del stream_digest_c  # Hamming identity c; not the Hess metric.
    tokens = approx_cl100k_count(summary)

    def finish(h: dict[str, Any]) -> dict[str, Any]:
        h["summary_tokens"] = tokens
        if _nli_required(require_nli):
            h["nli_ok"] = False
            h["nli_runtime"] = "unavailable"
            h["meaning_refused"] = True
            h["ok"] = False
            if not h.get("refuse_code"):
                h["refuse_code"] = "nli_runtime_unavailable"
        return h

    if not summary.strip():
        return finish(
            _base(
                refuse_code="engram_summary_empty",
                summary_tokens=tokens,
            )
        )
    if tokens > SUMMARY_TOKEN_CAP:
        return finish(_base(refuse_code="engram_summary_over_cap", summary_tokens=tokens))
    ident, mal = _parse_ident(summary)
    if mal:
        return finish(_base(refuse_code=mal, summary_tokens=tokens))
    if ident is not None and ident != path:
        return finish(
            _base(
                refuse_code="engram_off_locus",
                hess_label="contradict",
                summary_tokens=tokens,
            )
        )
    if force_hess_unavailable or not _hess_enabled():
        return finish(
            _base(
                refuse_code="hess_runtime_unavailable",
                skipped=True,
                summary_tokens=tokens,
            )
        )
    gold = (gold_content_hash or "").strip() or (
        evidence_content_hash(locus_stream) if (locus_stream or "").strip() else ""
    )
    if not gold:
        return finish(
            _base(
                refuse_code="hess_gold_unavailable",
                skipped=True,
                summary_tokens=tokens,
            )
        )
    got = evidence_content_hash(summary)
    if got == gold:
        return finish(
            _base(
                ok=True,
                hess_ok=True,
                meaning_refused=False,
                score=1.0,
                hess_label="support",
                summary_tokens=tokens,
            )
        )
    return finish(
        _base(
            refuse_code="engram_meaning_unknown",
            hess_label="unknown",
            summary_tokens=tokens,
        )
    )


def consume_meaning(peg: dict[str, Any], meaning: dict[str, Any]) -> dict[str, Any]:
    """Stamp hess_* onto PEG honesty without changing emit counts or τ."""
    out = dict(peg)
    out["hess_ok"] = meaning.get("hess_ok")
    out["nli_ok"] = meaning.get("nli_ok")
    out["meaning_refused"] = bool(meaning.get("meaning_refused"))
    out["hess_score"] = meaning.get("score")
    out["chat_used"] = False
    out["mcp_tools_new"] = 0
    return out
