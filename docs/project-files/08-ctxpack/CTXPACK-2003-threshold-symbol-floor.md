# CTXPACK-2003 | Absolute symbol-count floor for STREAM-302 thresholding

**Type:** Ticket (epic CTXPACK-2000)
**Status:** Implemented
**Severity of the defect it closes:** Low impact, high honesty cost — one file in
the corpus was correctly reported as unfaithful and could not be fixed by any
documented remedy
**Depends on:** CTXPACK-1801 (`pack_context` comprehend + `detect_context_loss`),
CTXPACK-1904 (the escalation ladder this puts a floor under), CTXPACK-2002 (the
ratchet this change is the first to be measured against)

---

## 1. The problem, measured

STREAM-302 thresholding is a **percentile** cutoff, so it removes a *proportion*
of the stream — and the proportion does not shrink because the file is small.
CTXPACK-1904 answered the common case by re-packing a lossy file at
`[60, 40]`, but a percentile on a very small stream is coarse by construction, so
some files the ladder cannot reach.

The repro, measured live over MCP (`pack_context` `comprehend`, default cutoff)
**before** this change:

```json
{
  "path": "samples/hello/corpus/kotlin/04_point.kt",
  "pre_threshold_symbols": 4,
  "retained_symbols": 2,
  "body": "module\nclass Point\n",
  "effective_threshold_percentile": 40.0,
  "context_loss_recovered": false,
  "context_loss": true,
  "reduction_ratio": 0.9091
}
```

Four pre-threshold symbols. At cutoff 40 it keeps two, still reports
`context_loss`, and **no value in the ladder can fix it — only 0 would**. The
ladder deliberately stops at 40 (documented in CTXPACK-1904), so the file is
correctly reported as lossy rather than silently un-thresholded. That is honest
but not useful: its reduction was *already* 0.9091, so thresholding bought
~nothing and cost the file its faithfulness.

> **Scope note.** This deliberately touches STREAM-302 thresholding, which
> CTXPACK-1900 put out of scope. The justification is the measurement above, not
> preference, and the change is bounded to **a single guard on the existing
> ranking path**: the percentile math, `SEMANTIC_ANCHOR_SCORE`, the anchor
> exemption, `detect_context_loss` and the tokenizer are all untouched.

---

## 2. The fix: an absolute floor, not a lower percentile

`crates/symbotree-stream/src/rank.rs`, in `rank_symbol_stream_with_asg` where
`threshold_percentile` is applied:

```rust
let threshold_floor_applied =
    options.threshold_percentile.is_some() && pre_threshold_count < MIN_THRESHOLD_PRE_SYMBOLS;
```

Below `MIN_THRESHOLD_PRE_SYMBOLS` the cutoff is skipped entirely and the stream is
returned whole. Placing it here rather than inside `pack_context` means every
caller behaves the same way: the MCP tool, the CLI
`stream --threshold-percentile`, and the STREAM-304 benchmark path.

### N is sized by measurement, exactly as CTXPACK-1905 sized its caps

Pre-threshold symbol counts, measured with `stream --benchmark` at the default
cutoff:

| Corpus | Pre-threshold symbols |
|---|---|
| PARSER-101 polyglot corpus (110 files) | 1 – 38; **the repro is 4** |
| STREAM-304 benchmark fixtures (10 files) | **271 – 435** |

The two populations are two orders of magnitude apart, so any floor in `5..=270`
separates them. **5** is the *largest* value that keeps every polyglot-corpus file
at or above `TOKEN_REDUCTION_TARGET` once thresholding is skipped:

| Pre-threshold count | Un-thresholded reduction, corpus range | Admitted by a floor of… |
|---:|---|---|
| 1 (21 XML / SQL / Python files) | 0.9167 – 0.9839 | 2 and up |
| 3 | 0.7619 – 0.8261 | 4 and up |
| 4 (incl. the repro at **0.7879**) | 0.7742 – 0.8571 | **5** |
| 5 | 0.6667 – 0.7778 | 6 — `kotlin/06_service.kt` would land at **0.6667**, below the target |

So `5` is a measured boundary rather than a round number, and it sits 54× below
the smallest STREAM-304 fixture. `threshold_floor_sits_far_below_every_stream_304_fixture`
asserts that separation directly over all ten fixtures, so the constant cannot be
raised into the frozen suite by accident.

### Reported when it applies, and only then

`RankedSymbolStream::threshold_floor_applied` is `skip_serializing_if` false, and
the `pack_context` reply carries `threshold_floor_applied` per file plus
`threshold_floor_files` / `threshold_floor_min_symbols` at the top level **only
when the floor engaged**. A reply that was thresholded normally is byte-for-byte
what CTXPACK-1802 measured — the same discipline as CTXPACK-1904's
`effective_threshold_percentile`.

---

## 3. Verified

### The repro, live over MCP (after)

```json
{
  "path": "samples/hello/corpus/kotlin/04_point.kt",
  "pre_threshold_symbols": 4,
  "retained_symbols": 4,
  "body": "module\nclass Point\nfunc length\ncall kotlin\n",
  "threshold_floor_applied": true,
  "context_loss": false,
  "reduction_ratio": 0.7879
}
```

with `threshold_floor_files: 1`, `threshold_floor_min_symbols: 5`,
`threshold_percentile: 80.0` (the *requested* cutoff, still reported), and **no**
`threshold_escalated_files` — the ladder no longer fires for this file at all.
`comprehend_skips_thresholding_below_the_symbol_floor_on_04_point_kt` asserts all
of that by name, including `reduction_ratio >= 0.75` and the return of the
`func length` marker that `detect_context_loss` had found missing.

### The frozen numbers do not move

