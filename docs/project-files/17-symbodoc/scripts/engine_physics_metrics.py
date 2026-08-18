#!/usr/bin/env python3
"""SYMBODOC physics/chemistry metrics — formulas copied from the binary.

Source of laws (this session, pack_context + query_ast_node → mode=edit):

  crates/symbotree-engine/src/prefill.rs
    simulate_ttft_us  node_id=500
    TTFT_us = 250 + 12 * n
    W = n * TTFT_us * 1e-6
    thermal_reduction = 1 - W_p / W_r
    suite gate thermal_reduction >= 0.75

  crates/symbotree-decoder/src/media_adapter.rs
    media_cost_tokens  node_id=2244  → (bytes + 3) // 4
    knapsack_evict_b   node_id=2445  → drop cost>B; evict min value/cost
    value_density(cost=0) = +inf

  crates/symbotree-engine/src/attention.rs
    symbolic_attention node_id=269
    weight = score + 10*anchor + 20*modified + 5*worthy
    slots  = 8 + min(depth, 16)

  crates/symbotree-engine/src/vram.rs / kv_cache.rs
    HARD=24 GiB  SOFT=16 GiB  PAGE=256 KiB  MAX_RESIDENT=4096

  crates/symbotree-engine/src/smt/budget.rs
    SMT_TIME_BUDGET = 50 ms   (OpenAPI Hess wall, NOT neural NLI)

  crates/symbotree-engine/src/constrained/decode.rs
    HALLUCINATION_STRESS_TEMPERATURE = 1.5

  crates/symbotree-daemon/src/world.rs
    ROAM_TELEPORT_ALPHA = 0.15  (d = 0.85)
    LAND floor = 2200 + 1400 = 3600 tokens
    TRAVEL_ETA_FLOOR = 10, TRAVEL/B <= 0.05

These are the engine's own models. They are not joule-meters and not a
live docs-pack measurement (that waits for SYMBODOC-3809).
"""
from __future__ import annotations

import json
import math
from pathlib import Path

TTFT_FIXED = 250.0
TTFT_PER = 12.0
THERMAL_GATE = 0.75
THERMAL_SCALE = 1.0e-6

ANCHOR_BONUS = 10.0
MODIFIED_BONUS = 20.0
WORTHY_BONUS = 5.0

PAGE_BYTES = 256 * 1024
MAX_RESIDENT = 4096
VRAM_SOFT = 16 * 1024 * 1024 * 1024
VRAM_HARD = 24 * 1024 * 1024 * 1024

SMT_MS = 50.0
STRESS_T = 1.5
DAMPING = 0.85
ALPHA = 1.0 - DAMPING
LAND_FLOOR = 3600
DOCS_TASK_B = 240
CARD_T = 12
MUST_SPLIT_T = 8
QUERY_CARDS = 16


def ttft_us(n: float) -> float:
    return TTFT_FIXED + TTFT_PER * n


def thermal_work(n: float) -> float:
    return n * ttft_us(n) * THERMAL_SCALE


def thermal_reduction(n_raw: float, n_packed: float) -> float:
    wr, wp = thermal_work(n_raw), thermal_work(n_packed)
    return 1.0 - wp / wr if wr > 0 else 0.0


def ttft_speedup(n_raw: float, n_packed: float) -> float:
    return ttft_us(n_raw) / ttft_us(n_packed)


def media_cost_tokens(nbytes: int) -> int:
    return (nbytes + 3) // 4


def mixing_iters(alpha: float, eps: float) -> int:
    return math.ceil(math.log(eps) / math.log(alpha))


def ppr_mass(d: float, hops: int) -> float:
    return d**hops


def logistic(gap: float, temperature: float) -> float:
    return 1.0 / (1.0 + math.exp(-gap / temperature))


def vant_hoff_pi(must_count: int, t: int, budget: int) -> float:
    return (must_count * t) / budget if budget else float("inf")


def kraft(n_cards: int, t: int) -> float:
    return n_cards * (2.0 ** (-t))


