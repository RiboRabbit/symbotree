# CACHE-4404 | near_reuse_honesty

**Status:** chartered (pending)  
**Epic:** CACHE-4400  
**Catechism name:** `near_reuse_honesty`  
**Park id:** PARK-H-2  
**Priority:** 262  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4402, CTXPACK-4303, KERNEL-4205

---

## Aim

Make near-match **visible and non-substitutable**. Exact reuse keeps `session_pack_reuse=hit`. Near-match stamps `near`. Surgery and edit-mode continue to require exact `H_node` + `node_id`.

## Before / after

| Before | After |
|--------|-------|
| Only `hit` / `miss` (4303) | Third value `near`; claim_bound says near is not identity |

## Council plan

| Lens | Verdict |
|------|---------|
| Systems Architect | Honesty field is the E-control. Without it, agents will treat a neighbor STREAM as the same file. |
| Senior Dev | Extend `stamp_session_pack_reuse`; do not add ErrorId 21. Edit/surgery ignore the near blob. |
| QA* | 4303 hit soak still `hit`. Reorder soak is `near`. `execute_ast_surgery` with only a near signature as `hash` → existing structured refuse (stale / not_found / capability), not a silent apply. |
| Security | No source in the near payload. `digest_id` still KERNEL-4205. |

## Acceptance

1. Enum / string values: `hit` \| `miss` \| `near` (and existing miss-on-touch behavior).  
2. Claim bound documents “near ≠ hit ≠ surgery address.”  
3. 4303 evidence soaks stay green (`hit` on identical digest‖cutoff‖schema).  
4. `mcp_tools_new=0`.

## Next

CACHE-4403 optional vault-wrap. 4404 may merge with 4402 if the stamp is smaller than a second PR; catalog order still 4402 then 4404.
