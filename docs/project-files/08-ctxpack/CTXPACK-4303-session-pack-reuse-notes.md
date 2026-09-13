# CTXPACK-4303 | session_pack_reuse

**Status:** chartered (pending)  
**Epic:** CTXPACK-4300  
**Catechism name:** `session_pack_reuse`  
**Park id:** PARK-S1-3  
**mcp_tools_new:** 0

## Aim

Same `digest_id` + threshold + schema → pack cache **hit**. One-byte touch → miss. Reuse 4201/4205. Do **not** switch hash algorithm.

## Mechanism (Council)

Key = content digest ‖ cutoff ‖ schema. Prefer extending `serialize_ranked_cached` / parse-epoch memo over a new cache framework.

## Soak (charter)

Hit on unchanged bytes; miss on touch; CI red if those invert. `parse_count==1` still holds.

## Next

Do not implement in the 4301 PR.
