# WORLD-3400 — Agent prompt pack (E1 Calibrated Intuition)

**Catalog:** Phase 29. `next_open(29)` → **None** while 3405 stays
`parked` (3401–3404 implemented).

## Charter status

| Ticket | Status |
|--------|--------|
| WORLD-3400 epic | Chartered |
| WORLD-3401 ADR | **Implemented** (design freeze) |
| WORLD-3402 ingest | **Implemented** (corpus + report) |
| WORLD-3403 trainer | **Implemented** (`promote_ready: false`; runtime still fixed) |
| WORLD-3404 load path | **Implemented** (default-off; honesty stamped) |
| WORLD-3405 | **Parked** until explicit unpark ask |

## When you may implement next

Only after an explicit user/product ask to unpark **WORLD-3405** (Cal KPI
gate / evidence). Do **not** enable calibrated runtime weights by default,
do **not** claim Cal promote from fixture-heavy 3403, and do **not** open E5.

## Hard rules (always)

1. One MCP tool (`pack_context`) — no sibling learner tool  
2. Offline batch fit only — no per-pack weight updates  
3. Default `weight_source: fixed` until 3405 evidence gate  
4. Load flag `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**  
5. Outcomes under `.symbotree/sigma-outcomes/`; schema in fixtures/  
6. No unlabeled-pack-only training; no L5; no edge `pack_context`  
7. E5 attending clinic **depends on** Cal(\(\sigma\)) beating fixed baseline  

## MCP discipline

Prefer `pack_context` comprehend for `ontology.rs` / `world.rs`. Edit mode only
with `hash` + `node_id`. Clinic evidence via existing
`list_heal_queue` / `run_closed_loop` (dry_run) — not a new pack mode.
