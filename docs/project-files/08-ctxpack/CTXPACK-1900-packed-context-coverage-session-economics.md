# CTXPACK-1900 | Packed Context Coverage & Session Economics

**Type:** Epic (post–CTXPACK-1800)
**Status:** Complete (CTXPACK-1901 + CTXPACK-1902 delivered; CTXPACK-1903 +
CTXPACK-1904 fixed)
**Owner role:** Principal Architect
**Depends on:** PARSER-101 (polyglot tree-sitter frontend), STREAM-301..304 (thresholded symbol stream + `approx_cl100k` tokenizer), CACHE-201..203 (H_node cache + secret masking), CTXPACK-1801 (`pack_context`), CTXPACK-1802 (default-on rules + session accounting harness), CTXPACK-1803 (edit-mode disambiguation), CTXPACK-1804 (per-client pack session scope)
**Outcomes:** `pack_context` helps on the languages clients actually bring to it, and the cost model it ships with is measured rather than asserted — including the case where packing loses.

> **Scope sentinel:** This epic widens *language coverage* and makes the *cost
> model honest*. It does **not** touch heal / promote / release paths, SELFOPT
> surfaces, or the public Cloud Run allowlist. It does **not** add a second MCP
> tool, a new server, or a gateway. It does **not** rework STREAM-301..304
> ranking internals, the `approx_cl100k` tokenizer math, or CACHE hashing
> semantics. "Optimize" remains *context packing*, never platform self-heal.

---

## 1. Verdict (architecture)

**CTXPACK-1800 is complete and still not ready for a real client.** The epic
shipped one read-only tool, default-on rules, a measured 50.41% session
reduction and two bug fixes — and a readiness review found two gaps that no
amount of further polish inside CTXPACK-1800 would close (the headline is
**49.31%** today, after CTXPACK-1902's rule R1b and CTXPACK-2001's re-billing to
the worst-case delivery channel):

1. **Coverage.** `Language::from_path` recognised
   `.py .rs .js .mjs .cjs .cpp .cc .cxx .hpp .h .c .go .java .kt .kts .xml
   .sql` and nothing else. A `.ts` or `.tsx` file resolved to
   `Language::Unknown`, `parse_source_file` returned *"unsupported language for
   path"*, `pack_context` failed in **both** modes, and rule R2's explicit
   carve-out ("files whose language `pack_context` reports as unsupported")
   sent the client straight back to raw reads. On a TypeScript or React
   codebase the entire token-optimization epic delivered ~zero benefit.
2. **Honesty.** Rules R1/R2 tell an agent to pack for *any* code read and never
   raw-read. The committed report already contradicts that for short sessions:
   turn T01 is 59% *more* expensive packed, because it carries the one-time
   static schema prefix. A rule that is wrong on turn one, in the direction of
   costing the user more, is a rule an agent learns to distrust.

Both gaps are addressable with the surfaces that already exist. Neither needs a
new tool, a new server, or a change to how ranking or tokenizing works.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-1901** | TypeScript/TSX coverage for `pack_context` | 70 | Implemented | Wire `tree-sitter-typescript` (both `LANGUAGE_TYPESCRIPT` and `LANGUAGE_TSX`), add `Language::Typescript` / `Language::Tsx`, classify the TS-only declaration kinds, anchor TS type contracts, and prove comprehend/edit quality on dedicated TS fixtures without touching the frozen STREAM-304 suite |
| **CTXPACK-1902** | Measured session economics + break-even guidance | 71 | Implemented | The harness emits `first_turn_premium`, `break_even_turn`, a losing short-session arm and a first-call raw-token threshold; rule R1b states the measured carve-out from R2 |

| **CTXPACK-1903** | Bug — `query_ast_node` replies outgrow the budget that clamps them | 72 | Implemented | The whole-file index and the `hash` enumeration both scaled with the file, so rule R3's own call came back as a `clamped: true` preview with no rows; both are bounded now, report their totals, and name the narrowing arguments |
| **CTXPACK-1904** | Bug — the default threshold reports context loss on snippet-sized files | 73 | Implemented | A percentile cutoff takes a snippet's last control-flow marker with it; `comprehend` now applies rule R4b's own remedy (re-pack at 60, then 40) instead of charging the client a round trip |
| **CTXPACK-1905** | Bug — `run_sast_scan` replies outgrow the budget in two directions | 74 | Implemented | The same defect class as CTXPACK-1903 in another handler: unbounded rows *and* unbounded node-id arrays; both bounded, with the aggregates still covering every path and a dispatch-point guard added |

All five tickets are implemented, so the epic has no open work.

Three bugs were found against the shipped surface during a client-readiness review
and fixed in the same epic — all three by driving `scripts/cursor_local_mcp.py` as
a stdio MCP client against the workspace daemon rather than by reading code or
running the suite. See `CTXPACK-1903-query-ast-node-index-budget.md`,
`CTXPACK-1904-snippet-threshold-context-loss.md` and
`CTXPACK-1905-sast-scan-reply-bound.md`. None touched a billed surface, so the
committed session report is unchanged by all three.

