# CTXPACK-4305 | use_pack_context_refuse

**Status:** chartered (pending)  
**Epic:** CTXPACK-4300  
**Catechism name:** `use_pack_context_refuse` (Set 1 §495–§500)  
**Park id:** PARK-S1-4  
**mcp_tools_new:** 0

## Aim

Raw of packable ∧ >8KB ∧ not R1b carve-out → structured refuse. `recovery_hint.next_call` is an **exact** `pack_context` (path, threshold, schema).

## ErrorId alias (KERNEL-4204 hang-off)

**No 21st `ErrorId`.** Alias existing `capability_denied` (observe-family). Q9 `raw_too_large_…` is refused. Enum ↔ table cap stays **20**.

## Gate

**Flag-off** until CTXPACK-4301 shadow fire-rate is known; then extreme-tail only.

## Soak (charter)

Flag-off: illegal raw still succeeds (same as 4301 shadow). When armed: refuse + exact next pack; cap=20; 4201–4205 soaks green; public-edge not widened.

## Next

Do not implement in the 4301 PR. Do not add `ErrorId` row 21.
