"""WORLD-4000 Budgeted Repo Engram Field (BREF) estimator.

Phase 0 proof surface: closed-form token / communication / Amdahl bounds
plus a seeded Monte Carlo of Prediction-Error Gossip (PEG) vs all-to-all
chat. Not a new MCP tool. Does not dump a repo. Does not mutate source.

Pinned constants come from committed evidence (CTXPACK-1802, WORLD-3606,
AGENT-3701) and one live land/roam on 2026-08-28. Live byte counts are
recorded separately and must stay within the stated tolerance.
"""

from __future__ import annotations

import json
import math
import random
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import repo_root_from

TICKET = "WORLD-4000"
ADR_TICKET = "WORLD-4001"
CLAIM_BOUND = (
    "working_set_coverage_under_B_not_omniscience_and_peg_linear_not_chat_quadratic"
)
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)

# CTXPACK-1802 r00_payments_ledger: 4754 bytes → 1353 approx_cl100k tokens.
BYTES_PER_TOKEN = 4754.0 / 1353.0
STREAM_REDUCTION = 0.8933364183248496
SESSION_REDUCTION = 0.49305608256811106
SCHEMA_PREFIX_TOKENS = 1941
BREAK_EVEN_TURN = 4
RESPONSE_BUDGET_B = 8000

# Live land 2026-08-28 world-4000-bref (private-plane, tip 13f32ea).
LAND_TOKENS_LIVE = 1712
ROAM_HORIZON_TOKENS = 1697
CONTINENTS_LIVE = 12
HUBS_LIVE = 13
QUOTIENT_M = 8
LAND_STAR_OVER_B_3302 = 0.2457
PATCH_OVER_B_3305 = 0.00125

# AGENT-3701 / COGARCH-3525 frozen J.
ALPHA = 1.0
BETA = 50.0
GAMMA = 200.0
J_NAIVE = 1900.0
J_OPT = 220.0
JOB_A_GAMMA = 8.64

# WORLD-3606 fixture (stated work-unit model, not live wall-clock).
W6_K2_LEASED = 12.0
W6_K2_SOLO = 20.0
W6_K4_LEASED = 12.0
W6_K4_SOLO = 40.0
W6_K2_J_REDUCTION = 0.6579435783221974
W6_K4_J_REDUCTION = 0.6053266518188567
W6_EFFICIENCY = 0.6
WORK_UNITS_PER_AGENT = 10.0
STRAGGLER_OVERHEAD = 2.0  # leased wall-clock 12 vs max=10

# PEG / chat defaults (stated; Phase 0 estimator, not a live swarm).
CHAT_MSG_TOKENS = 400
ENGRAM_TOKENS = 80
GIT_COMMIT_EQUIV_TOKENS = 400
TOUCHED_SITES = 4
SURPRISE_P = 0.25
COMM_BANDWIDTH_TOKENS_PER_UNIT = 500.0
MC_ROUNDS = 2000
MC_SEED = 4000

# Pinned rust+python source bytes measured 2026-09-13 on tip with Phase 52 charter.
PINNED_SOURCE_BYTES = 8_600_878
LIVE_BYTES_TOLERANCE = 0.20


def raw_tokens_from_bytes(nbytes: int, bytes_per_token: float = BYTES_PER_TOKEN) -> float:
    return nbytes / bytes_per_token


def packed_tokens(raw: float, reduction: float = STREAM_REDUCTION) -> float:
    """STREAM-304 ranked body size after measured file reduction."""
    return raw * (1.0 - reduction)


def dump_calls_needed(packed: float, budget: int = RESPONSE_BUDGET_B) -> float:
    return packed / float(budget)


def land_over_budget(land_tokens: int = LAND_TOKENS_LIVE, budget: int = RESPONSE_BUDGET_B) -> float:
    return land_tokens / float(budget)


def c_chat(k: int, m: int = CHAT_MSG_TOKENS) -> int:
    """All-to-all team chat tokens per round: K(K-1)m."""
    if k < 2:
        return 0
    return k * (k - 1) * m


def c_peg(
    k: int,
    surprise_p: float = SURPRISE_P,
    touched: int = TOUCHED_SITES,
    engram: int = ENGRAM_TOKENS,
) -> float:
    """Expected PEG tokens per round: K · (p · touched) · e.

    Write is site-addressed (stigmergy). Peers pull on demand; this bound
    counts writes. Worst case p=1.
    """
    return k * surprise_p * touched * engram


