# KERNEL-4200 Parking Lot

**Rule (Set 5 §491–§497):** parking has **no dates** and is not a roadmap.  
If an idea is not one of KERNEL-4201..4205, it lives here or as a **red grep**. Triage is total.

**Phase 52 close (KERNEL-4203):** the five children are shipped. Do **not** open a sixth Phase-52 ticket.

**Phase 53 (CTXPACK-4300):** Set 1 habit five promoted here as **exactly five** tickets. §B–§E stay parked.

**Tattoo reminder:** Bytes only at the splice, structure everywhere else.

---

## A. Set 1 habit five (next release candidate, not Phase 52)

| Park id | Name | Catalog | Status |
|---------|------|---------|--------|
| PARK-S1-2 | first_tool_telemetry | CTXPACK-4301 | **implemented** (this phase; shadow `would_refuse`) |
| PARK-S1-1 | omitted_kinds_histogram | CTXPACK-4302 | **implemented** (this phase; top-5 kinds + other_count) |
| PARK-S1-3 | session_pack_reuse | CTXPACK-4303 | **implemented** (this phase; digest‖cutoff‖schema hit) |
| PARK-S1-5 | would_have_raw_tokens | CTXPACK-4304 | **implemented** (this phase; one monotone integer) |
| PARK-S1-4 | use_pack_context_refuse | CTXPACK-4305 | **implemented** (this phase; flag-off; alias `capability_denied`) |

Ship order: 4301 → 4302 → 4303 → 4304 → 4305. No sixth habit child. Not CTXPACK-2700. Phase 52 `next_open` stays empty.

---

## B. Measurement track (instruments)

| Park id | Name | Note |
|---------|------|------|
| PARK-M-1 | conditional_rate_meter | gap≈ per rung with error bars |
| PARK-M-2 | funnel_rungs | Funnel without unbound devour |
| PARK-M-3 | grammar_row_sci | Scientific grammar row in catalog |
| PARK-M-4 | oath_refuse_at_intake | Oath checked before work |
| PARK-M-5 | amortized_instant_KPI | Instant KPI after amortization |

---

## C. Later / KPI-gated (Set 5 §490)

mmap+double-digest, list-kind, session-kind, nav-mode-enum — enter only when a KPI is yellow.

---

## D. Named absences (never “secret roadmap”)

certify, novel-in-private, per-file locks, span retention, Dijkstra, LSP client crate — fenced until measured need.

---

## E. Red greps (removals when CI finds them)

- Config-driven interpret “backend” string that could route remote  
- Open ranker trait implementable outside kernel  
- Debug dumps that print structure/source on public edge  
- Error snippets / heal diffs / gate dumps leaking source on public  
- Pathful apply after BoundPath ships (should be compile-impossible). KERNEL-4202 closed MCP `execute_ast_surgery.path`; KERNEL-4204 froze Fluency apply `next_call` as `node_id`+`hash`. Remaining pathful mutators (USDT `write`, heal ingest) stay parked as this red-grep.

---

## F. Promotion protocol

1. KPI yellow or red in weekly JSON  
2. Architect names ≤5 tickets for a new phase  
3. Everything else stays parked — no “while we’re here”

---

## G. Phase 54 pointer (not a sixth KERNEL child)

Catechism §447 (kernel cipher) and hash-fragility / LSH / embedding ideas from an external blob-store note are **rebinned** as Phase 54 `CACHE-4400` (`docs/project-files/20-semcache/`). Skip-the-call completions are Phase 55 `CACHE-4500`, gated on a ghost meter — not a sixth KERNEL child. That epic does not reopen Phase 52 or 53, does not add ErrorId 21, and does not encrypt the AST SQLite file. Global `next_open` was `CTXPACK-4305` until habit five closed.
