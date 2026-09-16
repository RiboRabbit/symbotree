# CACHE-4501 | ghost_completion_meter

**Status:** chartered (pending) — serve nothing  
**Epic:** CACHE-4500  
**Catechism name:** `ghost_completion_meter`  
**Priority:** 270  
**mcp_tools_new:** 0  
**Depends on:** CTXPACK-4305 (catalog order: after Phase 54)

---

## Aim

Compute `H(code_digest ‖ prompt_digest ‖ model_id ‖ policy_id)` on real private-plane turns. Log would-be hit/miss. Never replay. Never write ciphertext.

## Acceptance

1. Evidence JSON with `n`, `would_hit_rate`, claim_bound “ghost serves nothing”.  
2. A named promote threshold **or** explicit `gate_pass=false` (stop).  
3. No new MCP tool. KERNEL-4201..4205 soaks green.  
4. Completions are not stored in the STREAM pack table.

## Next

If `gate_pass=true` → CACHE-4502. Else Phase 55 stays at the meter.
