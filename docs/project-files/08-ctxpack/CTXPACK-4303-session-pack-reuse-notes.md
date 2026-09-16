# CTXPACK-4303 | session_pack_reuse

**Status:** implemented  
**Epic:** CTXPACK-4300  
**Catechism name:** `session_pack_reuse` (Set 1 §490–§500 reuse-on-digest)  
**Park id:** PARK-S1-3  
**mcp_tools_new:** 0

## Aim

Same `digest_id` content digest + threshold + schema → pack cache **hit**. One-byte touch → miss. Reuse 4201/4205. Do **not** switch hash algorithm.

## Council plan (MODE 1, settled)

Assumptions: reuse 4201 parse-epoch + 4205 `digest_id` (same Sha256); key = digest ‖ cutoff ‖ schema; 4301 shadow still does not refuse; 4302 histogram still bounded / empty-silent / no security names; public-edge stays inspect-only.

| Lens | Verdict |
|------|---------|
| Systems Architect | Session memo beside 4201/4301 ledgers. Do not reopen KERNEL-42 physics or add a cache crate. |
| Senior Dev | Extend `parse_epoch.rs` + `pack_file_at_threshold`. Skip `serialize_ranked_cached` on hit. No STREAM PageRank rewrite. |
| Algorithmic Master | Key = existing 4205 content digest ‖ cutoff ‖ schema. O(1) lookup. Same Sha256; no BLAKE3. Do not fold 4302 histogram into the sketch. |
| QA* | Same-bytes miss must go red; touch-hit must go red; a 21st ErrorId must go red; public-edge widen must go red; switching hash algorithm must go red. |
| Security | No new MCP tool. No ErrorId. No public-edge widen. Shadow still does not refuse. |

## Mechanism

`lookup_session_pack` / `store_session_pack` in `parse_epoch.rs`. `pack_file_at_threshold` consults the memo before STREAM rank/serialize. Honesty: `session_pack_reuse` + `pack_serialize_count`.

## Soak

Hit on unchanged bytes; miss on touch / cutoff / schema; CI red if those invert. `parse_count==1` still holds on the hit path.

## Ponytail

Ceiling: in-process `Mutex<HashMap>` (cap 256); isolate on unique keys; no process-wide wipe.  
Upgrade = CTXPACK-4304 `would_have_raw_tokens` (one monotone integer).

## Next

CTXPACK-4304 `would_have_raw_tokens` shipped. Hang-off CTXPACK-4310 `session_pack_cite` omits STREAM body on exact hit (cite-by-digest). Not a sixth habit child.
