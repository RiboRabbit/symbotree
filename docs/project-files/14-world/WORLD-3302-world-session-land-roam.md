# WORLD-3302 | World Session + `land` / `roam` Modes

**Type:** Implementation ticket  
**Status:** Pending  
**Epic:** WORLD-3300  
**Priority:** 136  
**Depends on:** WORLD-3301  

---

## 1. Intent

Add a **world session** to `symbotreed` `pack_context`: first `land` builds a
budgeted atlas (continents + hubs); `roam` updates personalized attention and
refills the horizon under \(B\) without re-sending the schema prefix.

## 2. Behavior

| Mode | Input | Output |
|------|-------|--------|
| `land` | optional `budget_tokens`, `world_id` | Atlas L0–L1 + honesty (`coverage`, `LAND_tokens`, `hub_stream_cov`) + `H(S)` |
| `roam` | `focus[]` / paths, `world_id`, `since?` | Horizon patch ≤ residual \(B\); Approx-PPR guidance |

Pyramid default: \(\alpha=0.5623\), \(L=4\), residual θ=0.10 (tunable; freeze measured).

## 3. DoD / KPIs

- [ ] `land` on Symbotree workspace: LAND_tokens/B ≤ 0.35, continent coverage = 1.0, hub_stream_cov ≥ 0.45
- [ ] `roam` never exceeds \(B\); eviction when over; `clamped=false` on happy path
- [ ] Schema prefix once per world/session (R4 / CTXPACK-1804 scope preserved)
- [ ] Fixture + integration tests; allowlist: `autonomy` yes, `autonomy-edge` no
- [ ] Catalog → WORLD-3303

## 4. Out of scope

Travel A* (3303), ontology/σ (3304), diff merkle ratchet (3305), clinic (3306).
