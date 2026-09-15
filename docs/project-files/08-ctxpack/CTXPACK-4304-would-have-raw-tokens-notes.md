# CTXPACK-4304 | would_have_raw_tokens

**Status:** implemented  
**Epic:** CTXPACK-4300  
**Catechism name:** `would_have_raw_tokens` (Set 1 §465–§466)  
**Park id:** PARK-S1-5  
**mcp_tools_new:** 0

## Aim

Exactly **one** session-scoped monotone integer = cumulative uncompressed tokens of what the session covered (including dropped + refused raw). Ratios derived. Never a prose lecture.

## Council plan (MODE 1, settled)

Assumptions: reuse 4201 parse-epoch + 4301 session ledger; 4301 shadow still does not refuse; 4302 histogram stays bounded / empty-silent / no security names; 4303 reuse key unchanged; public-edge stays inspect-only.

| Lens | Verdict |
|------|---------|
| Systems Architect | Same 4301 session memo. No new cache crate. No KERNEL-42 reopen. |
| Senior Dev | Extend `FirstToolState` + `stamp_first_tool_telemetry`. Skip STREAM PageRank rewrite. |
| Algorithmic Master | O(1) saturating add. Integer = existing `raw_tokens` (dropped included). No second integer. No BLAKE3. |
| QA* | Same-bytes miss still red (4303); inverted decrease goes red; a 21st ErrorId goes red; public-edge widen goes red. |
| Security | No new MCP tool. No ErrorId. No public-edge widen. Shadow still does not refuse. |

## Mechanism

`add_would_have_raw_tokens` / `peek_would_have_raw_tokens` in `parse_epoch.rs`. `stamp_first_tool_telemetry` adds this reply's `raw_tokens` once (not `stream_tokens`). Honesty: `would_have_raw_tokens`. Complexity O(1).

## Soak

Monotone; includes dropped (`raw` not `stream`); refused-raw still counts and `ok` stays true; inverted decrease goes red.

## Ponytail

Ceiling: same in-process `Mutex<HashMap>` cap 256; isolate on unique keys; no process-wide wipe.  
Upgrade = CTXPACK-4305 `use_pack_context_refuse` (implemented; flag-off; ErrorId alias).

## Next

CTXPACK-4305 `use_pack_context_refuse` is implemented. Phase 53 `next_open` empty. Do not open a sixth habit child.
