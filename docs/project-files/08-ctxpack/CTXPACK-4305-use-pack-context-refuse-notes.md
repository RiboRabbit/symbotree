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
Default env `SYMBOTREE_USE_PACK_CONTEXT_REFUSE` unset/0. Armed: `1` / `true` / `yes`.

## Council plan (MODE 1, settled)

Assumptions: predicate already exists as 4301 `shadow_would_refuse_raw`; Q9 `raw_too_large_…` is refused as a name; public-edge stays inspect-only; 4301–4304 hang-offs stay green.

| Lens | Verdict |
|------|---------|
| Systems Architect | Flag-off gate on the existing shadow predicate. No new MCP tool. No KERNEL-42 reopen. No sixth habit child. |
| Senior Dev | Hook dispatch/raw path in `parse_epoch.rs` + `structured_refuse.rs`. Reuse `capability_denied`. Do not add ErrorId row 21. |
| Algorithmic Master | Same O(1) predicate as 4301. Armed refuse emits exact `pack_context` next_call. Flag-off default = 4301 shadow (illegal raw still succeeds). |
| QA* | Flag-off: illegal raw still succeeds (same as 4301). A 21st ErrorId goes red. Public-edge widen goes red. Armed: refuse + exact next pack; cap=20. |
| Security | No new MCP tool. Alias `capability_denied`. Never `SYMBOTREE_ALLOW_TOOLS=all` on public. Never widen `autonomy-edge`. |

## Mechanism

`should_refuse_raw` / `should_refuse_raw_gated` in `parse_epoch.rs` (O(1) saturating shadow + flag). `use_pack_context_raw_refuse` in `structured_refuse.rs` aliases `capability_denied`. `eval_illegal_raw` is the dispatch/raw path glue. `pack_context` itself stays legal.

## Soak

Flag-off: illegal raw still succeeds (same as 4301 shadow). When armed: refuse + exact next pack; cap=20; 4201–4205 soaks green; public-edge not widened.

## Ponytail

Ceiling: no new ErrorId; no new MCP tool; isolate tests on unique sessions.  
After 4305: Phase 53 `next_open` empty; still no sixth child.

## Next

Phase 53 closed. Parking-lot §B–§E stay parked. Do not invent `CTXPACK-2700`. Do not open a sixth habit child.
