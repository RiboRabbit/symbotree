# CTXPACK-1800 | Session Context Packing (LLM Token Optimization)

**Type:** Epic (post–SELFOPT-1700)  
**Status:** Complete (CTXPACK-1801 + CTXPACK-1802 delivered; CTXPACK-1803 bug fixed)  
**Owner role:** Principal Architect  
**Depends on:** STREAM-301..304 (thresholded symbol stream + token benchmark), ENGINE-401 (prefill/TTFT), CACHE-201..204 (H_node cache + secret masking), CLI-1102 (symbotreed MCP daemon), SELFOPT-1701 (private plane patterns — reused, not modified)  
**Outcomes:** Cursor/agent sessions consume Symbotree-packed compact context by default instead of raw source, with measured **session-level** token reduction and no context loss.

> **Scope sentinel:** This epic reduces LLM session tokens. It does **not**
> touch heal / promote / release paths, and it does **not** rework
> SELFOPT-1700 surfaces. "Optimize" here means *context packing*, never
> platform self-heal.

---

## 1. Verdict (architecture)

**Yes — feasible with almost no new infrastructure.** The token-reduction
capability already exists (STREAM-301..304: ≥75% file-body reduction,
≥90% prompt-cache prefix utilization, offline `approx_cl100k` tokenizer,
benchmark fixtures under `samples/benchmark/`). What is missing is the
**delivery path**: Cursor sessions still ingest raw files and verbose tool
replies, so shipped compression never reaches the model context.

**Design decision (non-negotiable): extend `symbotreed`, do not build a new
gateway.** The daemon already has the stdio bridge
(`scripts/cursor_remote_mcp.py`), Bearer auth, allowlists, the SQLite
H_node cache, and workspace mount patterns. CTXPACK adds:

1. **One** read-only MCP tool — `pack_context` — with mode/hash/depth/budget
   arguments (one tool, small schema: MCP tool schemas are re-sent in every
   model request, so minimizing tool count is itself token optimization).
2. A **response budget clamp** at the existing single tool-dispatch point
   (`crates/symbotree-daemon/src/platform.rs`) so **all** tool replies —
   including heal/surgery status — stop dumping raw file bodies.
3. **Default-on Cursor integration**: MCP config example + agent rules so
   agents request packed context instead of raw-reading files.

```text
Cursor ── stdio (cursor_remote_mcp.py, existing)
             │
        symbotreed  (same binary, same workspace)
             │
   pack_context {paths|hash, mode, threshold, depth, budget}
             │
   STREAM-301..304 rank/threshold → CACHE secret mask → budget clamp
             │
   compact symbol stream + {raw_tokens, stream_tokens, reduction_ratio}
```

---

## 2. The comprehend/edit boundary (context-loss honesty)

Thresholded streams drop token text **by design**, so they prove
*comprehension*, not *editability*. The epic encodes that boundary in the
API instead of discovering it at rollout:

| Mode | Returns | Token cost | Use |
|------|---------|-----------|-----|
| `comprehend` (default) | Thresholded symbol stream (op[+name] lines, no bodies) | Cheapest | Navigation, ranking, understanding |
| `edit` (requires one `hash`) | **Verbatim bytes for exactly that H_node subtree** + packed neighborhood | Narrow by construction | The single span under edit |

Agent rule: comprehension calls never fetch bytes; an edit call must name a
single `H_node`. When the client uses Symbotree AST surgery (DECODER-500)
instead of text edits, even the edit fetch disappears — the model emits
intent against the packed stream and the local decoder mutates.

---

## 3. Honest measurement (session-level, not file-level)

STREAM-304's ≥75% is **file-body** compression. A real session also carries
the system prompt, MCP tool schemas, conversation history, diffs, and tool
chatter. CTXPACK therefore:

1. Measures **per-session totals** (packed run vs raw-read baseline on the
   same task list), reusing the STREAM-304 `approx_cl100k` tokenizer and
   `samples/benchmark/` fixtures.
2. Sets the epic DoD at **≥40% total-session reduction** on the benchmark
   task suite (file-body reduction stays ≥75% per STREAM-304; if session
   numbers land higher, report the measured value).
3. Attacks the other sinks for free: one small tool schema; budget clamp on
   all replies; static schema prefix emitted **once per session** (first
   pack reply), then referenced — never re-sent per call.

---

