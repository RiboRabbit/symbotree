# CTXPACK-2300 | Dense PageRank (`HashMap` → `Vec` / adjacency arrays)

**Type:** Epic (post–CTXPACK-2200)
**Status:** Complete
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2200 complete (2201 single AST, 2202 single ASG fetch, 2203 freeze proof), CTXPACK-2100, STREAM-301..304, CTXPACK-2002/2003
**Outcomes:** STREAM-302 PageRank on the ranked pack path stops paying HashMap churn for scores, out-degree, inbound adjacency, and per-iteration scratch — without changing retained symbol sets, percentile cutoff behavior, anchors, CTXPACK-2003 floor, MCP surface, or public allowlists.

> **Scope sentinel:** This epic densifies *PageRank numerics / adjacency storage*
> behind the same public API (`pagerank`, `StructuralGraph`, `rank_symbol_stream*`,
> `serialize_ranked_*`). It must prove **bit-identical or explicitly ratified**
> score / retained-set equality under freeze / ratchet suites. It does **not**
> reopen 1800–2200 or TINF-3100. It does **not** open CTXPACK-2400 surgery /
> `install_subtree`. It does **not** add an MCP tool, server, or gateway. It does
> **not** widen the public Cloud Run `autonomy-edge` allowlist or set
> `SYMBOTREE_ALLOW_TOOLS=all`.

---

## 1. Verdict (architecture)

**Pack-path I/O is done (2100/2200). The remaining named win on that path is
dense STREAM-302 numerics.**

Current `pagerank` (`crates/symbotree-stream/src/rank.rs`):

1. `StructuralGraph.adjacency: HashMap<u64, Vec<u64>>` + `nodes: Vec<u64>`
2. Per call: allocate `scores`, `out_degree`, `inbound` as HashMaps keyed by
   sparse `u64` node ids
3. Each power iteration: allocate a fresh `next: HashMap<u64, f64>`
4. Normalize via HashMap value mutation

That is correct STREAM-302 math, but every ranked pack pays HashMap insert /
lookup / realloc churn proportional to nodes × iterations. After graph-fuse,
AST/ASG I/O is no longer the dominant avoidable cost on this path — adjacency
and score maps are.

Dense rewrite is the correct epic because:

- It continues the **pack-path performance line** without touching surgery/heal.
- It still touches **STREAM-302 numerics**, so FP ordering at the percentile
  cutoff can change retained sets if equality is sloppy — hence its own freeze
  gates (unlike 2200's I/O-only fuse).
- Public API stays stable; callers keep `HashMap` *return type* until a later
  ratified change, or keep returning `HashMap` built once from dense vectors.

### FP / cutoff risks (why freeze is load-bearing)

| Risk | Mechanism | Gate |
|------|-----------|------|
| Iteration FP drift | Dense pull order ≠ HashMap iteration order → different dangling/share accumulation | Bit-identical scores on STREAM-304 fixtures, or ratified ε with **identical retained sets** |
| Percentile tie-break | `percentile_cutoff` sorts scores; near-ties flip keep/drop | Retained-set equality + CTXPACK-2002 ratchet |
| Anchor / floor interaction | Wrong scores under `SEMANTIC_ANCHOR_SCORE` or `MIN_THRESHOLD_PRE_SYMBOLS` | Existing rank tests + 2003 floor suite |
| Graph build order | Remapping sparse `u64` → dense indices must preserve edge semantics | Design spike (2301) pins index map; freeze (2303) proves end-to-end |

Wall-clock is supporting evidence only. Acceptance currency is **allocation /
call-count / asymptotic counters** plus freeze diffs.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2301** | Dense adjacency / score storage design + spike measurements | 107 | **Implemented** | Spec dense layout; measure HashMap churn; freeze contract draft; **no cutoff change** |
| **CTXPACK-2302** | Implement dense PageRank behind same public API | 108 | **Implemented** | Rewrite storage + iteration; keep API; no MCP/allowlist |
| **CTXPACK-2303** | Freeze-suite / ratchet proof + LangGraph evidence gate / epic close | 109 | **Implemented** | Prove STREAM-302 hold; hard `pack_path_dense_pagerank`; `next_open(21)` → None |

### Dependencies

```text
CTXPACK-2200 (complete)
        │
        ▼
CTXPACK-2301 (dense design + spike measurements; freeze contract)
        │
        ▼
CTXPACK-2302 (dense PageRank implementation)
        │
        ▼
CTXPACK-2303 (freeze proof + catalog close)
```

---

## 3. Measured before / after (acceptance currency)

| Path | Before (reference) | After (target) |
|------|--------------------|----------------|
| PageRank score / out-degree / inbound storage | `HashMap<u64, _>` per structure | Dense `Vec` / CSR-style adjacency arrays (index-mapped) |
| Per-iteration scratch | New `HashMap` each iter | Preallocated `Vec<f64>` ping-pong (or equivalent) |
| STREAM-302 scores / retained sets | reference | **bit-identical or ratified equal** (freeze / ratchet) |
| `subtree_as_ast` / `asg_edges` on ranked path | 1 / ≤1 (2201+2202) | **unchanged** |
| MCP surface / public allowlist | autonomy-edge | **unchanged** |

Prefer counters (HashMap construct count, allocation bytes, iteration scratch
allocs) or a thin test spy over vibes.

---

## 4. Out of scope (parked — do not sneak in)

| Future epic | Topic | Why parked |
|-------------|-------|------------|
| **CTXPACK-2400** | Surgery / `install_subtree` beyond prepare hoist | Different hot path; heal-loop owners; open only after an explicit heal-loop architecture pass |

Also out: MCP tool/server/gateway changes; public Cloud Run `autonomy-edge`
allowlist widen; `SYMBOTREE_ALLOW_TOOLS=all`; reopening completed 1800–2200 /
TINF-3100 tickets; changing STREAM-302 damping (`0.85`), floor
(`MIN_THRESHOLD_PRE_SYMBOLS = 5`), `SEMANTIC_ANCHOR_SCORE`, or percentile math
semantics except as required to preserve retained-set equality under densification.

---

## 5. Delivery discipline (non-negotiable)

Mirror CTXPACK-2200:

1. Epic first (this doc + phase **21** in `agents/tickets.yaml`).
2. One ticket per concern; branch `cursor/ctxpack-230N-…-138d`; PRs **→ main**.
3. Commit messages name the ticket id.
4. Per ticket: markdown, catalog entry, LangGraph chunk assertions, tests.
5. `catalog.next_open(21)` advanced 2301 → 2302 → 2303 → **None**.

---

## 6. Definition of done

- [x] CTXPACK-2301 design + measurements landed; freeze contract reviewed
- [x] CTXPACK-2302 dense PageRank behind same public API
- [x] CTXPACK-2303 freeze / ratchet / LangGraph hard gate; epic Complete
- [x] `catalog.next_open(21)` is `None`; global next_open has no pending CTXPACK-23xx
- [x] No CTXPACK-2400 / MCP / allowlist sneak-ins

### Equality ratification (CTXPACK-2303)

**Bit-identical dense `0..n` baseline** — dense vs HashMap-pull with shared
normalize is bit-identical on **10/10** STREAM-304 fixtures. ε + identical
retained-sets fallback was **not** needed. Historical `values().sum()` residual
(~9.99e-16) remains a footnote only.
