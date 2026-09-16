# CTXPACK-4305 | use_pack_context_refuse

**Status:** implemented  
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

Env: `SYMBOTREE_USE_PACK_CONTEXT_REFUSE=1` arms. Unset / `0` / `false` keeps 4301 shadow (`ok` stays true).

## Soak (charter)

Flag-off: illegal raw still succeeds (same as 4301 shadow). When armed: refuse + exact next pack; cap=20; 4201–4205 soaks green; public-edge not widened.

## Mechanism

`maybe_use_pack_context_refuse` in `structured_refuse.rs` reuses the 4301 §498 predicate. Armed pack/edit hooks return `refuse_code=capability_denied` with `ticket=CTXPACK-4305`. Refused raw still increments `would_have_raw_tokens`.

## Next

Phase 53 `next_open` empty. Global `next_open` is `CACHE-4402`. Do not add `ErrorId` row 21.