def poisson_stale(lam_per_day: float, hours: float) -> float:
    return 1.0 - math.exp(-lam_per_day * (hours / 24.0))


def thinned_poisson_stale(lam_per_day: float, hours: float, p_miss: float) -> float:
    """Webhook residual: 1 - exp(-λ t p_m). Primary path for SYMBODOC-3806."""
    return 1.0 - math.exp(-lam_per_day * (hours / 24.0) * p_miss)


def row(label: str, n_raw: float, n_packed: float) -> dict:
    tr = thermal_reduction(n_raw, n_packed)
    sp = ttft_speedup(n_raw, n_packed)
    rec = {
        "label": label,
        "n_raw": n_raw,
        "n_packed": n_packed,
        "ttft_raw_us": ttft_us(n_raw),
        "ttft_stream_us": ttft_us(n_packed),
        "ttft_speedup": sp,
        "thermal_reduction": tr,
        "gate_0_75": tr >= THERMAL_GATE,
    }
    gate = "PASS" if rec["gate_0_75"] else "FAIL"
    print(
        f"{label:32s} raw={n_raw:8.0f} packed={n_packed:7.0f}  "
        f"TTFT {ttft_us(n_raw):8.0f}→{ttft_us(n_packed):7.0f} µs  "
        f"speedup={sp:6.2f}×  thermal={tr:8.4f}  [{gate}]"
    )
    return rec


