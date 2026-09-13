# KERNEL-4200 Parking Lot

**Rule (Set 5 §491–§497):** parking has **no dates** and is not a roadmap.  
If an idea is not one of KERNEL-4201..4205, it lives here or as a **red grep**. Triage is total.

**Phase 52 close (KERNEL-4203):** the five children are shipped. Nothing here is promoted. Do **not** open a sixth Phase-52 ticket.

**Tattoo reminder:** Bytes only at the splice, structure everywhere else.

---

## A. Set 1 habit five (next release candidate, not Phase 52)

| Park id | Name | One-line aim | Touched area |
|---------|------|--------------|--------------|
| PARK-S1-1 | omitted_kinds_histogram | Top-5 omitted Tree-sitter kinds + other_count; no security-name claims | `stream` / pack reply |
| PARK-S1-2 | first_tool_telemetry | Daemon counters of first tool per goal × tokens-per-goal | daemon session |
| PARK-S1-3 | session_pack_reuse | Cache hit when digest+threshold+context match; touch-miss / no-touch-hit tests | pack session |
| PARK-S1-4 | use_pack_context_refuse | Refuse raw of packable ∧ >8KB ∧ not carve-out; recovery_hint = exact pack call | platform dispatch |
| PARK-S1-5 | would_have_raw_tokens | One integer counterfactual on pack reply / session | pack honesty fields |

Ship predicate: Phase 52 K1–K5 green; then open a new phase with **at most five** of these (likely all five as CTXPACK-27xx).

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
