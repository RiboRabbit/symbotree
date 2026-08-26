# SYMBODOC-3903 | Pack-reply ring of 8 (`since=turn:N`)

**Type:** Ticket  
**Status:** Implemented (K=8; `since=turn:N` intercept before roam)  
**Priority:** 215  
**Depends on:** SYMBODOC-3901  
**Epic:** SYMBODOC-3900  
**Does not:** persist across sessions; store `schema_prefix`; increment turn on rewind; feed Evict_B / surgery; reuse `roam(since=H(S))` or `docs_hs_registry`.

## Intent

Feature **C**. An agent can ask for a **previous successful pack body** from this session. The last 8 are kept. Older turns refuse. If the world moved, the body comes back marked stale.

## Build

Session-local FIFO, key `(session_id, turn_seq)`:

- On every `pack_context` reply with `ok=true` (docs **and** code): push `{turn_seq, body, stored_H_S, schema_ref}`. Evict oldest when length \(>8\).
- `turn_seq` increments only on those successful packs. Rewind does **not** increment.
- **Never** store `schema_prefix`. Store `schema_ref` only.

**Intercept** at the top of `pack_context` (before world roam / docs dispatch), when `since` matches:

- `turn:<unsigned>` , or
- all-digit token with \(1\le N\le 10^6\) (so a 64-hex \(H(S)\) never matches)

Then:

| Condition | Reply |
|-----------|--------|
| \(N\) in window | `ok=true`, body replay, `stale=(live_H_S!=stored_H_S)` |
| \(N\) out of window / never existed | `ok=false`, `refuse_code=turn_journal_miss` — **not** a silent empty roam |
| Session unknown | miss (same refuse) |

**[Senior Developer]** Do not treat a missing ring entry as `empty_delta=true`. That would look like “world unchanged” and is the exact lie this ticket exists to prevent.

**Complexity.** Push/pop \(O(1)\); lookup \(O(8)\); space \(O(8\cdot |body|)\le 64\mathrm{k}\) tokens worst-case under the 8000 dispatch clamp.

## Tests

| # | Case | Expect |
|---|------|--------|
| 1 | Turns \(1..9\) then `since=turn:1` | miss (`ok=false`) |
| 2 | Same session `since=turn:k` for \(k=2..9\) | hit; body equals stored |
| 3 | `since=turn:9` after evolve that changes \(H(S)\) | hit + `stale=true` + both digests |
| 4 | `since=<64-hex H(S)>` | **not** intercepted; existing roam/evolve |
| 5 | Rewind | `turn_seq` unchanged; Evict_B counters unchanged |
| 6 | Docs cite `ok=true` then rewind | journaled (D27) |
| 7 | `ok=false` refuse | **not** journaled |
| 8 | First-pack `schema_prefix` | ring entry has `schema_ref` only |

## Metrics / acceptance

| Metric | Target | Measured how |
|--------|-------:|--------------|
| Window after \(T=9\) | miss 1; hit 2..9 | tests 1–2 |
| False roam intercept on hex `since` | \(0\) | test 4 |
| Stale flag accuracy | \(1.0\) on forced \(H(S)\) change | test 3 |
| Prefix stored | \(0\) | test 8 |
| `mcp_tools_new` | \(0\) | existing |

## Falsifiers

Silent miss (empty roam); journaling `schema_prefix`; rewind increments turn; `since=H(S)` broken; ring on disk / cross-session; new mode enum.

## Catalog

`depends_on: [SYMBODOC-3901]`. Preferred ship order: after 3902 so a journaled cite already carries clamp honesty.
