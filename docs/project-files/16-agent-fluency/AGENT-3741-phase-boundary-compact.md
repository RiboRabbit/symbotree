# AGENT-3741 | Phase-boundary compact hint on continuation

**Status:** implemented  
**Epic:** AGENT-3700 / research WORLD-4010 §3.10, §5 ticket AGENT-3741, §7 ECC strategic compact  
**Depends on:** AGENT-3717 continuation, AGENT-3722 Face (`next_move_plain` / `recovery_plain`)  
**Meters:** CTXPACK-4301 `tokens_per_goal`, CTXPACK-4304 `would_have_raw_tokens` (reuse; no third counter)  
**mcp_tools_new:** 0

Not a new MCP tool. No host `/compact`. No Cursor compact API. No 33rd playbook (`|P|≤32` byte-stable). No new `pack_context` mode.

---

## 1. Intent

WORLD-4010 §3.10 / §7: ECC is right that auto-compact **mid-surgery** is the failure mode, and that “strategic compact” must read **actual input+cache tokens**, not tool-call count. Fluency already has continuation (`compile --last-reply`) and a Face channel (`next_move_plain` / `recovery_plain`). 3741 hangs an **advisory English hint** off that rail at a **phase boundary** when last-reply meters say the session is hot.

WORLD-4010 Fluency mapping: “compact now” → phase-boundary `next_move_plain`. The calling agent **may** compact; Fluency does **not** compact the host session.

## 2. Frozen bound (do not SGD)

One integer, frozen here and in compiler constants:

| Constant | Value | Why |
|----------|-------|-----|
| `PHASE_BOUNDARY_COMPACT_TOKEN_BOUND` | **8000** | Daemon default pack response budget (`approx_cl100k`). Matches CTXPACK clamp, not a fitted threshold. |

Gate: last-reply carries `tokens_per_goal` **and/or** `would_have_raw_tokens` (top-level, else `get_session`), and `max(present meters) >= 8000`.

Fail-closed:

- both meters omitted → **no hint** (do not invent tokens)
- meters present but `max < 8000` → **no hint**
- never gate on step index, tool-call count, or “N hops”

## 3. Phase boundary (not every hop)

Hint **only** when continuation is a phase cut:

| Trigger | `continuation_kind` / shape |
|---------|------------------------------|
| Playbook `next_calls` exhausted | `done` (or empty `next_calls`) |
| Named miss | `named_miss` |
| Clamp recovery | `narrow_clamp` / `same_payload_retry` |
| Compound step NAV → READ | `advance` after a land/roam/travel/quest hop to a non-world-nav next call |

**Do not hint** when remaining `next_calls` still include world-nav (`land` / `roam` / `travel` / `probe` / `quest` / `evolve` / `merge`). R5: world-nav **advances**; it does not narrow-clamp. Do not steal AGENT-3740 connect/trace: after query 1, still emit query 2; after both names, still emit `mode=travel`.

`next_calls[]` stay unchanged. Follow-rate ≥ 0.95.

## 4. Face text

Frozen one-liner (WORLD-4010 §3.10):

```text
compact: phase boundary; reuse digest_id; do not re-land.
```

Appended to `face.next_move_plain` and `recovery_hint.note` (so `recovery_plain` already reads it). Flag: `recovery_hint.phase_boundary_compact=true`.

Must not mention `/compact`, “host compact”, or a new tool.

## 5. Reuse (do not rebuild)

- `compile_continuation` / `continuation_reply` / `face_next_move_with_hint` / Face envelope
- `parse_epoch.rs` stamp/peek of `tokens_per_goal` / `would_have_raw_tokens` (already on pack/query replies)
- Python lockstep Face + continuation
- Existing 3717 / 3722 / 3740 goldens: byte-stable when meters absent

## 6. Non-goals

Host `/compact`. New MCP `compact`. AGENT-3742 fingerprints, 3743 instincts, CACHE-4406 MinHash. Reopening WORLD-4011–4014 or AGENT-3740 emission. Catalog growth. Public `autonomy-edge` widen. Maturity pin rewrite. SGD on the compile path.

## 7. DoD

- [x] Phase-boundary continuation with live meters ≥ 8000 emits the Face compact hint
- [x] Below/absent meters emit none
- [x] `next_calls[]` unchanged; no new tool; no host compact
- [x] Job A / Mut / Ponytail / Council / 3740 query×2+travel first-compile Face unchanged when meters absent
- [x] Connect/trace `advance` after query 1 still emits query 2
- [x] Catalog `|P|≤32`; `mcp_tools_new=0`
