# CTXPACK-2000 | Multi-Client Readiness & Honest Baselines

**Type:** Epic (post–CTXPACK-1900)
**Status:** Complete (CTXPACK-2001 + CTXPACK-2002 + CTXPACK-2003 delivered)
**Owner role:** Principal Architect
**Depends on:** CTXPACK-1801 (`pack_context` + dispatch-point clamp), CTXPACK-1802 (default-on rules, prompt pack, accounting harness), CTXPACK-1803 (edit-mode disambiguation), CTXPACK-1804 (per-client session scope), CTXPACK-1901 (TS/TSX coverage), CTXPACK-1902 (measured economics), CTXPACK-1903/1905 (bounded replies), CTXPACK-1904 (threshold escalation), STREAM-301..304, CACHE-201..203
**Outcomes:** the packed-context discipline travels to clients other than Cursor, the numbers the repository publishes say what corpus they were measured on, and the one measured ranking limitation left by CTXPACK-1904 is fixed.

> **Scope sentinel:** This epic widens *client reach*, makes the *baseline
> honest*, and fixes *one measured ranking limitation*. It does **not** touch
> heal / promote / release paths, SELFOPT surfaces, or the public Cloud Run
> allowlist. It does **not** add a second MCP tool, a new server, or a gateway.
> It does **not** change the `approx_cl100k` tokenizer math or CACHE hashing
> semantics. It does **not** add languages beyond the current eleven (Ruby, C#,
> PHP, Swift and Scala remain a later ticket). It does **not** migrate the MCP
> protocol version.
>
> **One narrow, justified exception.** CTXPACK-2003 deliberately touches
> STREAM-302 thresholding, which CTXPACK-1900 put out of scope. The
> justification is measurement, not preference: CTXPACK-1904's escalation ladder
> provably cannot fix a four-symbol stream, because a *percentile* cutoff on four
> symbols is coarse by construction. The change is bounded to a single guard on
> the existing ranking path.

---

## 1. Verdict (architecture)

**CTXPACK-1900 closed its own gaps and left three that only show up outside the
room it was measured in.**

1. **The tool is portable; the discipline was not.** Any spec-compliant MCP
   client can already call `pack_context` over the shipped stdio bridge. What
   did not travel is the *reason to prefer it*:
   `.cursor/rules/symbotree-pack-context.mdc` is Cursor-only, so a Gemini CLI or
   Claude Code CLI session received the tool and none of R1/R1b/R2..R7 — and
   kept raw-reading files, which is precisely the failure CTXPACK-1802 exists to
   prevent. Underneath sat a *measurement* defect: the accounting harness billed
   one client's guidance, so moving guidance to an unbilled channel would have
   improved the headline ratio for free.
2. **Every published number came from ten synthetic fixtures, and nothing said
   so.** `samples/benchmark/` is built from repeated near-identical blocks
   (`orphan_helper_N` / `core_util_N` / `risk_check_N` / `order_execute_N`). The
   surprise on measuring real first-party code is that it compresses **better**
   (0.9644 aggregate over 264 first-party files)
   than the synthetic suite's 0.8933 — because the fixtures are already dense
   with control flow, while real files carry imports, derives, error enums and
   test modules that strip cleanly. So the honest problem is not an inflated
   headline but an *unstated scope*, plus the absence of any guard against
   regression on real code.
3. **One file is still correctly reported as lossy and cannot be fixed by the
   ladder.** `samples/hello/corpus/kotlin/04_point.kt` has a four-symbol
   pre-threshold stream; at cutoff 40 it retains `module` and `class Point`,
   still reports `context_loss`, and no value in `[60, 40]` can help — only 0
   would. Its reduction is already 0.9091, so thresholding it buys nothing and
   costs the file its faithfulness.

