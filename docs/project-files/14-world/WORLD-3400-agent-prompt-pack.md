# WORLD-3400 — Agent prompt pack (E1 Calibrated Intuition)

**Catalog:** Phase 29 closed (`next_open(29)` → **None**). Phase 30
**WORLD-3406** implemented (`next_open(30)` → **None**). Cal KPI on fixture-heavy
3403 remains fail-closed; matured non-fixture re-gate is documented under
`WORLD-3406-*.json`. Load flag stays default **OFF**. E5 stays closed.

## Charter status

| Ticket | Status |
|--------|--------|
| WORLD-3400 epic | Chartered |
| WORLD-3401 ADR | **Implemented** (design freeze) |
| WORLD-3402 ingest | **Implemented** (corpus + report) |
| WORLD-3403 trainer | **Implemented** (`promote_ready: false`; runtime still fixed) |
| WORLD-3404 load path | **Implemented** (default-off; honesty stamped) |
| WORLD-3405 Cal KPI gate | **Implemented** (`gate_pass: false` on fixture-heavy 3403) |
| WORLD-3406 maturity + dry re-eval | **Implemented** (non-fixture corpus; re-gate; load still off; not E5) |

## When you may implement next

Do **not** open E5 / attending clinic from this pack alone.
Only after product explicitly asks for E5 **and** non-fixture-heavy held
evidence shows `gate_pass: true` (WORLD-3406 evidence) may E5 open.
Even then, `SYMBOTREE_SIGMA_WEIGHTS_LOAD` stays default **OFF** until ops
enable it. Never claim Cal promote from fixture-heavy WORLD-3403 alone.

## Hard rules (always)

1. One MCP tool (`pack_context`) — no sibling learner tool  
2. Offline batch fit only — no per-pack weight updates  
3. Default `weight_source: fixed` until ops enable calibrated load  
4. Load flag `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**  
5. Outcomes under `.symbotree/sigma-outcomes/`; schema in fixtures/  
6. No unlabeled-pack-only training; no L5; no edge `pack_context`  
7. E5 attending clinic **depends on** Cal(\(\sigma\)) beating fixed baseline on
   non-fixture-heavy held evidence + explicit ask  

## MCP discipline

Prefer `pack_context` comprehend for `ontology.rs` / `world.rs`. Edit mode only
with `hash` + `node_id`. Clinic evidence via existing
`list_heal_queue` / `run_closed_loop` (dry_run) — not a new pack mode.
CLOUD-1608 local ok if private-plane session staging is blocked.
