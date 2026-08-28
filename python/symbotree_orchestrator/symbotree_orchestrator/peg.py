"""WORLD-4004 Prediction-Error Gossip — Python mirror (not an MCP tool).

Closed form (WORLD-4001; constants frozen in bref_estimator):

    C_chat(K) = K(K-1)m, m=400
    E[C_PEG(K)] = K · p · s · e, p=0.25, s=4, e=80

K=4: 320/4800 = 0.0667 ≤ 1/K = 0.25
K=8: 640/22400 = 0.0286 ≤ 1/K = 0.125

Do not retune bref_estimator constants. Chat is not the team protocol.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

from .bref_estimator import (
    CHAT_MSG_TOKENS,
    ENGRAM_TOKENS,
    SURPRISE_P,
    TOUCHED_SITES,
    c_chat,
    c_peg,
    wall_clock_with_comm,
)
from .engram_ledger import TOKENIZER_ID, approx_cl100k_count

PEG_TICKET = "WORLD-4004"
PEG_TAU = 0  # frozen Hamming threshold; not COGARCH-3511 adaptive τ
WATCH_CAP = 8 * 8  # m*d = 64
MCP_TOOLS_NEW = 0


def residue_stream(tag: str, e: int = ENGRAM_TOKENS) -> str:
    parts = ["op[peg]", f"ident[{tag}]"]
    i = 0
    while True:
        s = " ".join(parts)
        n = approx_cl100k_count(s)
        if n == e:
            return s
        if n > e:
            parts.pop()
            s = " ".join(parts)
            while approx_cl100k_count(s) < e:
                s += " x"
            return s
        parts.append(f"tok{i}")
        i += 1
        if i > e * 4:
            return s


def surprise_distance(live: dict[str, str], pred: dict[str, str] | None) -> int:
    """Hamming on (H_node, content_hash, H(ε)). First observation d=0 (sets prior)."""
    if pred is None:
        return 0
    d = 0
    if live.get("h_node") != pred.get("h_node"):
        d += 1
    if live.get("content_hash") != pred.get("content_hash"):
        d += 1
    if live.get("h_eps") != pred.get("h_eps"):
        d += 1
    return d


def emit_law(live: dict[str, Any], pred: dict[str, Any] | None, tau: int = PEG_TAU) -> bool:
    dist = surprise_distance(live, pred)
    new_eps = (live.get("seq", 0) > pred.get("seq", 0)) if pred else live.get("seq", 0) >= 1
    return dist > tau or bool(new_eps)


def refuse_chat_protocol() -> dict[str, Any]:
    return {
        "ok": False,
        "chat_used": False,
        "refuse_code": "chat_protocol_forbidden",
        "mcp_tools_new": MCP_TOOLS_NEW,
        "c_chat_k8": c_chat(8, CHAT_MSG_TOKENS),
    }


def predict_all() -> dict[str, Any]:
    return {
        "ok": False,
        "refuse_code": "predict_all_refused",
        "watch_cap": WATCH_CAP,
        "chat_used": False,
    }


def b4_gate(k: int) -> dict[str, Any]:
    chat = c_chat(k, CHAT_MSG_TOKENS)
    peg = c_peg(k, SURPRISE_P, TOUCHED_SITES, ENGRAM_TOKENS)
    return {
        "k": k,
        "c_chat": chat,
        "e_peg": peg,
        "ratio": peg / chat if chat else 0.0,
        "one_over_k": 1.0 / k,
        "pass": peg / chat <= 1.0 / k + 1e-12,
        "chat_used": False,
    }


def p1_w6_honesty() -> dict[str, Any]:
    wc = wall_clock_with_comm(8, c_peg(8, 1.0, TOUCHED_SITES, ENGRAM_TOKENS))
    return {
        "wall_clock": wc["wall_clock"],
        "bound_0_6K": wc["bound_0_6K"],
        "meets_0_6K": wc["meets_0_6K"],
        "chat_used": False,
        "expected_t": 17.12,
    }


@dataclass
class PegHonesty:
    ok: bool = True
    peg_emitted: int = 0
    peg_tokens: int = 0
    peg_tau: int = PEG_TAU
    peg_surprise_p: float = SURPRISE_P
    chat_used: bool = False
    mcp_tools_new: int = MCP_TOOLS_NEW
    never_reland: bool = True
    peg_focus_hints: list[str] = field(default_factory=list)
    tokenizer: str = TOKENIZER_ID