None of the three needs a new tool, a new server, or a change to how tokenizing
works.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2001** | Multi-client MCP delivery beyond Cursor | 75 | Implemented | One source of truth (the `.mdc`) with *generated* `instructions` and memory-file channels, drift tests, verified Cursor CLI / Gemini CLI / Claude Code CLI / generic config, and a harness that bills `max(channels)` so no client is a free ride |
| **CTXPACK-2002** | Real-repository measurement baseline + ratchet | 76 | Implemented | A second, real-code baseline *beside* the frozen STREAM-304 artifact: corpus defined by rule, distribution rather than an aggregate, escalation and clamp counts on non-synthetic code, and a ratchet test against regression |
| **CTXPACK-2003** | Absolute symbol-count floor for STREAM-302 thresholding | 77 | Implemented | Below N pre-threshold symbols, skip thresholding entirely — N sized by measurement, reported only when it applies, and proven not to move the frozen numbers |

All three tickets are implemented, so the epic has no open work.

**The order was load-bearing.** CTXPACK-2002 created the ratchet, and
CTXPACK-2003 is the first change measured against it — the re-run reported
`ratchet holds`, and, more usefully, that the floor never engages on real
first-party code at all: the smallest pre-threshold symbol count across the
264-file corpus is 9 against a floor of 5. Reordering them would have left the
epic's only STREAM-302 change unmeasured on real code, and that "9 against 5"
would have been an assertion rather than a measurement.

### Dependencies

```text
CTXPACK-1801..1804 + CTXPACK-1901..1905 (all implemented)
        │
        ▼
CTXPACK-2001 (multi-client delivery; re-bills the rules premium)
        │
        ▼
CTXPACK-2002 (real-repo baseline + ratchet)
        │
        ▼
CTXPACK-2003 (STREAM-302 symbol-count floor, measured against that ratchet)
```

---

## 3. Per-ticket acceptance sketches

### CTXPACK-2001 — multi-client MCP delivery

- The `.mdc` stays canonical; `crates/symbotree-daemon/src/delivery.rs` generates
  the `InitializeResult.instructions` string and a committed portable memory-file
  artifact from it. No channel is hand-copied, and tests fail if a channel omits
  a rule id, becomes materially cheaper than the source
  (`MIN_CHANNEL_TOKEN_SHARE`), loses R1b's measured carve-out or R4's
  once-per-session rule, or if the committed artifact goes stale.
- `session_accounting` reports a `delivery_channels` block and
  `packed_rules_tokens = max(channels)`; the field name is unchanged so existing
  consumers keep working. The report is regenerated and every quoted number that
  moved is updated.
- Copy-pasteable, verified configuration for Cursor CLI (nothing new needed),
  Gemini CLI, Claude Code CLI and generic clients, with
  `--print-config [cursor|gemini|claude|generic]` defaulting to `cursor` so the
  existing docs and both validation scripts keep passing byte-for-byte. No
  secrets in any snippet.
- No change to the `pack_context` tool schema, the four reply bounds, or
  `PACK_THRESHOLD_FALLBACKS`.

**CTXPACK-2001 measured.** Channels: `mdc` 1,318, `instructions` 1,220,
`memory_file` **1,396** (billed). Billing the worst case moved the headline
49.61% → **49.31%**, the first-turn premium 2,149 → **2,228**, and break-even
3 → **turn 4**; DoD thresholds all still hold (≥40% session with
`context_loss=false`, 0.8933 aggregate / 0.8690 worst per-file, one prefix
emission, zero clamped replies, 12 turns over 10 fixtures). Connecting real
clients also found two things code review would not have: Gemini CLI rejected the
bridges' non-spec `ping` reply (`{"ok": true}` → `{}`), and Claude Code truncates
server instructions at 2,048 characters, so the `instructions` channel is ordered
to survive the cut and the memory file is the recommended channel there. See
`CTXPACK-2001-multi-client-mcp.md`.

### CTXPACK-2002 — real-repository baseline + ratchet

- `samples/benchmark` stays frozen at 10 fixtures, `session-tasks.json` at 12
  turns, and `CTXPACK-1802-session-report.json` remains the STREAM-304 artifact.
  The real-repo baseline is an **addition beside** it, never a replacement.
