# CTXPACK-1905 | Bug: `run_sast_scan` replies outgrow the budget in two directions

**Type:** Bug (epic CTXPACK-1900)
**Status:** Fixed
**Severity:** Medium — a batch scan past ~100 files, or a single widely-edited
file, loses every per-file result to the response clamp. Milder than
CTXPACK-1903 because the caller chose the batch size and so "narrow the request"
is genuinely actionable, but the reply carried no bound, no totals, and no hint
**Found:** probing for further instances of the CTXPACK-1903 defect class after
fixing it — the readiness question "is that bug a one-off?" answered live over MCP
**Depends on:** CTXPACK-1801 (dispatch-point response budget clamp), CTXPACK-1903
(the same defect class, and the reply-shape pattern reused here)

---

## 1. Summary

`run_sast_scan` built one result row per requested path, with no cap, and each row
embedded two unbounded node-id arrays. Its reply therefore grew in **two
independent directions**:

1. **batch width** — one row per path, so the reply scaled with how many files
   were scanned;
2. **edit depth** — `changed_node_ids` and `invalidated_node_ids` scaled with how
   much of a file changed, independently of the batch.

Both directions crossed the fixed 8,000-token `DEFAULT_RESPONSE_BUDGET_TOKENS`
clamp, and past it the clamp replaces the payload with a `clamped: true` preview —
so a scan reported nothing about any file.

`run_sast_scan` is on the public Cloud Run `autonomy-edge` allowlist, so this was
reachable from the public endpoint, not only from a local workspace session.

## 2. Reproduction (measured, live over MCP, default budget)

| Call | Reply |
|---|---|
| 40 repo `.rs` files, first scan | 3,333 tokens, ok |
| 99 repo `.rs` files, first scan | 10,487 tokens → **clamped** |
| 120 mid-size files, first scan | **clamped** |
| 60 mid-size files, rescan with edits | 8,284 tokens → **clamped** |
| **1** file (3,000 lines), rescan after a wide edit | 3,198 tokens for a single row — 499 `changed_node_ids`, 1,036 `invalidated_node_ids` |

The last row is the important one: batch width alone does not explain it. A single
file can consume 40% of the whole budget, so roughly three such files would clamp
a scan that passed only three paths.

## 3. Root cause

Same shape as CTXPACK-1903, in a different handler: an MCP reply is a *budgeted*
surface, and this one was assembled with unbounded `Vec` pushes —
`results.push(...)` per path, and `diff.changed_node_ids()` /
`diff.invalidated_node_ids` verbatim per row.

The CACHE-202 diff APIs are correct and unchanged; enumerating every invalidated
node is what they are for. Only the transport was wrong.

## 4. Fix

Bound both directions, and keep the verdict independent of the bound:

- `MAX_SCAN_RESULTS_REPORTED = 30` rows, `MAX_SCAN_NODE_IDS_REPORTED = 16` ids per
  array. Both are sized by measurement, not taste: the two dimensions
  *multiply*, so 50 rows at 64 ids measured 17,946 tokens and 50 rows at 16 ids
  still measured 8,343 — over budget. 30 rows at 16 ids lands near 5,000, leaving
  headroom for a caller that passes a smaller `budget_tokens` of its own.
- **The aggregates are computed over every path regardless** — `scanned`,
  `changed_files` and `failures` are unaffected by the row bound, so a bounded
  reply narrows the detail and never the finding.
- Exact counts survive in full beside the sampled arrays:
  `changed_subtrees`, `changed_node_count`, and a new `invalidated_node_count`.
  A row whose arrays were cut says so (`changed_node_ids_truncated`,
  `invalidated_node_ids_truncated`, `changed_node_ids_total`).
- `returned_result_count` / `results_truncated` mirror CTXPACK-1903's index
  fields, and a truncated reply carries `result_limit`, `node_id_limit` and a
  `narrow_with` hint.
- **Which rows survive is chosen, not arbitrary.** Failed and changed rows are
  kept ahead of unchanged ones — "nothing happened here" is the row a caller can
  most afford to lose, and a parse failure is the row it can least afford to —
  with input order preserved among the survivors.

Which finding is primary decided the ids-versus-rows trade: for a differential
scan it is *which files changed*, and the counts are exact regardless, so the ids
are a sample for orientation while `query_ast_node` / `pack_context` remain the
surfaces that address individual spans. The `narrow_with` hint says exactly that
rather than promising a drill-down the tool does not offer.

No tool-schema change and no agent-rules change, so
`CTXPACK-1802-session-report.json` is byte-identical.

## 5. Verification

Live over MCP at the **default** budget, after the fix:

```text
120 files, first scan             tokens~2663  clamped=False scanned=120 changed=120 returned=30 truncated=True
120 files, rescan all changed     tokens~5093  clamped=False scanned=120 changed=120 returned=30 truncated=True
  narrow_with: 4 | result_limit: 30 | node_id_limit: 16
99 repo .rs files                 tokens~2785  clamped=False scanned=99  changed=99  returned=30 truncated=True
1 big file, wide edit             tokens~ 300  clamped=False scanned=1   changed=1   returned=1  truncated=False
  changed_node_count=7058 (ids sampled: 16) invalidated_node_count=1139 (ids sampled: 16)
```

The widely-edited single file drops from 3,198 to 300 tokens while keeping its
exact counts, and the 120-file batch reports all 120 scanned and all 120 changed
from 30 rows.

`run_sast_scan_reply_fits_the_default_budget_for_a_large_changed_batch` asserts
both dimensions, that the aggregates cover the whole batch, that only changed rows
survive truncation, and that the reply passes the real dispatch point unclamped.

## 6. The guard that was missing

CTXPACK-1903 and CTXPACK-1905 are the same defect twice, and both were invisible
for the same reason: the unit tests called the handlers directly and never crossed
`dispatch_tool`, where the clamp lives. Neither the workspace test suite nor CI
would have caught either one.

`read_only_tool_replies_survive_the_dispatch_point_on_realistic_input` closes
that: it drives the read-only tools **through the dispatch point** on realistic
workspace input — the largest first-party source file, a whole crate's worth of
sources — and fails if any reply comes back clamped, naming the handler to bound.
It is the regression net the first two bugs needed, and it is cheap enough to keep.

## 7. Invariants (unchanged)

1. `pack_context` remains the one CTXPACK MCP tool; its comprehend/edit contract,
   the dispatch-point clamp, the once-per-session prefix, CACHE-203 masking and
   the CTXPACK-1803 identity contract are untouched.
2. No tool-schema, agent-rules, STREAM-301..304, tokenizer, or CACHE change; the
   CACHE-202 diff APIs are unchanged and the committed session report is
   byte-identical.
3. Public Cloud Run `autonomy-edge` tool list unchanged — `run_sast_scan` stays on
   it, now with a bounded reply; `pack_context` stays absent from it.
4. No heal / promote / release or SELFOPT surface touched; Z3 / BMC / decoder
   gates unchanged.
