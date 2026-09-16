# CTXPACK-4300 | Set 1 habit five (Phase 53)

**Status:** arrived (charter) — CTXPACK-4301 / 4302 / 4303 / 4304 / 4305 implemented  
**Epic id:** CTXPACK-4300  
**Catalog phase:** 53  
**Parent lineage:** CTXPACK-1800 → KERNEL-4200 (Phase 52 **closed**) → **this epic**  
**Doctrine:** Set 1 §457–§469 (habit five), §490–§500 (cap, parking, no sixth)  
**Tattoo:** Bytes only at the splice, structure everywhere else.  
**Kill criterion (law-room, not a sixth ticket):** if wrong-edit / wrong-splice rate under pack-default exceeds a simultaneous raw-read control arm past a pre-registered threshold, revert pack-default.

**mcp_tools_new:** 0  
**ErrorId cap:** 20 (no 21st id; ticket 5 aliases `capability_denied`)  
**Public edge:** inspect-only; never widen `autonomy-edge`; never `SYMBOTREE_ALLOW_TOOLS=all` on public; no `pack_context` on the public edge.

---

## 0. Council verdict (MODE 1)

Assumptions: first-tool / `would_refuse` is **shadow-only**; reuse (4303) keys on 4205 `digest_id` + threshold + schema (no second hash algorithm); refuse (4305) reuses an existing ErrorId; public-edge stays inspect-only and mutator-free. Phase 52 K1–K5 remain hang-offs.

| Lens | Verdict |
|------|---------|
| Systems Architect | One phase, five tickets, measure → histogram → cache → integer → flag-off gate. Do not blend with KERNEL-42 physics. |
| Senior Dev | Extend `parse_epoch.rs` session ledger + pack honesty. No new cache framework; no 21st ErrorId. |
| Algorithmic Master | Counters O(1); histogram top-5 + `other_count`; reuse key = digest ‖ cutoff ‖ schema; one monotone integer. |
| QA* | Same-bytes miss must go red; histogram emitting a security name must go red; a 21st ErrorId must go red; public-edge widen must go red. |
| Security | Shadow never refuses. Ticket 5 flag-off until 4301 fire-rate is known; alias `capability_denied`. |

**PR split:** 4301–4305 landed. Phase 53 `next_open` empty.

---

## 1. The five tickets (Set 1 §458)

| Order | Id | Catechism name | Park | Before → after |
|------:|----|----------------|------|----------------|
| 1 | CTXPACK-4301 | `first_tool_telemetry` | PARK-S1-2 | no evidence → first tool × tokens-per-goal + `would_refuse` shadow |
| 2 | CTXPACK-4302 | `omitted_kinds_histogram` | PARK-S1-1 | dropped nodes invisible → top-5 kinds + `other_count` |
| 3 | CTXPACK-4303 | `session_pack_reuse` | PARK-S1-3 | re-pack every time → cache hit on digest+threshold+schema |
| 4 | CTXPACK-4304 | `would_have_raw_tokens` | PARK-S1-5 | no counterfactual → one session-scoped monotone integer |
| 5 | CTXPACK-4305 | `use_pack_context_refuse` | PARK-S1-4 | illegal raw succeeds → structured refuse, flag-off, ErrorId alias |

---

## 2. Hang-off (do not regress)

KERNEL-4201 `parse_count==1`; KERNEL-4202 pathless / hostile path; KERNEL-4203 `nm`==0 + private apply; KERNEL-4204 cap=20; KERNEL-4205 one `digest_id` / strip → `schema_mismatch`. CTXPACK-4310 `session_pack_cite` hangs off 4303 (omit STREAM body on exact hit). It is **not** a sixth habit child; `next_open(53)` stays None.

---

## 3. Non-goals

- Sixth habit child; Phase 52 reopen; do not invent CTXPACK-2700
- STREAM PageRank/threshold math; silent maturity pin rewrite  
- BLAKE3 / mmap / Dijkstra / seccomp / `pledge` (parking §C)  
- Measurement track / named absences / red greps (parking §B–§E)

---

## 4. Ponytail note

Phase 52 stays closed. Parking-lot §B–§E stay parked. ErrorId cap stays 20. 4305 is implemented (flag-off).