- The corpus is pre-registered **by rule, not by list**, so it cannot be
  cherry-picked: every git-tracked first-party source file under `crates/` and
  `python/symbotree_orchestrator/` above a documented minimum size, in a language
  `Language::from_path` recognises. Exclusions are allowed, and each one records
  its reason *inside the report artifact*.
- The artifact reports the **distribution** per language and overall — file count,
  source and stream tokens, aggregate, min / p25 / median / p75 / max, the named
  worst files, count below `TOKEN_REDUCTION_TARGET`, `context_loss` count,
  CTXPACK-1904 escalation counts and cutoffs, and clamped replies. The escalation
  and clamp counts are the first measurement of those two fixes on non-synthetic
  code and are treated as a headline, not a footnote.
- **Ratchet, not target:** a test asserts a fresh run is no worse than the
  committed baseline minus a documented tolerance. No new hard threshold for real
  code, and `TOKEN_REDUCTION_TARGET` is not weakened. A real file below 0.75 is
  reported, named, and its cause class characterised.
- Three docs state in one sentence each what the corpus evidences: that the
  synthetic suite is a *lower* bound for this repository's own code, that real
  first-party code measured higher, and that neither is evidence about a
  third-party repository. Never "upper bound" — the measurement contradicts it.

**CTXPACK-2002 measured.** 264 files (140 Rust, 124 Python), 700,253 source
tokens → 24,897 stream tokens: aggregate **0.9644**, min 0.8948, p25 0.9608,
median 0.9690, p75 0.9747, max 0.9994; **zero** files below
`TOKEN_REDUCTION_TARGET`, **zero** `context_loss`, **zero** clamped replies, and
**four** CTXPACK-1904 escalations all recovering at cutoff 60. Those last two
counts are the point: the escalation ladder fires and works on real files, and
the CTXPACK-1903/1905 reply bounds never clamp at the default 8,000-token budget
over the whole first-party corpus. Real code therefore compresses *above* the
synthetic suite's 0.8933, so the synthetic suite is a lower bound for this
repository — not an upper one. Runtime ~45 s release / ~135 s in the debug test
profile, with a documented fast path. See `CTXPACK-2002-real-repo-baseline.md`
and the committed `CTXPACK-2002-real-repo-report.json`.

### CTXPACK-2003 — absolute symbol-count floor for STREAM-302

- The floor lives in `crates/symbotree-stream/src/rank.rs` where
  `threshold_percentile` is applied, so `pack_context`, the CLI
  `stream --threshold-percentile` and the STREAM-304 benchmark path all behave
  consistently. Not special-cased inside `pack_context`.
- **N is sized by measurement, exactly as CTXPACK-1905 sized its caps**: the doc
  comment records the pre-threshold symbol counts observed across the polyglot
  corpus and the STREAM-304 fixtures, and shows that N separates them.
- `CTXPACK-1802-session-report.json` must come back **byte-identical** and
  `scripts/validate_session_accounting.sh` must still reproduce it. If it moves,
  N is wrong — the report is not regenerated to accommodate it.
- The CTXPACK-2002 ratchet is re-run and shown to hold. This is the first change
  measured against it.
- The floor and the CTXPACK-1904 ladder must not fight: a file that trips the
  floor is never also escalated, asserted explicitly.
- Reported only when it applies, so unfloored replies stay byte-for-byte what
  CTXPACK-1802 measured (the same discipline as
  `effective_threshold_percentile`).
- `kotlin/04_point.kt` comes back with `context_loss=false`, its control-flow
  marker restored, and reduction ≥ 0.75 — asserted by name, because it is the
  repro.
- The percentile math itself, `SEMANTIC_ANCHOR_SCORE`, the anchor exemption,
  `detect_context_loss` and the tokenizer are unchanged.

