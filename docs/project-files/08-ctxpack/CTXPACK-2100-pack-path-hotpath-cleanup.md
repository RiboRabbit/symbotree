# CTXPACK-2100 | Pack-path hot-path cleanup / honest latency

**Type:** Epic (post–CTXPACK-2000)
**Status:** Complete (CTXPACK-2101 → CTXPACK-2102 → CTXPACK-2103)
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2000 complete (CTXPACK-2001 multi-client delivery, CTXPACK-2002 real-repo baseline + ratchet, CTXPACK-2003 STREAM-302 symbol-count floor), CTXPACK-1801 (`pack_context` + dispatch-point clamp), CTXPACK-1904 (threshold escalation), STREAM-301..304, CACHE-201..203
**Outcomes:** the pack_context comprehend hot path stops paying for work it already did, warm multi-file packs skip redundant parse/upsert when masked content is unchanged, and ancestor hash rollup stops re-preparing the same SQL every level — without touching STREAM-302 math, MCP surface area, or public allowlists.

> **Scope sentinel:** This epic cleans *pack/cache rollup latency* on the
> existing `pack_context` / `AstCache` path. It does **not** change STREAM-302
> PageRank, percentile math, `SEMANTIC_ANCHOR_SCORE`, or the anchor exemption.
> It does **not** touch surgery / decoder / Z3 / BMC gates. It does **not** fuse
> `StructuralGraph::from_cache` into serialize. It does **not** use
> `refresh_parse_with` as a pack fast path. It does **not** add an MCP tool,
> server, or gateway. It does **not** widen the public Cloud Run
> `autonomy-edge` allowlist or set `SYMBOTREE_ALLOW_TOOLS=all`.

---

## 1. Verdict (architecture)

**CTXPACK-2000 made the discipline travel and the baselines honest. The pack
path still paid for three avoidable costs that only show up under agent load.**

1. **`pack_file_at_threshold` double-walked the stream.** It called
   `serialize_cached` only to probe control-flow/`func` before cutoff, then
   `serialize_ranked_cached` — which calls `serialize_cached` again. That is
   **two stream walks per threshold attempt**, and CTXPACK-1904's ladder can
   multiply the attempts. Graph build (`StructuralGraph::from_cache`) is a
   *different* pass and stays out of this epic.
2. **Every comprehend path reopened SQLite and always upserted.** Multi-file
   batches paid `open_cache` + `parse` + `upsert_parse` even when
   `files.source_hash` already matched the masked source. Warm repeats are the
   common agent case.
3. **`recompute_ancestor_hashes` re-prepared SQL every ancestor level.** The
   child SELECT `prepare` sat inside the climb loop; merkle semantics were fine,
   prepare churn was not.

None of the three needs a new tool, a ranking rewrite, or a surgery change.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2101** | `pre_had_*` + single ranked serialize on pack | 78 | Implemented on its PR | Record faithfulness probes before retain; drop the *extra* `serialize_cached` in platform; keep benchmark unranked for metrics |
| **CTXPACK-2102** | Masked `source_hash` warm skip (design A) | 79 | Implemented on its PR | One `AstCache` per request; warm hit skips parse/upsert; pack still uses raw |
| **CTXPACK-2103** | Hoist prepares in `recompute_ancestor_hashes` | 80 | Implemented on its PR | Prepare parent/child/UPDATE stmts once; no merkle algorithm change |

### Dependencies

```text
CTXPACK-2000 (complete; next_open was None)
        │
        ▼
CTXPACK-2101 (pre_had_* + single ranked serialize)
        │
        ▼
CTXPACK-2102 (masked warm skip)
        │
        ▼
CTXPACK-2103 (ancestor prepare hoist)
```

---

## 3. Measured before / after (call counts)

| Path | Before | After |
|------|--------|-------|
| `pack_file_at_threshold` stream walks | 2 per threshold attempt (`serialize_cached` + ranked's internal `serialize_cached`) | **1** (`serialize_ranked_cached` only) |
| CTXPACK-1904 ladder (lossy → 60 → 40) | up to 6 stream walks | up to **3** |
| `pack_context_comprehend` per path (warm) | open + parse + upsert + pack | **hash(masked) match → pack only** (one shared cache) |
| `recompute_ancestor_hashes` | `prepare(child SELECT)` × ancestor depth | **4 prepares once** outside the loop |

STREAM-302 percentile math, PageRank damping/iterations, and surgery/reparse DoD are untouched.

---

## 4. Out of scope (do not reopen)

- Dense PageRank / HashMap→Vec rewrite (FP cutoff risk)
- Fusing graph construction into serialize
- Surgery ancestor-set / skip-reparse
- `refresh_parse_with` as pack fast path (still runs `diff_parse_with`)
- CTXPACK-1800 / 1900 / 2000 completed tickets