CTXPACK-1903 and CTXPACK-1905 are the same defect twice — an MCP reply built
without regard for the budget that clamps it — and both were invisible for the
same reason: the unit tests called the handlers directly and never crossed
`dispatch_tool`. CTXPACK-1905 therefore also adds the missing regression net, a
test that drives the read-only tools *through* the dispatch point on realistic
workspace input and fails naming the handler to bound. Any future tool whose reply
scales with its input is caught there rather than in a client session.

Every number in this epic is measured on the ten synthetic STREAM-304 fixtures,
which CTXPACK-2002 later showed to be a **lower** bound for this repository's own
code — real first-party sources reduced 96.44% aggregate over 262 files, above the
suite's 89.33% — and neither corpus is evidence about a third-party repository.

**CTXPACK-1901 measured:** `pack_context` comprehend on the TypeScript /
TSX quality fixtures reports the right language with **91.86%** / **93.12%**
per-file reduction and `context_loss=false`; edit mode is byte-exact and keeps
the CTXPACK-1803 refusal + `node_id` disambiguation + echoed-identity contract;
`samples/benchmark` and the committed session report were untouched.

**CTXPACK-1902 measured:** packing is **2,228 tokens behind after turn 1**,
reaches **break-even on turn 4**, and ends the 12-turn suite **12,994 tokens
ahead**. The one-turn / one-file arm is a measured **−36.80%** — packing loses
there — and a *first* pack call only stops costing more above **2,263 raw
tokens (~8 KB of source)**. Adding rule R1b to carry that guidance cost the
packed arm 211 tokens, moving the headline from 50.41% to 49.61%; CTXPACK-2001
then re-billed the rules premium to the most expensive delivery channel, moving
it to **49.31%** and break-even from turn 3 to turn 4 (still ≥40%). See
`CTXPACK-1802-cursor-default-on-session-accounting.md` §5a and the committed
`CTXPACK-1802-session-report.json`.

### Dependencies

```text
PARSER-101 + STREAM-301..304 + CACHE-201..203 (all complete)
        │
        ▼
CTXPACK-1801..1804 (pack_context, default-on + accounting, both bug fixes)
        │
        ▼
CTXPACK-1901 (TypeScript / TSX coverage)
        │
        ▼
CTXPACK-1902 (measured session economics + break-even guidance)
```

CTXPACK-1902 depends on CTXPACK-1901 only for sequencing: both edit the
accounting-adjacent surfaces, and running them in order keeps the committed
report's provenance readable.

---

## 3. Per-ticket acceptance sketches

### CTXPACK-1901 — TypeScript/TSX coverage

- `tree-sitter-typescript` in `[workspace.dependencies]` at a release
  compatible with the pinned `tree-sitter = "0.24"`, and in
  `crates/symbotree-parser/Cargo.toml`. Both grammars wired: `.tsx` is a
  distinct grammar (JSX changes the expression grammar), so
  `Language::Tsx` is a distinct variant, never an alias.
- `Language::from_path` covers `.ts .mts .cts` → `Typescript` and `.tsx` →
  `Tsx`; `as_str` and the `asg.rs` display table follow.
- Every exhaustive `Language` match across
  `crates/symbotree-{parser,decoder,cache,bootstrap,quant,core}` handled
  deliberately. No catch-all `_ =>` silently degrades a language: in
  particular `symbotree-cache`'s `language_from_cached` round-trips
  `"typescript"` / `"tsx"` (otherwise a cached TS file streams as
  `Language::Unknown`), and `symbotree-decoder`'s codegen *refuses* TS rather
  than emitting a JavaScript fragment into a `.ts` span.
- STREAM-301 classifies the TS-only kinds — `interface_declaration`,
  `type_alias_declaration`, `enum_declaration`,
  `abstract_class_declaration`, `method_signature`, `property_signature`,
  `function_signature`, `ambient_declaration` — and STREAM-303 anchors TS type
  contracts so an interface or type alias survives thresholding. A TS agent
  that cannot see type shape cannot navigate the code.
- `samples/hello/corpus/typescript/` and `.../tsx/` carry
  `FILES_PER_LANGUAGE` fixtures each, appended to the corpus manifest, with
  both variants in the `required` list of
  `crates/symbotree-parser/tests/polyglot_corpus.rs`. Fixtures exercise
  TS-specific structure, not JavaScript with annotations bolted on.
- **`samples/benchmark` is frozen at exactly 10 fixtures.** `platform.rs`,
  `test_session_accounting.py` and `session-tasks.json` all encode that count;
  expanding the STREAM-304 suite is a separate ticket, and half-propagating it
  would break the committed report. TS quality is proven by dedicated tests on
  `samples/typescript/` instead.