def main() -> dict:
    print("=== ENGINE-401 thermal / TTFT (prefill.rs, MCP-verified) ===")
    rows = [
        row("this session prefill.rs", 1787, 84),
        row("this session 5-file batch", 8672, 384),
        row("this session combined bodies", 10459, 468),
        row("CTXPACK-1802 first-party (prior)", 14560, 571),
        row("v0 4 pages + prefix", 88800, 3215),
        row("v1 4 pages + prefix", 88800, 1092),
        row("1 page vs v0 pack", 1850, 3215),
        row("1 page vs v1 pack", 1850, 512),
        row("v1 query body vs 4 pages", 7400, 232),
    ]

    print()
    print("=== Attention MUST dominance (symbolic_attention) ===")
    # scores on a unit simplex cannot exceed 1
    must_w = 0.0 + ANCHOR_BONUS
    example_w = 1.0
    crossover = ANCHOR_BONUS  # EXAMPLE needs this much extra score
    print(f"  MUST min weight (score=0, anchor)     = {must_w:.1f}")
    print(f"  EXAMPLE max weight (score=1, no flag) = {example_w:.1f}")
    print(f"  EXAMPLE beats MUST iff score_E > score_M + {crossover:.0f}")
    print("  On unit-simplex PageRank this is impossible → MUST@k = 1.0")
    cite_w = 0.0 + MODIFIED_BONUS
    print(f"  recently-cited (modified) min weight  = {cite_w:.1f}  (outranks MUST+10)")

    print()
    print("=== KV / VRAM (kv_cache.rs + vram.rs) ===")
    pages_16 = QUERY_CARDS
    occ = pages_16 / MAX_RESIDENT
    ws_bytes = MAX_RESIDENT * PAGE_BYTES
    cite_bytes = pages_16 * PAGE_BYTES
    slots_lo = 8
    slots_hi = 8 + 16
    print(f"  page={PAGE_BYTES} B  max_resident={MAX_RESIDENT}  working_set={ws_bytes/2**30:.0f} GiB")
    print(f"  soft={VRAM_SOFT/2**30:.0f} GiB  hard={VRAM_HARD/2**30:.0f} GiB")
    print(f"  16 cites → {pages_16} pages = {cite_bytes/2**20:.2f} MiB  occupancy={occ:.6f}")
    print(f"  slots/hit = [{slots_lo}, {slots_hi}]; 16 hits × 16 avg = {16*16} token_slots")
    print(f"  gate: cite occupancy ≤ 0.01  (16/4096={occ:.6f} PASS)")

    print()
    print("=== van't Hoff osmotic π = M t / B  (MUST-Split) ===")
    vant = []
    for m in (8, 18, 22, 30, 31):
        pi = vant_hoff_pi(m, CARD_T, DOCS_TASK_B)
        pi8 = vant_hoff_pi(m, MUST_SPLIT_T, DOCS_TASK_B)
        split = pi > 1.0
        id_ok = pi8 <= 1.0
        vant.append({"M": m, "pi_t12": pi, "pi_t8": pi8, "must_split": split, "id_fits": id_ok})
        print(
            f"  M={m:2d}  π(t=12)={pi:.3f}  {'SPLIT' if split else 'fits '}  "
            f"π(t=8)={pi8:.3f}  id_recall={'1.0' if id_ok else 'FAIL'}"
        )
    print(f"  M_max for id-recall 1.0 at B={DOCS_TASK_B}: {DOCS_TASK_B // MUST_SPLIT_T}")

    print()
    print("=== Kraft inequality  Σ 2^{−t} ≤ 1  (v1 codec) ===")
    kraft_rows = []
    for t, n in ((12, 16), (8, 16), (8, 30), (4, 16), (4, 17)):
        k = kraft(n, t)
        kraft_rows.append({"t": t, "n": n, "kraft": k, "ok": k <= 1.0})
        print(f"  n={n:2d} t={t:2d}  Kraft={k:.6f}  {'OK' if k <= 1.0 else 'SATURATED/FAIL'}")

    print()
    print("=== NLI Boltzmann T=1.5 (HALLUCINATION_STRESS_TEMPERATURE) ===")
    gap = 2.0
    p1 = logistic(gap, 1.0)
    p15 = logistic(gap, STRESS_T)
    print(f"  P(entail | logit_gap={gap:g}, T=1.0) = {p1:.6f}")
    print(f"  P(entail | logit_gap={gap:g}, T=1.5) = {p15:.6f}")
    print(f"  relative drop = {(p1-p15)/p1:.4f}  ({(p1-p15)/p1*100:.2f}%)")
    print("  3805 must report ECE at T=1.5; fail-closed if ECE>0.05")

    print()
    print("=== Arrhenius / Q10 freshness (chemistry; 3806) ===")
    lam = 2.0  # edits/day
    q10 = 2.0
    print(f"  λ={lam}/day  P_stale(1h)={poisson_stale(lam,1):.4f}  P_stale(24h)={poisson_stale(lam,24):.4f}")
    print(
        f"  Q10=+10 → λ'={lam*q10}/day  "
        f"P_stale(1h)={poisson_stale(lam*q10,1):.4f}  "
        f"P_stale(24h)={poisson_stale(lam*q10,24):.4f}"
    )
    t_sweep_h = -math.log(0.99) / lam * 24.0
    print(f"  sweep period for P_stale≤0.01 without webhook = {t_sweep_h:.2f} h")
    print("  webhook still required; Q10 only sizes the miss-path sweeper")
    p_m = 0.01
    p_wh = thinned_poisson_stale(lam, 1, p_m)
    print(
        f"  webhook miss p_m={p_m}  P_stale(1h) thinned={p_wh:.6e}  "
        f"gate ≤0.01 {'PASS' if p_wh <= 0.01 else 'FAIL'}"
    )

    print()
    print("=== PPR hop mass + mixing (ROAM_TELEPORT_ALPHA=0.15) ===")
    hops = {k: ppr_mass(DAMPING, k) for k in range(1, 7)}
    for k, m in hops.items():
        print(f"  hop {k}: remaining mass = {m:.4f}")
    print(f"  mean walk 1/α = {1/ALPHA:.4f}")
    print(f"  mixing iters ε=1e-3: {mixing_iters(DAMPING, 1e-3)}")
    print(f"  mixing iters ε=1e-6: {mixing_iters(DAMPING, 1e-6)}")

    print()
    print("=== Land vs docs task B (do not call land for docs) ===")
    print(f"  LAND_FLOOR={LAND_FLOOR}  DOCS_TASK_B={DOCS_TASK_B}  ratio={DOCS_TASK_B/LAND_FLOOR:.4f}")
    print("  land/quest refuse below 3600 (LIVE-0004). Docs pack uses comprehend/edit/roam.")
    travel_over_b = 120 / DOCS_TASK_B
    print(f"  TRAVEL_TOKEN_FLOOR/B_docs = {travel_over_b:.3f}  (engine floor is 0.05) → do not travel()")

    print()
    print("=== Media cite cost ===")
    for b in (48, 380, 960, 4096):
        print(f"  evidence {b:5d} B → c_m={media_cost_tokens(b):4d} tokens")

    print()
    print("=== Landauer (NOT an engineering metric) ===")
    ktln2 = 2.87e-21
    bits = (88800 - 232) * 32
    print(f"  kT ln2 = {ktln2:.2e} J/bit; 88568 tok ×32 bit ≈ {bits*ktln2:.2e} J — ignore")

    report = {
        "honesty": "engine-model + derived; not SYMBODOC-3809 live docs ρ",
        "mcp_this_session": {
            "prefill_rs": {"raw_tokens": 1787, "stream_tokens": 84, "reduction_ratio": 0.952993844432009},
            "five_file_batch": {"raw_tokens": 8672, "stream_tokens": 384, "reduction_ratio": 0.955719557195572},
            "schema_prefix_once": True,
            "bytes_source": "plane_checkout",
        },
        "thermal_rows": rows,
        "attention": {
            "anchor_bonus": ANCHOR_BONUS,
            "modified_bonus": MODIFIED_BONUS,
            "must_dominates_unit_simplex": True,
        },
        "kv": {
            "page_bytes": PAGE_BYTES,
            "max_resident": MAX_RESIDENT,
            "cite16_occupancy": occ,
            "cite16_mib": cite_bytes / 2**20,
            "occupancy_gate": 0.01,
            "occupancy_pass": occ <= 0.01,
        },
        "vant_hoff": vant,
        "kraft": kraft_rows,
        "nli_temperature": {"T": STRESS_T, "p_T1": p1, "p_T15": p15, "relative_drop": (p1 - p15) / p1},
        "q10": {
            "lambda_per_day": lam,
            "p_stale_1h": poisson_stale(lam, 1),
            "p_stale_24h": poisson_stale(lam, 24),
            "p_stale_1h_hot": poisson_stale(lam * q10, 1),
            "sweep_hours_for_1pct": t_sweep_h,
            "webhook_miss_p": 0.01,
            "p_stale_1h_webhook": thinned_poisson_stale(lam, 1, 0.01),
        },
        "ppr": {"damping": DAMPING, "hops": hops, "mixing_1e-3": mixing_iters(DAMPING, 1e-3)},
        "land_docs_incompatible": True,
        "asserts": {
            "combined_thermal_ge_075": thermal_reduction(10459, 468) >= THERMAL_GATE,
            "one_page_v0_fails": thermal_reduction(1850, 3215) < THERMAL_GATE,
            "kraft_t8_16_ok": kraft(16, 8) <= 1.0,
            "kraft_t4_17_fail": kraft(17, 4) > 1.0,
            "kv_occupancy_pass": occ <= 0.01,
            "docs_b_lt_land_floor": DOCS_TASK_B < LAND_FLOOR,
            "p_stale_1h_no_webhook_gt_001": poisson_stale(lam, 1) > 0.01,
            "p_stale_1h_webhook_le_001": thinned_poisson_stale(lam, 1, 0.01) <= 0.01,
        },
    }

    failed = [k for k, v in report["asserts"].items() if not v]
    print()
    print("=== asserts ===")
    for k, v in report["asserts"].items():
        print(f"  {k}: {'PASS' if v else 'FAIL'}")
    if failed:
        raise SystemExit(f"assert failed: {failed}")
    return report


if __name__ == "__main__":
    report = main()
    out = Path(__file__).with_name("engine_physics_metrics.json")
    out.write_text(json.dumps(report, indent=2, default=str) + "\n")
    print(f"\nwrote {out}")