def c_peg_worst(
    k: int, touched: int = TOUCHED_SITES, engram: int = ENGRAM_TOKENS
) -> int:
    return k * touched * engram


def wall_clock_with_comm(
    k: int,
    comm_tokens: float,
    work_units: float = WORK_UNITS_PER_AGENT,
    straggler: float = STRAGGLER_OVERHEAD,
    bandwidth: float = COMM_BANDWIDTH_TOKENS_PER_UNIT,
) -> dict[str, float]:
    """Amdahl + communication.

    solo = k * work_units (sequential equal partitions, WORLD-3606 model).
    compute_parallel = work_units + straggler (max + measured overhead).
    T(K) = compute_parallel + comm_tokens / bandwidth.
    """
    solo = k * work_units
    compute = work_units + straggler
    t_comm = comm_tokens / bandwidth
    t = compute + t_comm
    bound_06 = solo / (W6_EFFICIENCY * k) if k else float("inf")
    bound_05 = solo / (0.5 * k) if k else float("inf")
    return {
        "k": float(k),
        "solo": solo,
        "compute_parallel": compute,
        "comm_tokens": float(comm_tokens),
        "t_comm_units": t_comm,
        "wall_clock": t,
        "speedup": (solo / t) if t else 0.0,
        "bound_0_6K": bound_06,
        "meets_0_6K": t <= bound_06 + 1e-9,
        "bound_0_5K": bound_05,
        "meets_0_5K": t <= bound_05 + 1e-9,
        "beats_solo": t < solo,
    }


def crossover_k_chat_exceeds_solo(
    k_max: int = 32,
    m: int = CHAT_MSG_TOKENS,
    work_units: float = WORK_UNITS_PER_AGENT,
    straggler: float = STRAGGLER_OVERHEAD,
    bandwidth: float = COMM_BANDWIDTH_TOKENS_PER_UNIT,
) -> int | None:
    """Smallest K≥2 where chat wall-clock exceeds sequential solo."""
    for k in range(2, k_max + 1):
        t = wall_clock_with_comm(k, c_chat(k, m), work_units, straggler, bandwidth)
        if t["wall_clock"] > t["solo"]:
            return k
    return None


def surprise_p_max_for_bound(
    k: int,
    efficiency: float = W6_EFFICIENCY,
    touched: int = TOUCHED_SITES,
    engram: int = ENGRAM_TOKENS,
    work_units: float = WORK_UNITS_PER_AGENT,
    straggler: float = STRAGGLER_OVERHEAD,
    bandwidth: float = COMM_BANDWIDTH_TOKENS_PER_UNIT,
) -> float:
    """Largest p such that PEG still meets solo/(efficiency·K).

    12 + (K p touched e)/bandwidth ≤ k*work_units / (efficiency k)
    p ≤ (bound - compute) * bandwidth / (K touched e)
    """
    solo = k * work_units
    compute = work_units + straggler
    bound = solo / (efficiency * k)
    slack = bound - compute
    denom = k * touched * engram
    if slack <= 0 or denom <= 0:
        return 0.0
    return min(1.0, slack * bandwidth / denom)


def simulate_peg_vs_chat(
    k: int,
    rounds: int = MC_ROUNDS,
    seed: int = MC_SEED,
    surprise_p: float = SURPRISE_P,
    touched: int = TOUCHED_SITES,
    engram: int = ENGRAM_TOKENS,
    m: int = CHAT_MSG_TOKENS,
) -> dict[str, Any]:
    rng = random.Random(seed + k)
    peg_samples: list[float] = []
    for _ in range(rounds):
        total = 0.0
        for _agent in range(k):
            surprising = sum(1 for _ in range(touched) if rng.random() < surprise_p)
            total += surprising * engram
        peg_samples.append(total)
    mean_peg = sum(peg_samples) / rounds
    var = sum((x - mean_peg) ** 2 for x in peg_samples) / rounds
    chat = float(c_chat(k, m))
    return {
        "k": k,
        "rounds": rounds,
        "seed": seed + k,
        "surprise_p": surprise_p,
        "mean_peg": mean_peg,
        "std_peg": math.sqrt(var),
        "closed_form_e_peg": c_peg(k, surprise_p, touched, engram),
        "chat": chat,
        "mean_ratio_chat_over_peg": (chat / mean_peg) if mean_peg else float("inf"),
        "p95_peg": sorted(peg_samples)[int(0.95 * (rounds - 1))],
    }


