# CTXPACK-1903 | Bug: `query_ast_node` replies outgrow the budget that clamps them

**Type:** Bug (epic CTXPACK-1900)
**Status:** Fixed
**Severity:** High — rule R3's documented `query_ast_node` → `pack_context edit`
flow dead-ends on an ordinary file: the reply a client needs comes back as a
`clamped: true` preview with no structured rows, and R5 tells it to narrow a
request that has no narrower form
**Found:** client-readiness review after CTXPACK-1901/1902, driving
`scripts/cursor_local_mcp.py` as a stdio MCP client against the workspace daemon
**Depends on:** CTXPACK-1801 (`pack_context` + the dispatch-point response budget
clamp), CTXPACK-1803 (the `node_id` disambiguation flow that leans on this call)

---

## 1. Summary

Two `query_ast_node` reply shapes had a size that scaled with the file, while
the CTXPACK-1801 response budget clamp sits at a fixed 8,000 `approx_cl100k`
tokens:

1. **The default (whole-file) index** enumerated *every* cached node
   (`node_id`, `kind`, `hash`), so it grew linearly with node count.
2. **The `hash` lookup** enumerated *every* node sharing a structural H_node,
   each row carrying two 64-character hashes plus four numeric fields.

Past the budget, the clamp replaces the whole payload with
`{ok, tool, clamped: true, budget_tokens, original_tokens, preview}` — correct
by design, but it means the reply contains no `nodes`, no `matches`, and no
`root_hash`. A client following rule R3 ("resolve the hash with
`query_ast_node`") gets nothing it can act on, and rule R5 tells it to *narrow*
a call that had no narrowing argument left to add.

Shape 2 is the sharper edge, because it is exactly what CTXPACK-1803 tells a
client to do after an ambiguity refusal: the refusal names up to 20 candidates
and says "re-issue with `node_id` (from `query_ast_node`)" — and on a real file
that follow-up call was the one that clamped.

The workaround was already visible in our own test suite:
`crates/symbotree-daemon/tests/daemon_rpc.rs` resolves by `name` with the
comment *"not the full-file node dump, which the same budget clamp would rightly
clip for a file this size"*. The clamp was right; the reply shape was wrong.

## 2. Reproduction (measured, live over MCP)

`initialize` → `tools/call query_ast_node`, default budget, before the fix:

| Call | Nodes / sites | Reply |
|---|---:|---|
| `{path: crates/symbotree-daemon/src/platform.rs}` | 29,985 nodes | **clamped**, `original_tokens` 39,454+ |
| `{path: samples/typescript/ledger_panel.tsx}` | 1,637 nodes | **clamped**, `original_tokens` 39,454 |
| `{path: samples/benchmark/r00_payments_ledger/main.cpp, hash: <shared>}` | 279 sites | **clamped**, `original_tokens` 14,020 |
| `{path: samples/hello/corpus/typescript/01_greet.ts}` | 64 nodes | ok |

```text
tsx 1637 nodes -> keys: ['budget_tokens', 'clamped', 'ok', 'original_tokens', 'preview', 'tool']
   CLAMPED: original_tokens=39454 budget=8000
```

A benchmark fixture from the shipped STREAM-304 suite is enough to trigger it,
so this is not an edge case reachable only on unusually large files.

## 3. Root cause

`platform::query_ast_node` built both collections with an unbounded
`.map().collect()` over `AstCache::node_hashes` / `AstCache::nodes_by_hash`.
Neither had a cap, and neither reported a total, so the clamp at the dispatch
point was the only thing standing between a client and a 196,000-token reply —
and its only available response was to discard the payload.

The underlying cache APIs are correct and unchanged: enumerating every node, and
every site sharing a structural hash, is what they are for. The bug is that an
MCP reply is a *budgeted* surface and these two were not written as one.

## 4. Fix

Bound both shapes by construction, and make a bounded reply say so:

- `MAX_INDEXED_NODES_REPORTED = 100` rows for the default index;
  `MAX_HASH_MATCHES_REPORTED = 40` rows for a `hash` lookup — the same posture
  and roughly the same size as CTXPACK-1803's existing
  `MAX_EDIT_CANDIDATES_REPORTED` bound on ambiguity refusals.
- Totals are still reported, so a caller can distinguish "40 sites" from "40 of
  279 sites": `indexed_node_count` / `returned_node_count` /
  `index_truncated`, and `match_count` (unchanged meaning: sites that matched)
  alongside `returned_match_count` / `matches_truncated`.
- A truncated reply carries `narrow_with`: the narrowing arguments that already
  exist on the tool schema, in the order rule R3 uses them (`name`, then
  `hash`, then `node_id`, then `pack_context mode=comprehend` for whole-file
  reading). The clamp's "narrow, do not retry" posture now has something to
  point at.
- Replies that already fit are byte-for-byte unchanged apart from the new
  counters, and their truncation flags are `false` with no `narrow_with`.

**No tool-schema change and no agent-rules change.** Both are billed by the
CTXPACK-1802 accounting harness, so leaving them alone keeps
`CTXPACK-1802-session-report.json` byte-identical — verified by re-running
`scripts/validate_session_accounting.sh`. Rule R3 already says to resolve "by
name or node id", so the shipped guidance needed no edit to match the fix.

Deliberately *not* done: adding `limit` / `offset` / `kind` arguments. That would
grow the `query_ast_node` schema, which both arms of the session measurement pay
for on every request, to page through a dump that no client flow needs — the
symbol stream from `pack_context mode=comprehend` is the whole-file reading
surface, and `name` / `hash` / `node_id` are the addressing ones.

## 5. Verification

Live over MCP at the **default** budget, after the fix:

```text
platform.rs default index at the DEFAULT budget:
  clamped: False | node_count 31875 | returned 100 | truncated True
  root_hash present: True | narrow_with: 4

main.cpp hash enumeration at the DEFAULT budget:
  clamped: False | match_count 279 | returned 40 | truncated True
```

Two unit tests assert the property rather than the constant, so a future reply
field that reinflates either shape fails the build:

- `query_ast_node_replies_fit_the_default_budget_on_the_largest_first_party_file`
  — tokenizes both replies for the repo's largest first-party source file and
  asserts each is below `DEFAULT_RESPONSE_BUDGET_TOKENS`, that the totals are
  still reported, and that the reply survives the real dispatch point unclamped.
- `query_ast_node_still_returns_complete_replies_when_they_fit` — a small file
  keeps a complete index and a named lookup a complete match set, with the
  truncation flags off.

## 6. Invariants (unchanged)

1. `pack_context` remains the one CTXPACK MCP tool; comprehend/edit, the
   dispatch-point budget clamp, the once-per-session prefix, CACHE-203 masking,
   and the CTXPACK-1803 refusal + `node_id` disambiguation + echoed identity are
   untouched.
2. No tool-schema, agent-rules, STREAM-301..304, tokenizer, or CACHE change; the
   committed `CTXPACK-1802-session-report.json` is byte-identical.
3. Public Cloud Run `autonomy-edge` tool list unchanged — note `query_ast_node`
   *is* on the edge, so this fix also stops the public endpoint from returning
   an unbounded reply, without changing which tools it exposes.
4. No heal / promote / release or SELFOPT surface touched; Z3 / BMC / decoder
   gates unchanged.
