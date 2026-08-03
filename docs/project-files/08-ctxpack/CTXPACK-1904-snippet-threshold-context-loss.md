# CTXPACK-1904 | Bug: the default threshold reports context loss on snippet-sized files

**Type:** Bug (epic CTXPACK-1900)
**Status:** Fixed
**Severity:** Medium — every small file costs the client an extra round trip, and
an agent that ignores rule R4b reasons from a stream the tool itself declared
unfaithful
**Found:** client-readiness review after CTXPACK-1901/1902, measured over the
PARSER-101 polyglot corpus
**Depends on:** CTXPACK-1801 (`pack_context` comprehend + `detect_context_loss`),
CTXPACK-1901 (which surfaced it on the TypeScript corpus)

---

## 1. Summary

STREAM-302 thresholding is a **percentile** cutoff, so it always removes a
proportion of the stream — the proportion does not shrink because the file is
small. On a snippet the default 80th-percentile cutoff keeps only the top two or
three symbols, and the one `return` marker goes with the rest;
`detect_context_loss` then correctly reports `context_loss: true` because the
pre-threshold stream had control flow and the thresholded one does not.

The tool was honest and the rules had an answer — R4b says *"re-pack that path
with a lower `threshold` (e.g. 60, then 40) until `context_loss` is false"* — but
the cost of that honesty landed on every client, on every small file, as an extra
round trip. Small files are common, so this is the most frequently hit rough edge
of the shipped surface, and the failure mode when an agent skips R4b is the worst
kind: reasoning from a stream the tool already said was lossy.

This is **not** language-specific. It was noticed on the CTXPACK-1901 TypeScript
corpus, but JavaScript and Python snippets of the same size behave identically —
which is why CTXPACK-1901 shipped a JavaScript control assertion alongside it.

## 2. Reproduction (measured, before the fix)

`pack_context mode=comprehend` at the default cutoff, over the PARSER-101 corpus:

| Fixture | Pre-threshold symbols | Retained | Ops retained | `context_loss` |
|---|---:|---:|---|---|
| `typescript/01_greet.ts` | 11 | 3 | `module, func, decl` | **true** |
| `javascript/01_greet.js` | 6 | 2 | `module, func` | **true** |
| `python/01_greet.py` | 11 | 3 | `module, func, if` | false |
| `tsx/01_greet.tsx` | 9 | 3 | `module, class, func` | **true** |
| `samples/typescript/ledger_service.ts` (module-scale) | 279 | 65 | full control flow | false |

Module-scale files are unaffected — enough survives the cutoff — which is why the
STREAM-304 benchmark suite never showed it.

## 3. Root cause

`pack_context_comprehend` ran exactly one ranking pass per file at the requested
threshold, then reported whatever `detect_context_loss` said about it. There was
no second attempt, so the only actor able to apply R4b's remedy was the client —
one network round trip, one more model turn, and one more chance to skip it.

The percentile math itself is correct and is deliberately **not** changed here:
STREAM-302's ranking internals are out of scope for this epic, and altering the
cutoff semantics would move every number CTXPACK-1802 measured.

## 4. Fix

`pack_context` performs the documented remedy itself. When a file reports
`context_loss` at the requested cutoff, it is re-packed at
`PACK_THRESHOLD_FALLBACKS = [60.0, 40.0]` — *exactly* the values rule R4b names —
stopping at the first cutoff that clears the loss:

- fallbacks at or above the requested threshold are skipped, so an explicitly low
  request is never escalated upward;
- the ladder stops at 40 rather than dropping thresholding altogether, because
  the STREAM-304 per-file reduction target has to keep holding — a file still
  lossy at 40 is reported as lossy, not silently un-thresholded, and R4b remains
  the client's fallback for that case;
- the reply stays auditable: `threshold_percentile` is still the *requested*
  cutoff, while the file carries `effective_threshold_percentile` and
  `context_loss_recovered`, and the reply carries `threshold_escalated_files` and
  the `threshold_fallbacks` ladder that was used.

Those new fields are emitted **only when an escalation happened**, so a reply
that needed none is byte-for-byte what CTXPACK-1802 measured. That matters
because every packed reply is billed by the accounting harness: the committed
`CTXPACK-1802-session-report.json` is unchanged and still reproduces at
`session_reduction_ratio=0.4961`, verified by
`scripts/validate_session_accounting.sh`.

No rules change either — R4b still describes the semantics correctly and is still
the documented behaviour for a file that is lossy even at 40. The daemon now just
does the first two rungs for the client.

## 5. Verification

After the fix, the corpus comes back with `context_loss: false` throughout, with
the escalation announced per file:

| Fixture | Effective cutoff | `context_loss_recovered` | Reduction |
|---|---:|---|---:|
| `javascript/01_greet.js` | 40 | true | 0.8235 |
| `javascript/05_async.js` | 60 | true | 0.8710 |
| `typescript/01_greet.ts` | one of 60 / 40 | true | ≥ 0.75 |

`comprehend_recovers_snippet_context_loss_at_a_lower_cutoff` asserts the whole
contract: the snippet recovers, the effective cutoff is one of the documented
fallbacks and is below the requested one, the requested cutoff is still reported,
the recovered stream actually carries the control flow that was lost, the per-file
STREAM-304 target still holds, an enterprise fixture gains **no** extra fields,
and a request already at 40 is not escalated. The CTXPACK-1901 corpus test and
its JavaScript control now assert recovery rather than loss.

## 6. Invariants (unchanged)

1. `pack_context` remains the one CTXPACK MCP tool; the comprehend/edit contract,
   the dispatch-point budget clamp, the once-per-session prefix, CACHE-203
   masking, and the CTXPACK-1803 identity contract are untouched.
2. STREAM-301..304 ranking internals, the `approx_cl100k` tokenizer, and CACHE
   hashing are unchanged — the fix re-runs the existing ranking pass at an
   existing documented cutoff.
3. No tool-schema and no agent-rules change; the committed session report is
   byte-identical.
4. Public Cloud Run `autonomy-edge` tool list unchanged; `pack_context` stays off
   the edge. No heal / promote / release or SELFOPT surface touched.