- Quality proof: comprehend on a TS and a TSX fixture reports the right
  language, `reduction_ratio >= 0.75` and `context_loss == false`. Edit mode is
  byte-exact and keeps the CTXPACK-1803 contract (ambiguous H_node refused with
  candidates, `node_id` disambiguation, echoed
  `node_id` / `content_hash` / `hash_match_count`). CACHE-203 masking holds on
  `.ts` in both modes.
- `CTXPACK-1802-session-report.json` byte-identical and still reproduced by
  `scripts/validate_session_accounting.sh`.

### CTXPACK-1902 — measured session economics

- `crates/symbotree-daemon/src/session_accounting.rs` **measures** the
  economics instead of leaving them implicit: `first_turn_premium`,
  `break_even_turn` (first turn whose cumulative packed total is at or below
  the baseline, charging the packed arm its system-prompt premium), a
  `short_session` arm that replays a 1-turn / 1-file session so the losing case
  is a measured row rather than a caveat, and a
  `first_call_break_even_raw_tokens` figure derived from the measured prefix +
  stream-body cost.
- Every existing report field and all three billing views intact:
  addition, not restructuring. `task_count` stays 12, `fixture_count` stays 10.
- One tight rule (R1b) in `.cursor/rules/symbotree-pack-context.mdc` states the
  measured break-even and the bounded exception, phrased as an explicit
  quantified carve-out from R2 — not a contradiction of it. That file is
  `include_str!`'d into `PACKED_AGENT_RULES`, so every token added is billed to
  the packed arm and lowers the headline ratio.
- The prompt pack mirrors it (Prompt A rule R1b, Prompt B, and an anti-patterns
  row for "packed a single small file for a one-shot question").
- Report regenerated and **every** quoted number that moves updated: the three
  tables and the DoD verdict in the CTXPACK-1802 doc, the measured-numbers
  paragraph in the CTXPACK-1800 doc, and the CTXPACK-1802 notes in
  `agents/tickets.yaml`.
- `session_reduction_ratio` stays `>= 0.40` with `context_loss=false`; per-file
  STREAM-304 reduction stays `>= 0.75`; prefix emissions 1; clamped replies 0.

---

## 4. Invariants (must remain intact)

1. `pack_context` remains the **one** CTXPACK MCP tool: comprehend/edit modes,
   the single dispatch-point response budget clamp, the once-per-session static
   schema prefix, CACHE-203 masking before egress, the multi-file / whole-file
   refusals, and the CTXPACK-1803 ambiguity refusal + `node_id`
   disambiguation + echoed identity.
2. CTXPACK-1804 per-client session scoping in both stdio bridges.
3. Public Cloud Run `autonomy-edge` tool list byte-for-byte unchanged;
   `pack_context` absent from the edge; never `SYMBOTREE_ALLOW_TOOLS=all`; no
   plaintext tokens in git, PRs, or chat.
4. Z3 / BMC / decoder admission gates untouched; no CACHE hashing change.
5. EPIC-000 + AUTONOMY-1501..1506 + CLOUD-1601..1606 + SELFOPT-1701..1706 +
   CTXPACK-1801..1804 invariants preserved; no heal / promote / release work.

---

## 5. Out of scope

- Expanding the 10-fixture STREAM-304 benchmark suite
- Reworking STREAM-301..304 ranking or `approx_cl100k` tokenizer math
- A second MCP tool, a new server, or a gateway
- Widening public Cloud Run; SELFOPT heal / promote / release surfaces
- GPU-dependent TTFT validation (offline simulation only, per STREAM-304)
- Disabling SMT / BMC / decoder gates; storing secrets in git
- Languages beyond TypeScript / TSX — Ruby, C#, PHP, Swift and Scala are a
  later ticket

---

## 6. Success definition

A client pointed at a TypeScript or React repository gets the same packed
context a C++ or Python repository already got — right language, ≥75% per-file
reduction, `context_loss=false`, byte-exact `edit` spans with the CTXPACK-1803
identity contract — and the rules it follows tell it, with a number, the one
case where reading the file raw is cheaper than packing it.

---

## 7. References

- Language table: `crates/symbotree-core/src/lib.rs`, `crates/symbotree-core/src/asg.rs`
- Grammar map: `crates/symbotree-parser/src/lib.rs`; corpus: `crates/symbotree-parser/tests/polyglot_corpus.rs`
- Classification / anchors: `crates/symbotree-stream/src/classify.rs`, `crates/symbotree-stream/src/anchor.rs`
- Tool + dispatch: `crates/symbotree-daemon/src/mcp.rs`, `crates/symbotree-daemon/src/platform.rs`
- Accounting harness: `crates/symbotree-daemon/src/session_accounting.rs`
- Delivery path: `.cursor/rules/symbotree-pack-context.mdc`, `docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md`
- Predecessor epic: `docs/project-files/08-ctxpack/CTXPACK-1800-session-context-packing.md`
- Catalog: `agents/tickets.yaml` (phase 10 / CTXPACK-1900)
