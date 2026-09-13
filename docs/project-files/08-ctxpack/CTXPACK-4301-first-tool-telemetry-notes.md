# CTXPACK-4301 | first_tool_telemetry

**Status:** implemented  
**Epic:** CTXPACK-4300  
**Catechism name:** `first_tool_telemetry` (Set 1 §461–§463)  
**Park id:** PARK-S1-2  
**Priority:** 254  
**mcp_tools_new:** 0

---

## Aim

Daemon counters: first MCP tool per goal × tokens-per-goal, plus a `would_refuse` **shadow bit** that logs the ticket-5 predicate and refuses **nothing**.

## Before / after

| Before | After |
|--------|-------|
| No first-tool / would-refuse evidence | `first_tool`, `tokens_per_goal`, `would_refuse`, `would_refuse_count` on pack/query/dispatch replies |

## Council plan (MODE 1, settled)

| Lens | Verdict |
|------|---------|
| Systems Architect | Session-keyed ledger next to 4205 `get_session`. Shadow only. |
| Senior Dev | Reuse `parse_epoch.rs` `Mutex<HashMap>` (cap 256). Hook comprehend/edit/query + dispatch. |
| Algorithmic Master | O(1) note/add/stamp. Predicate: packable ∧ `byte_len > 8KiB` ∧ not verbatim oath ∧ pack available. |
| QA* | First tool not overwritten; tokens monotone; large packable fires shadow and `ok` stays true. |
| Security | No new MCP tool. No ErrorId. No public-edge widen. No security-name claims on the reply. |

## Acceptance

1. Counters exist; `would_refuse` logs and does not refuse.  
2. Second tool in the same session does not overwrite `first_tool`.  
3. `tokens_per_goal` is monotone.  
4. KERNEL-4201..4205 soaks still green.  
5. Phase 52 `next_open` empty; Phase 53 `next_open` is the next pending habit ticket.

## Paths

`crates/symbotree-daemon/src/parse_epoch.rs`, `crates/symbotree-daemon/src/platform.rs`

## Next (Ponytail)

CTXPACK-4302 `omitted_kinds_histogram`: top-5 Tree-sitter kinds + `other_count`; kinds+counts only.