## 4. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-1801** | `pack_context` MCP Tool & Response Budget Clamp | 66 | Implemented | One read-only tool (comprehend/edit modes) in symbotreed + dispatch-point budget clamp; STREAM/CACHE reuse; allowlist entries; fixture tests |
| **CTXPACK-1802** | Cursor Default-On Integration & Session Token Accounting | 67 | Implemented | MCP config example + agent rules ("never raw-read when pack_context is available"), prompt pack, session-level accounting harness reusing STREAM-304 |
| **CTXPACK-1803** | Bug — `pack_context` edit mode resolves an ambiguous H_node silently | 68 | Implemented | Structural hashes match several sites per file; edit mode now narrows by `node_id` / `content_hash`, refuses an ambiguous hash with its candidates, and echoes the resolved identity |
| **CTXPACK-1804** | Bug — shared daemon cites a schema prefix the client never received | 69 | Implemented | The once-per-session prefix keyed on a shared default scope, so the second client of a long-lived daemon got `schema_ref` for a schema it never saw; both stdio bridges now scope `pack_context` per process |

All four tickets are implemented, so the epic has no open work. Measured
session reduction is **49.31%** against the ≥40% DoD with
`context_loss=false`, and STREAM-304 per-file reduction stays at 89.33%
aggregate / 86.90% worst file. See
`CTXPACK-1802-cursor-default-on-session-accounting.md` and the committed
`CTXPACK-1802-session-report.json`.

Those per-file numbers come from the ten synthetic STREAM-304 fixtures, which
CTXPACK-2002 measured to be a **lower** bound for this repository's own code —
real first-party sources reduced 96.44% aggregate over 262 files — and neither
corpus is evidence about a third-party repository.

That headline is honest for sustained multi-file work and would be misleading on
its own for a one-question session, so the harness also measures the crossover
(CTXPACK-1902): the packed arm is **2,228 tokens behind after turn 1**, reaches
**break-even on turn 4**, and ends the 12-turn suite **12,994 tokens ahead**. A
one-turn / one-file session is a measured row of the report at **−36.80%** —
packing loses there — and a *first* pack call only stops costing more above
**2,263 raw tokens (~8 KB of source)**. Rule R1b carries that carve-out to
clients.

Two correctness bugs were found against the shipped surface and fixed.
`CTXPACK-1803-edit-mode-hash-ambiguity.md` affected `edit` mode only, so the
comprehend-path per-file numbers above are unchanged; the session total moved
from 51.22% to 50.41% because the rules file and the tool schema both grew
slightly to carry the disambiguation contract (then to 49.61% under CTXPACK-1902,
when rule R1b added the break-even guidance, and to 49.31% under CTXPACK-2001,
when the rules premium became the *most expensive* delivery channel instead of
the Cursor `.mdc` alone).
`CTXPACK-1804-shared-daemon-session-scope.md` affected the once-per-session
prefix when several clients share one daemon, and was fixed in the stdio
bridges without touching the daemon, the schema, or the rules — so the measured
numbers are unaffected.

A readiness review after CTXPACK-1804 found two gaps that this epic's surfaces
cannot close on their own — `.ts` / `.tsx` files were not a supported language
at all, and the always-applied rules told a client to pack even where the
committed report shows raw reading is cheaper. Both are addressed by the
successor epic, `CTXPACK-1900-packed-context-coverage-session-economics.md`.

### Dependencies

```text
STREAM-301..304 + ENGINE-401 + CACHE-201..204 + CLI-1102 (all complete)
        │
        ▼
CTXPACK-1801 (pack tool + budget clamp)
        │
        ▼
CTXPACK-1802 (Cursor default-on + session accounting)
        │
        ▼
CTXPACK-1803 (edit-mode H_node disambiguation — bug fix)
        │
        ▼
CTXPACK-1804 (per-client pack session scope — bug fix)
```

---

## 5. Per-ticket acceptance sketches

### CTXPACK-1801 — `pack_context` MCP tool & response budget clamp
- New MCP tool `pack_context` in `symbotreed` catalog: args
  `{paths|hash, mode: comprehend|edit, threshold, depth, budget_tokens}`.
- `comprehend` returns thresholded symbol stream (STREAM-301..303 rank +
  serialize) with metrics `{raw_tokens, stream_tokens, reduction_ratio,
  context_loss:false}`; hashes/token text excluded from LLM payload per
  STREAM-304.
- `edit` requires exactly one `hash`; returns verbatim bytes for that
  subtree (from the H_node cache span) + packed neighborhood; refuses
  multi-file / whole-file dumps.
- Secret masking (CACHE) applied before any egress; Z3/BMC/decoder gates
  untouched.