@dataclass(frozen=True)
class AttentionLaw:
    source_bytes: int
    raw_tokens: float
    packed_tokens: float
    dump_calls_at_B: float
    land_tokens: int
    land_over_B: float
    raw_over_land: float
    packed_over_land: float
    packed_over_B: float


def attention_law(source_bytes: int = PINNED_SOURCE_BYTES) -> AttentionLaw:
    raw = raw_tokens_from_bytes(source_bytes)
    packed = packed_tokens(raw)
    land = LAND_TOKENS_LIVE
    return AttentionLaw(
        source_bytes=source_bytes,
        raw_tokens=raw,
        packed_tokens=packed,
        dump_calls_at_B=dump_calls_needed(packed),
        land_tokens=land,
        land_over_B=land_over_budget(land),
        raw_over_land=raw / land,
        packed_over_land=packed / land,
        packed_over_B=packed / float(RESPONSE_BUDGET_B),
    )


def measure_source_bytes(root: Path | None = None) -> int:
    """Count rust+python bytes excluding target / git / pycache. O(#files)."""
    root = root or repo_root_from(Path(__file__))
    total = 0
    skip_parts = {"target", ".git", "__pycache__", "node_modules", ".symbotree"}
    for path in root.rglob("*"):
        if not path.is_file():
            continue
        if path.suffix not in {".rs", ".py"}:
            continue
        if any(part in skip_parts for part in path.parts):
            continue
        try:
            total += path.stat().st_size
        except OSError:
            continue
    return total


def quotient_engram_space(
    hubs: int = HUBS_LIVE,
    m: int = QUOTIENT_M,
    depth: int = 8,
    engram: int = ENGRAM_TOKENS,
) -> dict[str, Any]:
    """Hot working-set of engrams: O(m · depth · e) vs O(hubs · depth · e).

    Disk ledger may still store per-hub history; Evict_B holds the quotient.
    """
    hot_quotient = m * depth * engram
    hot_hub = hubs * depth * engram
    return {
        "hubs": hubs,
        "quotient_m": m,
        "depth": depth,
        "engram_tokens": engram,
        "hot_quotient_tokens": hot_quotient,
        "hot_hub_tokens": hot_hub,
        "fits_B_quotient": hot_quotient <= RESPONSE_BUDGET_B,
        "fits_B_hub": hot_hub <= RESPONSE_BUDGET_B,
        "complexity_hot": "O(m depth)",
        "complexity_disk": "O(hubs depth) append-only",
        "complexity_lookup": "O(1) expected by H_node",
    }


