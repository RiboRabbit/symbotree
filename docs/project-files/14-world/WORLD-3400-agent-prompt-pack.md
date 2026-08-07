# WORLD-3400 — Agent prompt pack (E1 Calibrated Intuition)

**Catalog:** Phase 29. `next_open(29)` → **None** while 3402–3405 stay
`parked`. Global `next_open()` must not invent E1 implementation work.

## Charter status

| Ticket | Status |
|--------|--------|
| WORLD-3400 epic | Chartered |
| WORLD-3401 ADR | **Implemented** (design freeze) |
| WORLD-3402–3405 | **Parked** until product ask |

## When you may implement

Only after an explicit user/product ask:

> **Implement E1 / open Phase 29**

Then: flip 3402→`pending` (then 3403→3405), follow
`WORLD-3401-e1-calibration-adr.md`, keep edge allowlist byte-stable, leave E5
parked.

## Hard rules (always)

1. One MCP tool (`pack_context`) — no sibling learner tool  
2. Offline batch fit only — no per-pack weight updates  
3. Default `weight_source: fixed` until 3405 evidence gate  
4. Outcomes under `.symbotree/sigma-outcomes/`; schema in fixtures/  
5. No unlabeled-pack-only training; no L5; no edge `pack_context`  
6. E5 attending clinic **depends on** Cal(\(\sigma\)) beating fixed baseline  

## MCP discipline

Prefer `pack_context` comprehend for `ontology.rs` / `world.rs`. Edit mode only
with `hash` + `node_id`. Clinic evidence via existing
`list_heal_queue` / `run_closed_loop` (dry_run) — not a new pack mode.
