# KERNEL-4205 | digest_id_required

**Status:** pending  
**Epic:** KERNEL-4200  
**Catechism name:** `digest_id_required` (Set 5 §496, §498)  
**Priority:** 251  
**mcp_tools_new:** 0

---

## Aim

Every tool reply carries exactly one `digest_id` naming the observation. Session/control-plane fields are paid once via `get_session` (or equivalent). Schema bumps are detected at first mismatch — no silent equality across thresholds (Set 1 §112–§114).

## Before / after

| Before | After |
|--------|-------|
| Every reply repeats session fields | One `digest_id` per reply; `get_session` pays control plane once; schema mismatch fails closed |

## Design notes

- Digest must include threshold, context kind, schema version, sketch of dropped-node hashes (horizon honesty).  
- Enables save-skip / pack-reuse parking items later without new identity bugs.  
- Clients must not regenerate missing session fields from memory.

## Acceptance

1. Schema: `digest_id` required on pack/query/surgery replies.  
2. Two packs same epoch → same `digest_id` iff observation contract identical.  
3. Threshold change → different `digest_id`.  
4. Soak: strip `digest_id` → refuse; duplicate session blob without id → refuse.

## Paths (expected)

pack reply schema, session module, MCP instructions / prompt pack honesty line

## Depends on

KERNEL-4201 (epoch), KERNEL-4204 (refuse code for missing digest)
