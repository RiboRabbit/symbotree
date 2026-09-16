# AGENT-3735 | live_model_soak_label

**Status:** pending  
**Epic:** AGENT-3730  
**mcp_tools_new:** 0  
**Depends on:** AGENT-3730, CACHE-4501

---

## Aim

Keep `MockBackend` as default. Opt-in live private-plane turns (`SYMBOTREE_LIVE_MODEL=1` or equivalent) may collect a **new** CACHE-4501 evidence JSON labeled `source: mock|live`. Rank-1 still holds (no raw source to the remote model). Ghost still serves nothing.

Do **not** implement CACHE-4502. Unpark 4502 only if a later **live** soak clears `n≥50` and `would_hit_rate≥0.25` **and** the user asks.

## Mechanism

Default meter and default evidence are `source: mock`. Unset / `0` / `false` `SYMBOTREE_LIVE_MODEL` is fail-closed mock. The committed soak stays `n=26`, `hits=4`, `would_hit_rate≈0.1538`, `gate_pass=false`. `MockBackend` remains the default intent backend; local/cloud backends still fall back to mock without keys.

`SYMBOTREE_LIVE_MODEL=1` (or `true` / `on` / `yes`) stamps a **new** observation `source: live`. Live turns may write `CACHE-4501-ghost-completion-meter-evidence-live.json`. They must not overwrite the mock n/hits as if they were live.

Hang-off stays `parse_epoch.rs` (`ghost_meter_source`, `stamp_ghost_completion`). No `retrieve_completion`. No completion store. STREAM `session_pack` unchanged. Public `autonomy-edge` unchanged.

## Acceptance

1. Default path (no `SYMBOTREE_LIVE_MODEL`): evidence `source: mock`; `gate_pass` false; CACHE-4502 parked.
2. Opt-in live path documented and fail-closed when unset.
3. Fluency 3731/3732/3733 goldens stay green. AGENT-3734 harbor untouched.
4. `mcp_tools_new=0`. ErrorId cap=20.

## Next

CACHE-4502–4505 stay **parked**. Phase 56 five complete after this ticket ships (`next_open(56)=None`).

## Non-goals

Completion store; `retrieve_completion`; public-edge model replay; AES-GCM.