- Budget clamp at the tool dispatch point: any tool reply exceeding
  `budget_tokens` (default documented) is packed/truncated with an explicit
  `clamped:true` marker — including closed-loop / surgery replies.
- Static schema prefix emitted once per session (first reply), referenced
  afterwards.
- Allowlist: `pack_context` added to `autonomy` (and local default); public
  Cloud Run `autonomy-edge` unchanged (read-only tool but pointless without
  a mount — no edge change shipped).
- Tests against `samples/benchmark/`: ≥75% file-body reduction preserved;
  edit-mode byte-exactness; clamp behavior; secret-mask retention.

### CTXPACK-1802 — Cursor default-on integration & session accounting
- `.cursor/mcp.json` / dashboard config example pointing at the local
  workspace `symbotreed` (stdio; no tunnel for the local case).
- Agent rules + ready-to-copy prompt pack: default to `pack_context`
  (comprehend) for any code reading; `edit` mode only with a single
  H_node; never raw-`cat` files when the tool is available.
- Session accounting harness: per-session totals (system prompt + schemas +
  history + tool replies) for packed vs raw-read baseline over a documented
  benchmark task list; reuses STREAM-304 tokenizer; reports
  `session_reduction_ratio`.
- DoD: ≥40% total-session reduction on the benchmark suite;
  `context_loss=false`; results reproducible offline (no GPU, no live
  private host).
- Optional LangGraph async validation node (pack contracts / metrics /
  secret-hygiene / edge invariants) following the SELFOPT node pattern.

### CTXPACK-1803 — edit-mode H_node disambiguation (bug)
- `edit` resolves its target over **all** nodes sharing the requested H_node
  (`AstCache::nodes_by_hash`, the enumeration `query_ast_node` already
  reports), narrowed by the optional `node_id` / `content_hash` arguments on
  the same tool schema.
- An ambiguous target is **refused** with its candidate spans (`node_id`,
  `kind`, `start_byte`, `end_byte`, `content_hash`) — never silently
  substituted; a success echoes `node_id`, `content_hash`, and
  `hash_match_count`.
- A hash matching exactly one node behaves byte-for-byte as before; the
  whole-file / multi-file refusals, CACHE-203 masking, depth-bounded
  neighborhood, and once-per-session prefix are untouched.
- CACHE-201/202 hashing semantics are unchanged: structural collisions are
  correct H_node behavior, and only edit mode's handling of them was wrong.

---

## 6. Security & ops invariants

1. Secret masking runs **before** any packed payload leaves the daemon.
2. `pack_context` is read-only; it never mutates sources, caches aside.
3. Public Cloud Run allowlist unchanged; never `SYMBOTREE_ALLOW_TOOLS=all`.
4. No plaintext tokens in git / PR / chat; Bearer handling per SELFOPT-1701.
5. Never force-push `main`; CTXPACK ships via normal PR/CI.
6. Z3 / BMC / decoder gates remain enabled (no packing bypass of admission).

---

## 7. Out of scope

- Reworking STREAM-301..304 internals or tokenizer math
- New gateway/server processes (extend `symbotreed` only)
- More than one new MCP tool
- Widening public Cloud Run (mutators or full tree)
- SELFOPT-1700 heal/promote/release surfaces (complete; untouched)
- GPU-dependent TTFT validation (offline simulation only, per STREAM-304)
- Session token optimization for non-code context (docs/chat history rewriting)

---

## 8. Success definition

A Cursor client with one MCP config entry gets Symbotree-packed context by
default: every code read enters the session as a compact thresholded symbol
stream, edits fetch verbatim bytes for exactly one H_node, all tool replies
respect a token budget, and the benchmark task suite shows **≥40% measured
session-token reduction** with `context_loss=false` — without weakening
secret masking, admission gates, or the public Cloud Run threat model.

---

## 9. References

- Token capability: `crates/symbotree-stream/src/benchmark.rs` (STREAM-304)
- Prefill model: `crates/symbotree-engine/src/prefill.rs` (ENGINE-401)
- Daemon catalog / dispatch: `crates/symbotree-daemon/src/mcp.rs`, `crates/symbotree-daemon/src/platform.rs`
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
- Stdio bridge: `scripts/cursor_remote_mcp.py` (AUTONOMY-1502 / SELFOPT-1701)
- Benchmark fixtures: `samples/benchmark/`
- Catalog: `agents/tickets.yaml` (phase 9 / CTXPACK-1800)
- Architecture pillar 1: `docs/architecture/CONTEXT.md` ("Context prefill penalty reduction")