`CTXPACK-1802-session-report.json` comes back **byte-identical** (`diff` clean)
and `scripts/validate_session_accounting.sh` still reproduces it at
`session_reduction_ratio=0.4931`. That is the design constraint, not a
coincidence: every STREAM-304 fixture has 271+ pre-threshold symbols, so the floor
cannot engage on any of them. If the report had moved, the floor would have been
wrong — the report was not regenerated to accommodate it.

### The CTXPACK-2002 ratchet holds

This is the first change measured against the baseline CTXPACK-2002 created, which
is why the ticket order is load-bearing. `symbotree-real-repo-baseline --check`
reports `ratchet holds`:

| | Baseline (264 files) | With the floor |
|---|---:|---:|
| Overall aggregate | 0.9644 | **0.9645** |
| Overall min | 0.8948 | 0.8934 |
| Overall median | 0.9690 | 0.9690 |
| Below target / `context_loss` / clamped | 0 / 0 / 0 | 0 / 0 / 0 |
| CTXPACK-1904 escalations | 4 | 4 |

The re-run also says something stronger than "no regression": **the floor never
engages on real first-party code at all.** The smallest pre-threshold symbol count
across the whole 264-file corpus is **9**, against a floor of 5 — zero files below
it. And the only ten files whose reduction moved at all are exactly the ten this
ticket edited (`rank.rs` 0.9622 → 0.9660, `platform.rs` 0.9529 → 0.9537, the
orchestrator tests, and so on): this baseline measures the repository's own
sources, so editing them *is* editing the corpus. That is the churn
`RATCHET_TOLERANCE` exists for, and it accounts for the whole movement in the min
(`tests/test_catalog.py`, which is the corpus minimum, went 0.8948 → 0.8934
because this ticket rewrote its catalog assertions).

### The floor and the ladder never both apply

A floored file is never thresholded, so thresholding cannot have taken its
structure, so `detect_context_loss` has nothing to recover from and the ladder
cannot fire. That is asserted three ways: a `debug_assert!` at the
`pack_context` site, the named repro test, and
`threshold_floor_and_escalation_never_both_apply_across_the_corpus`, which walks
all 110 polyglot-corpus files and checks that no file is both floored and
escalated, that every floored file has fewer than 5 pre-threshold symbols and
came back faithful, and that every escalated file has at least 5.

### A pre-existing rough edge in the ladder, now pinned

That corpus sweep found something this ticket does **not** fix: CTXPACK-1904
escalation trades reduction for faithfulness, and on a very small file the trade
can cross the per-file target. Four corpus files recover at cutoff 40 *below*
`TOKEN_REDUCTION_TARGET`:

| File | Pre-threshold symbols | Reduction after escalation |
|---|---:|---:|
| `cpp/04_struct.cpp` | 10 | 0.6667 |
| `java/09_Lookup.java` | 17 | 0.6792 |
| `kotlin/08_counter.kt` | 7 | 0.7200 |
| `java/06_Service.java` | 8 | 0.7241 |

Every one has 7..=17 pre-threshold symbols, so the floor never touches them: this
is pre-existing behaviour of the ladder, not a consequence of this change, and it
qualifies the CTXPACK-1904 claim that "recovering context must not cost the
STREAM-304 per-file target" — which was only ever asserted on one TypeScript
snippet. Raising the floor to cover them is **not** the answer: at 6+ symbols the
un-thresholded reduction is itself below the target (see §2), so both paths lose,
and the honest choice is to keep faithfulness and record the cost. The set is
pinned by name in the test so the floor cannot quietly add to it and a future
ticket has a list to work from.

---

## 4. Invariants preserved

1. The percentile math, `SEMANTIC_ANCHOR_SCORE`, the anchor exemption (percentile
   still computed over non-anchor scores only), `detect_context_loss` and the
   `approx_cl100k` tokenizer are unchanged.
2. CTXPACK-1904's ladder is unchanged: `PACK_THRESHOLD_FALLBACKS = [60.0, 40.0]`,
   fields emitted only when an escalation happened.
3. CTXPACK-1903/1905 bounded replies: the new fields are bounded scalars, and
   `read_only_tool_replies_survive_the_dispatch_point_on_realistic_input` was
   extended to drive a floored file *through* the dispatch point, because a new
   tool-facing reply field is exactly what that guard exists to catch.
4. `pack_context` remains the one CTXPACK MCP tool; no schema change, so both
   accounting arms bill the same tool block; `samples/benchmark` still 10
   fixtures and `session-tasks.json` still 12 turns.
5. Public Cloud Run `autonomy-edge` tool list byte-for-byte unchanged;
   `pack_context` absent from the edge; no plaintext tokens.
6. Z3 / BMC / decoder gates untouched; no CACHE hashing change. (`symbotree-engine`'s
   BMC scope-narrowing helper propagates the new field rather than dropping it.)

---

## 5. Verification commands

```bash
cargo test -p symbotree-stream --lib rank
cargo test -p symbotree-daemon --lib pack_context_tests
bash scripts/validate_session_accounting.sh            # frozen report byte-identical
cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --check
python -m pytest python/symbotree_orchestrator/tests/test_pack_context_validate.py

# The repro over MCP, as a client sees it
python3 scripts/cursor_local_mcp.py --workspace .   # then initialize / tools/call
```

---

## 6. References

- Floor: `crates/symbotree-stream/src/rank.rs` (`MIN_THRESHOLD_PRE_SYMBOLS`)
- Reply surface: `crates/symbotree-daemon/src/platform.rs`
  (`PackFileReport::threshold_floor_applied`)
- Ladder it sits under: `CTXPACK-1904-snippet-threshold-context-loss.md`
- Ratchet it is measured against: `CTXPACK-2002-real-repo-baseline.md`
- Epic: `CTXPACK-2000-multi-client-readiness-honest-baselines.md`