**CTXPACK-2003 measured.** `MIN_THRESHOLD_PRE_SYMBOLS = 5` — the *largest* floor
that keeps every polyglot-corpus file at or above `TOKEN_REDUCTION_TARGET` once
thresholding is skipped, and 54× below the smallest STREAM-304 fixture (271).
`04_point.kt` comes back `context_loss=false` with its `func length` marker
restored and reduction **0.7879**; `CTXPACK-1802-session-report.json` is
byte-identical; the CTXPACK-2002 ratchet holds, with zero real first-party files
below the floor. The corpus sweep also pinned a
pre-existing CTXPACK-1904 rough edge this ticket deliberately does not widen: four
corpus files recover at cutoff 40 *below* the per-file target (0.6667 – 0.7241),
all with 7..=17 pre-threshold symbols, so the floor never touches them and raising
it would make both paths lose. See `CTXPACK-2003-threshold-symbol-floor.md`.

---

## 4. Invariants (must remain intact)

1. `pack_context` remains the **one** CTXPACK MCP tool: comprehend/edit modes,
   the single dispatch-point response budget clamp, the once-per-session static
   schema prefix, CACHE-203 masking before egress, the multi-file / whole-file
   refusals, and the CTXPACK-1803 ambiguity refusal + `node_id` disambiguation +
   echoed identity.
2. CTXPACK-1804 per-client session scoping in both stdio bridges.
3. CTXPACK-1903/1905 bounded replies: no reply is built to outgrow the budget
   that clamps it, totals stay exact beside sampled arrays, and
   `read_only_tool_replies_survive_the_dispatch_point_on_realistic_input` keeps
   passing — extended whenever a tool-facing reply field is added.
4. CTXPACK-1904 escalation at `[60, 40]`, with its fields emitted only when an
   escalation happened.
5. Public Cloud Run `autonomy-edge` tool list byte-for-byte unchanged;
   `pack_context` absent from the edge; never `SYMBOTREE_ALLOW_TOOLS=all`; no
   plaintext tokens in git, PRs, or chat.
6. Z3 / BMC / decoder admission gates untouched; no CACHE hashing change.
7. EPIC-000 + AUTONOMY-1501..1506 + CLOUD-1601..1606 + SELFOPT-1701..1706 +
   CTXPACK-1801..1804 + CTXPACK-1901..1905 invariants preserved; no heal /
   promote / release work.

---

## 5. Out of scope

- Languages beyond the current eleven (Ruby, C#, PHP, Swift, Scala are a later
  ticket)
- Migrating to MCP 2026-07-28 / stateless `_meta` version negotiation
- Reworking the percentile math, the anchor exemption, or the tokenizer beyond
  CTXPACK-2003's single floor guard
- A second MCP tool, a new server, or a gateway
- Widening public Cloud Run; SELFOPT heal / promote / release surfaces
- GPU-dependent TTFT validation (offline simulation only, per STREAM-304)
- Disabling SMT / BMC / decoder gates; storing secrets in git
- Vendoring third-party repositories for the baseline

---

## 6. Success definition

Achieved. A developer on Gemini CLI or Claude Code gets the same packed-context discipline
a Cursor developer already had, delivered from one source and billed as the
worst-case client rather than the cheapest; the repository states which corpus
each published number came from and fails a test if real-code compression
regresses; and the one file the CTXPACK-1904 ladder could not save comes back
faithful, with its numbers proven not to have moved anything that was already
frozen.

---

## 7. References

- Delivery channels: `crates/symbotree-daemon/src/delivery.rs`,
  `crates/symbotree-daemon/src/mcp.rs`, `.cursor/rules/symbotree-pack-context.mdc`
- Accounting harness: `crates/symbotree-daemon/src/session_accounting.rs`
- Thresholding: `crates/symbotree-stream/src/rank.rs`,
  `crates/symbotree-stream/src/benchmark.rs`
- Tool + dispatch: `crates/symbotree-daemon/src/platform.rs`
- Bridges: `scripts/cursor_local_mcp.py`, `scripts/cursor_remote_mcp.py`
- Ticket docs: `CTXPACK-2001-multi-client-mcp.md`,
  `CTXPACK-2002-real-repo-baseline.md`, `CTXPACK-2003-threshold-symbol-floor.md`
- Predecessor epics: `CTXPACK-1800-session-context-packing.md`,
  `CTXPACK-1900-packed-context-coverage-session-economics.md`
- Catalog: `agents/tickets.yaml` (phase 11 / CTXPACK-2000)
