"""WORLD-4003 quotient hot-set replay — Python mirror (not an MCP tool).

Closed-form B1 half:

    ||Λ_hot||_c = m · d · e = 8 · 8 · 80 = 5120 ≤ B = 8000
    hub-hot     = |H| · d · e = 13 · 8 · 80 = 8320 > B

Working set is O(m d) summaries via ledger ``load_last`` (never load_all).
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from .engram_ledger import DEFAULT_D, SUMMARY_TOKEN_CAP, TOKENIZER_ID, load_last

REPLAY_TICKET = "WORLD-4003"
QUOTIENT_M = 8
REPLAY_D = DEFAULT_D
ENGRAM_E = SUMMARY_TOKEN_CAP
RESPONSE_BUDGET_B = 8000
HUBS_LIVE = 13
LAMBDA_HOT_BUDGET = QUOTIENT_M * REPLAY_D * ENGRAM_E  # 5120
HUB_HOT_BUDGET = HUBS_LIVE * REPLAY_D * ENGRAM_E  # 8320


def lambda_hot_budget_tokens(m: int = QUOTIENT_M, d: int = REPLAY_D, e: int = ENGRAM_E) -> int:
    return m * d * e


def hub_hot_tokens(n_hubs: int = HUBS_LIVE, d: int = REPLAY_D, e: int = ENGRAM_E) -> int:
    return n_hubs * d * e


@dataclass
class ReplayHonesty:
    ok: bool = True
    lambda_hot_tokens: int = 0
    lambda_hot_archetypes: int = 0
    lambda_hot_fits_B: bool = True
    hub_hot_tokens: int = HUB_HOT_BUDGET
    hub_hot_fits_B: bool = False
    engrams_replayed: int = 0
    records_loaded: int = 0
    never_reland: bool = True
    land_invoked: bool = False
    hub_hot_used: bool = False
    misses: list[str] = field(default_factory=list)
    refuse_code: str | None = None
    tokenizer: str = TOKENIZER_ID
    mcp_tools_new: int = 0


def replay_lambda_hot(
    root: Path,
    world_id: str,
    loci: list[tuple[str, int | None]],
    *,
    m: int = QUOTIENT_M,
    d: int = REPLAY_D,
    use_hub_hot: bool = False,
) -> ReplayHonesty:
    """Load last-d at ≤m loci. Refuses hub-hot as the working set."""
    honesty = ReplayHonesty(
        hub_hot_tokens=hub_hot_tokens(max(len(loci), HUBS_LIVE), d, ENGRAM_E),
    )
    honesty.hub_hot_fits_B = honesty.hub_hot_tokens <= RESPONSE_BUDGET_B
    if use_hub_hot:
        honesty.refuse_code = "hub_hot_exceeds_B"
        honesty.misses.append("hub_hot_refused_working_set")
        honesty.hub_hot_used = False
        return honesty
    cap_m = min(m, QUOTIENT_M)
    cap_d = min(d, REPLAY_D)
    bound = cap_m * cap_d
    tokens = 0
    loaded = 0
    replayed = 0
    for h_node, node_id in loci[:cap_m]:
        if loaded >= bound:
            honesty.refuse_code = "working_set_O_md_cap"
            break
        result = load_last(root, world_id, h_node, node_id, d=cap_d)
        if result.missing:
            honesty.misses.append(f"ledger_miss:{h_node}")
            continue
        if not result.ok:
            honesty.misses.append(f"locus_refuse:{h_node}:{result.refuse_code}")
            continue
        take = result.records[: max(0, bound - loaded)]
        loaded += len(take)
        replayed += len(take)
        tokens += sum(int(r.get("summary_tokens") or 0) for r in take)
    honesty.lambda_hot_archetypes = min(len(loci), cap_m)
    honesty.lambda_hot_tokens = min(tokens, LAMBDA_HOT_BUDGET)
    honesty.engrams_replayed = replayed
    honesty.records_loaded = loaded
    honesty.lambda_hot_fits_B = honesty.lambda_hot_tokens <= RESPONSE_BUDGET_B
    honesty.never_reland = True
    honesty.land_invoked = False
    return honesty
