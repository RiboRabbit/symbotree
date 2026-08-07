# WORLD-3400 — Agent prompt pack (E1 Calibrated Intuition)

**Catalog:** Phase 29. `next_open(29)` → **None** (3401–3405 implemented;
Phase 29 closed). Cal KPI gate **fail-closed** on current corpus
(`gate_pass: false`, `promote_ready: false`).

## Charter status

| Ticket | Status |
|--------|--------|
| WORLD-3400 epic | Chartered |
| WORLD-3401 ADR | **Implemented** (design freeze) |
| WORLD-3402 ingest | **Implemented** (corpus + report) |
| WORLD-3403 trainer | **Implemented** (`promote_ready: false`; runtime still fixed) |
| WORLD-3404 load path | **Implemented** (default-off; honesty stamped) |
| WORLD-3405 Cal KPI gate | **Implemented** (`gate_pass: false` on fixture-heavy 3403) |

## When you may implement next

Do **not** open E5 / attending clinic from fixture-heavy dry lift.
Only after **real Cal lift** on non-fixture-heavy held evidence (re-run
WORLD-3405 gate → `gate_pass: true`) may product ask for E5. Even then,
`SYMBOTREE_SIGMA_WEIGHTS_LOAD` stays default **OFF** until ops enable it.

## Hard rules (always)

1. One MCP tool (`pack_context`) — no sibling learner tool  
2. Offline batch fit only — no per-pack weight updates  
3. Default `weight_source: fixed` until 3405 evidence gate **passes**  
4. Load flag `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**  
5. Outcomes under `.symbotree/sigma-outcomes/`; schema in fixtures/  
6. No unlabeled-pack-only training; no L5; no edge `pack_context`  
7. E5 attending clinic **depends on** Cal(\(\sigma\)) beating fixed baseline  

## MCP discipline

Prefer `pack_context` comprehend for `ontology.rs` / `world.rs`. Edit mode only
with `hash` + `node_id`. Clinic evidence via existing
`list_heal_queue` / `run_closed_loop` (dry_run) — not a new pack mode.