def emit_evidence(
    source_bytes: int | None = None,
    live_bytes: int | None = None,
) -> dict[str, Any]:
    pinned = attention_law(PINNED_SOURCE_BYTES)
    measured_bytes = source_bytes if source_bytes is not None else live_bytes
    live_law = attention_law(measured_bytes) if measured_bytes is not None else None
    ks = (2, 4, 8)
    chat_rows = {
        str(k): wall_clock_with_comm(k, c_chat(k)) for k in ks
    }
    peg_e_rows = {
        str(k): wall_clock_with_comm(k, c_peg(k)) for k in ks
    }
    peg_worst_rows = {
        str(k): wall_clock_with_comm(k, float(c_peg_worst(k))) for k in ks
    }
    mc = {str(k): simulate_peg_vs_chat(k) for k in ks}
    qef = quotient_engram_space()
    p_max_k8 = surprise_p_max_for_bound(8)
    xover = crossover_k_chat_exceeds_solo()
    j_gamma = J_NAIVE / J_OPT
    return {
        "ticket": TICKET,
        "adr": ADR_TICKET,
        "claim_bound": CLAIM_BOUND,
        "mcp_tools_new": 0,
        "new_pack_context_modes": 0,
        "maturity_sha256": MATURITY_SHA256_PIN,
        "maturity_content_hash": MATURITY_CONTENT_HASH,
        "constants": {
            "bytes_per_token": BYTES_PER_TOKEN,
            "bytes_per_token_source": "CTXPACK-1802 r00 4754/1353",
            "stream_reduction": STREAM_REDUCTION,
            "session_reduction": SESSION_REDUCTION,
            "schema_prefix_tokens": SCHEMA_PREFIX_TOKENS,
            "break_even_turn": BREAK_EVEN_TURN,
            "B": RESPONSE_BUDGET_B,
            "land_tokens_live": LAND_TOKENS_LIVE,
            "roam_horizon_tokens": ROAM_HORIZON_TOKENS,
            "continents": CONTINENTS_LIVE,
            "hubs": HUBS_LIVE,
            "quotient_m": QUOTIENT_M,
            "J": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA, "naive": J_NAIVE, "opt": J_OPT},
            "job_a_gamma": JOB_A_GAMMA,
            "w6": {
                "k2": {"leased": W6_K2_LEASED, "solo": W6_K2_SOLO, "j_reduction": W6_K2_J_REDUCTION},
                "k4": {"leased": W6_K4_LEASED, "solo": W6_K4_SOLO, "j_reduction": W6_K4_J_REDUCTION},
                "efficiency": W6_EFFICIENCY,
            },
            "peg": {
                "chat_msg_tokens": CHAT_MSG_TOKENS,
                "engram_tokens": ENGRAM_TOKENS,
                "git_commit_equiv_tokens": GIT_COMMIT_EQUIV_TOKENS,
                "touched_sites": TOUCHED_SITES,
                "surprise_p": SURPRISE_P,
                "bandwidth_tokens_per_unit": COMM_BANDWIDTH_TOKENS_PER_UNIT,
            },
            "pinned_source_bytes": PINNED_SOURCE_BYTES,
        },
        "attention_law_pinned": asdict(pinned),
        "attention_law_live": None if live_law is None else asdict(live_law),
        "live_bytes": live_bytes,
        "live_bytes_within_tolerance": (
            None
            if live_bytes is None
            else abs(live_bytes - PINNED_SOURCE_BYTES) / PINNED_SOURCE_BYTES
            <= LIVE_BYTES_TOLERANCE
        ),
        "j_opt_gamma": j_gamma,
        "engram_vs_git_commit_ratio": GIT_COMMIT_EQUIV_TOKENS / ENGRAM_TOKENS,
        "quotient_engram_space": qef,
        "communication": {
            "chat": {str(k): c_chat(k) for k in ks},
            "peg_expected": {str(k): c_peg(k) for k in ks},
            "peg_worst": {str(k): c_peg_worst(k) for k in ks},
            "chat_over_peg_expected": {
                str(k): (c_chat(k) / c_peg(k) if c_peg(k) else None) for k in ks
            },
        },
        "amdahl": {
            "chat": chat_rows,
            "peg_expected": peg_e_rows,
            "peg_worst": peg_worst_rows,
            "crossover_k_chat_exceeds_solo": xover,
            "surprise_p_max_k8_for_0_6K": p_max_k8,
        },
        "monte_carlo": mc,
        "phase0_gates": {
            "whole_repo_pack_refused": pinned.dump_calls_at_B > 1.0,
            "land_fits_B": pinned.land_over_B <= 1.0,
            "peg_k4_meets_0_6K": peg_e_rows["4"]["meets_0_6K"],
            "peg_k8_meets_0_6K": peg_e_rows["8"]["meets_0_6K"],
            "chat_k8_meets_0_6K": chat_rows["8"]["meets_0_6K"],
            "chat_k8_beats_solo": chat_rows["8"]["beats_solo"],
            "quotient_hot_fits_B": qef["fits_B_quotient"],
            "hub_hot_fits_B": qef["fits_B_hub"],
            "mcp_tools_new": 0,
        },
        "not_claimed": [
            "live_K_agent_cursor_swarm_wall_clock",
            "engram_nli_entailment",
            "whole_repo_omniscience",
            "new_mcp_tool",
            "L5_auto_merge",
            "multi_host",
        ],
    }


def main() -> None:
    live = measure_source_bytes()
    evidence = emit_evidence(live_bytes=live)
    print(json.dumps(evidence, indent=2, sort_keys=False))


if __name__ == "__main__":
    main()
