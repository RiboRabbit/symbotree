# CTXPACK-1804 | Bug: a shared daemon cites a schema prefix the client never got

**Type:** Bug (epic CTXPACK-1800)
**Status:** Fixed
**Severity:** Medium — the second client of a shared daemon reads the symbol
stream without ever receiving the marker vocabulary, and the agent rules
forbid it from asking again
**Found:** readiness review of the shipped CTXPACK-1802 delivery path, driving
`scripts/cursor_local_mcp.py` against a long-lived `symbotreed`
**Depends on:** CTXPACK-1801 (`pack_context` + once-per-session prefix),
CTXPACK-1802 (the Cursor bridges that carry it)

---

## 1. Summary

`pack_context` emits the ~1.9k-token static STREAM-304 schema prefix once per
`session_id` (`schema_emitted: true`) and afterwards sends only
`schema_ref: "symbotree-stream-schema-v1"`. That amortization is the whole
point of the prefix, and rule R4 tells clients never to request it again.

The daemon cannot tell its callers apart: each call is one short-lived HTTP
request over the socket (`Connection: close`), so a caller that omits
`session_id` lands in a single shared `"default"` scope for the process
lifetime. Neither bridge set an id, so with a **long-lived daemon shared by
more than one client**, only the first client ever received the prefix. Every
later client was handed a `schema_ref` for a schema it had never been sent, and
was forbidden by R4 from asking for it — so it read `op[ name]` marker lines
without the vocabulary that defines them.

This never showed up in the shipped happy path because the local bridge
autostarts a daemon and terminates it on exit, giving one process per client.
It appears as soon as an operator runs a persistent daemon (`--socket`, the
private-plane start script) or points several clients at one gateway.

## 2. Reproduction (measured, offline)

One `symbotreed` started by hand, then two bridge sessions against it:

| client | `schema_emitted` | prefix in reply |
|---|---|---|
| chat 1, no `session_id` | `true` | yes |
| chat 2, no `session_id` | **`false`** | **no** |
| chat 2, with an explicit `session_id` | `true` | yes |

## 3. Root cause

`DEFAULT_PACK_SESSION = "default"` in `platform.rs` is a per-process registry
key, and `scripts/cursor_local_mcp.py` / `scripts/cursor_remote_mcp.py`
forwarded `tools/call` params through untouched. The session identity exists
only on the client side — an MCP host starts one bridge process per server per
session — so the daemon default cannot be made correct on its own.

Note the alternative was rejected: making a missing `session_id` always emit
the prefix would re-pay ~1.9k tokens on *every* call for such clients, which is
the exact regression this epic exists to prevent.

## 4. Fix

Both bridges generate one opaque scope per process
(`default_session_id()` → `cursor-local-<12 hex>` / `cursor-remote-<12 hex>`)
and default it into `pack_context` arguments (`scope_pack_session`):

- a caller-supplied `session_id` always wins, so a host that tracks its own
  chat ids keeps them;
- every other tool passes through untouched;
- blank / malformed `arguments` are treated as absent rather than indexed into;
- `--session-id` (or `SYMBOTREE_PACK_SESSION_ID`) pins the scope for operators
  and tests.

Daemon behavior, the tool schema, and the agent rules are unchanged, so the
committed session-accounting numbers still hold: the fix shapes one argument a
client should always have been sending.

## 5. Verification

After the fix, on one shared long-lived daemon:

| client | prefix on first call | prefix on second call |
|---|---|---|
| chat 1 | yes | no |
| chat 2 | yes | no |
| chat 3 | yes | no |
| chat 4, explicit host id | yes | no |
| chat 5, same host id again | no | no |

Amortization is preserved *within* a session and correctness restored *across*
sessions; chat 5 shows an explicitly-scoped host still owns its own continuity.

`tests/test_cursor_bridge_session_scope.py` covers the argument shaping for
both bridges without a daemon, socket, or network. The contract is asserted in
`scripts/validate_session_accounting.sh`,
`scripts/smoke_cursor_default_on.py`, and the LangGraph
`session_accounting_validate` node.

## 6. Invariants (unchanged)

1. `pack_context` remains the one CTXPACK MCP tool; comprehend/edit, the
   dispatch-point budget clamp, and the once-per-session prefix rule are
   untouched.
2. No daemon, STREAM-301..304, tokenizer, or CACHE change; the committed
   `CTXPACK-1802-session-report.json` numbers are unaffected.
3. Public Cloud Run `autonomy-edge` tool list unchanged; `pack_context` stays
   off the edge (the remote bridge fix serves the private `autonomy` preset).
4. No heal / promote / release or SELFOPT surface touched; the scope is an
   opaque random id, never a token, path, or other secret material.
