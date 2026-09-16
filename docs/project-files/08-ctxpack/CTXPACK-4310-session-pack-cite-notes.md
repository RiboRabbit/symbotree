# CTXPACK-4310 | session_pack_cite

**Status:** implemented  
**Epic:** CTXPACK-4310 (hang-off of CTXPACK-4303; **not** a sixth Phase-53 habit child; **not** AGENT-3736)  
**Parent:** CTXPACK-4303 `session_pack_reuse`  
**Catechism name:** `session_pack_cite`  
**mcp_tools_new:** 0

## Aim

Exact `session_pack_reuse=hit` must not replay `files[].body`. Cite the prior comprehend by `digest_id` + `schema_ref`. Same tool. Same mode. Same 4303 digest ‖ cutoff ‖ schema key.

## Contract

Trigger: `PackedFile.pack_reuse_hit == true`. Existing `stamp_session_pack_reuse(Hit)` stays.

On a hit file: omit `files[i].body` (absent key, not a fake empty stream). Keep path, language, `stream_tokens`, `raw_tokens`, `reduction_ratio`, `context_loss`, retained/pre/anchor counts. Stamp `files[i].body_cited=true`.

Reply-level: `session_pack_reuse=hit`, `digest_id` bit-identical to the miss that filled the memo, `schema_emitted=false`, `schema_ref=symbotree-stream-schema-v1`, `pack_serialize_count` still 1, `parse_count==1`.

`stream_tokens` / `would_have_raw_tokens` stay honesty for the cited stream size. Do not zero them. Delivered tokens fall because the body is gone; do not lie about `reduction_ratio`.

Mixed batch: omit body only on hit files; miss files still carry body. `session_pack_reuse=hit` only when every file hit (`reuse_hit_all`).

Near (`CACHE-4404`): keep body. Near is not identity. Never cite-omit on `pack_reuse_near`.

Touch / cutoff / schema miss: body present (existing 4303).

Edit mode: unchanged. Verbatim subtree. Never cite-omit edit.

## Model rule

`session_pack_reuse=hit` + `body_cited` ⇒ reason from the **prior** comprehend in this session with the same `digest_id`. Do not invent source. Do not re-request the same payload (`same_payload_retry`).

## Mechanism

`pack_context_comprehend` omits `PackFileReport.body` when `packed.pack_reuse_hit`. `pack_file_at_threshold` still skips serialize on hit (4303). Reuse memo key unchanged (no BLAKE3; 4302 histogram stays out of the digest).

## Hang-off (do not gold-plate)

Not a sixth CTXPACK-4300 child. `next_open(53)` / `next_open(56)` stay None. CACHE-4502 stays parked. No new MCP tool or `pack_context` mode. Public `autonomy-edge` unchanged.

## Next

CACHE-4502 stays parked. Do not unpark retrieve_completion / AES-GCM.
