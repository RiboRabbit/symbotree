# CTXPACK-2301 | Dense adjacency / score storage design + spike measurements

**Type:** Ticket (epic CTXPACK-2300)
**Status:** Implemented
**Severity of the defect it closes:** Pack-path HashMap churn on every ranked pack after I/O fuse — design must land before any STREAM-302 rewrite
**Depends on:** CTXPACK-2203 (graph-fuse freeze closed), STREAM-302 `pagerank` / `StructuralGraph`

---

## 1. The problem, measured

`pagerank` today rebuilds HashMap-backed score / out-degree / inbound structures
on every call, then allocates a fresh `next` HashMap each power iteration.
`StructuralGraph.adjacency` is already `HashMap<u64, Vec<u64>>` keyed by sparse
Tree-sitter node ids.

After CTXPACK-2201/2202, ranked packs materialize AST/ASG once. The remaining
named cost on this path is map churn — but densifying without a freeze contract
risks FP-order drift at the percentile cutoff.

This ticket **does not rewrite PageRank**. It designs the dense layout and
measures the before-state so 2302 has a reviewed contract.

### Current HashMap layout (`crates/symbotree-stream/src/rank.rs`)

| Structure | Type | Lifetime | Role |
|-----------|------|----------|------|
| `StructuralGraph.adjacency` | `HashMap<u64, Vec<u64>>` | graph | Outbound adjacency keyed by sparse node id |
| `StructuralGraph.nodes` | `Vec<u64>` | graph | Insertion-order node list (iteration order) |
| `scores` | `HashMap<u64, f64>` | per `pagerank` call | Current rank vector |
| `out_degree` | `HashMap<u64, usize>` | per call | Out-degree for dangling + pull share |
| `inbound` | `HashMap<u64, Vec<u64>>` | per call | Reverse adjacency for **pull** formulation |
| `next` | `HashMap<u64, f64>` | **per power iteration** | Scratch rank vector (moved into `scores`) |

Power iteration walks `graph.nodes()` in insertion order. For each target it
pulls from `inbound[id]` (sources appended while scanning `nodes()` outbound
lists). Dangling mass is summed in the same `nodes()` order, then shared equally.

Asymptotic HashMap constructs **inside** one `pagerank` call (excludes graph
`adjacency`):

```text
hashmap_constructs = 3 + I     # scores + out_degree + inbound + next×I
per_iter_scratch   = I         # fresh next HashMap each iteration
I ≤ max_iterations (default 100); measured I ∈ [38, 55] on STREAM-304
```

---

## 2. Recommended dense layout: **CSR inbound + `Vec<f64>` ping-pong**

### Verdict

**Prefer CSR (compressed sparse row) for inbound adjacency**, with a stable
dense index map and two `Vec<f64>` score buffers. Do **not** ship SoA-of-maps
or `Vec<Vec<u64>>` as the end state.

| Candidate | Why |
|-----------|-----|
| **CSR inbound + dense scores (chosen)** | Pull PageRank is inbound-neighbor driven; CSR puts each node's in-neighbors in a contiguous slice — one alloc for all edges, sequential scan, no HashMap lookup per edge. Matches the current pull formulation. |
| SoA only (`Vec` scores, keep `HashMap` adjacency) | Removes score-map churn but leaves inbound rebuild / lookup cost; incomplete win. |
| `Vec<Vec<u64>>` adjacency | Beats HashMap keying but retains per-row allocs + pointer chasing; CSR is strictly better for the same index map. |

### Proposed storage (2302 target)

```text
nodes:        Vec<u64>           # sparse ids; order == today's StructuralGraph.nodes
index_of:     HashMap<u64, u32>  # sparse → dense 0..n-1 (build once; or binary search on sorted)
                                 # 2302 may keep a HashMap only for the index map, not for scores
out_degree:   Vec<usize>         # len n
inbound_off:  Vec<u32>           # CSR offsets; len n+1
inbound_adj:  Vec<u32>           # CSR edges (dense source indices); len = edge_count
scores / next: Vec<f64>          # len n; ping-pong (swap or double-buffer), no per-iter alloc
```

Optional later: CSR **outbound** for graph build / call-edge helpers. PageRank
hot path only needs inbound CSR + `out_degree`.

Public API stays `pub fn pagerank(...) -> HashMap<u64, f64>`: build the return
HashMap **once** from dense scores after normalize (or keep returning dense
behind a ratified follow-up — not in 2301/2302 default).

`StructuralGraph` storage densification may land in 2302 behind the same public
methods (`nodes`, `edge_count`, `add_edge`, `from_ast`) — still **no** cutoff /
damping / floor / anchor semantic change.

### Index map + pull-order preservation (FP risk)

1. Dense index `i` corresponds to `nodes[i]` — **same insertion order** as today.
2. Build inbound CSR by scanning `i in 0..n` and each node's outbound list in
   today's `Vec` order, appending dense source indices into `inbound_adj` — so
   `inbound_adj[inbound_off[j]..inbound_off[j+1]]` matches today's
   `inbound[&nodes[j]]` source order after remapping.
3. Iteration: for `i in 0..n`, accumulate pull from that CSR slice; dangling
   sum also walks `0..n`. This preserves the current associativity schedule for
   `f64` adds under the pull formulation.
4. Normalize over dense `scores` in `0..n` order (today sums `HashMap::values()`,
   which is **not** insertion-ordered — see freeze contract §4).

---

## 3. Freeze equality contract (draft → **ratified by CTXPACK-2303**)

**Preferred (primary) — RATIFIED:** **bit-identical** post-normalize scores for
every `node_id` present in the HashMap return, on all STREAM-304 fixtures under
default `RankOptions` (damping `0.85`, same tolerance / max_iterations). Dense
production normalize is deterministic `0..n`; 2302 measured **10/10**
bit-identical vs HashMap-pull under that schedule; 2303 closed the epic on that
baseline.

**Fallback (only if bit-identical fails after exhausting order-preservation
above):** a **ratified ε** (propose `1e-15` abs on each score, or document the
measured max residual) **and** **identical retained symbol sets** after
percentile cutoff + Semantic Anchor exemption + CTXPACK-2003 floor, on
STREAM-304 and the CTXPACK-2002 real-repo ratchet corpus. **Not used** in
CTXPACK-2303 closeout (no retained-set / ratchet disagreement).

### What 2303 will pin

| Pin | Source |
|-----|--------|
| Chosen equality mode (bit-identical **or** ratified ε + retained-set identity) | This contract, ratified in 2303 notes |
| Damping `0.85`, `MIN_THRESHOLD_PRE_SYMBOLS = 5`, `SEMANTIC_ANCHOR_SCORE` | Existing STREAM-302 / 2203 pins |
| Percentile cutoff math unchanged | `percentile_cutoff` |
| CTXPACK-2002 `compare_to_baseline` + ratchet tests | `real_repo_baseline.rs` |
| STREAM-304 manifest still **10** fixtures | `samples/benchmark/MANIFEST.txt` |
| LangGraph `pack_path_dense_pagerank` hard-requires 2301+2302+freeze | `pack_context_validate.py` |
| No MCP / allowlist / CTXPACK-2400 | Epic scope sentinel |

### Known HashMap-order footnote (must not surprise 2302)

Today's final `scores.values().sum()` walks HashMap iteration order. Dense
normalize will sum `0..n`. If bit-identical fails **only** because of that
summation order, 2302 should either (a) normalize in an order that reproduces
the HashMap sum schedule (not preferred), or (b) accept the fallback ε +
**identical retained sets** — retained sets are the product contract. Prefer
trying bit-identical first after preserving **pull** associativity; treat
normalize-sum order as the likely residual.

---

## 4. The fix (design + spike only) — landed

1. Dense layout specified above (CSR inbound + `Vec<f64>` ping-pong).
2. Before-state counters recorded on STREAM-304 (§5) via test-only
   `PagerankChurnSnapshot` hooks in `pagerank` (scores unchanged).
3. Freeze contract drafted (§3).
4. Cutoff / damping / floor / anchors **unchanged**; `pagerank` still
   HashMap-backed until CTXPACK-2302.
5. LangGraph `pack_path_dense_pagerank`: `design_spike_landed` /
   `ctxpack_2301_ok` hard once catalog marks 2301 implemented; 2302/2303 soft.

---

## 5. Before-state measurement table (acceptance currency)

Measured 2026-08-05 by
`rank::tests::ctxpack_2301_before_state_hashmap_churn_on_stream_304`
(default `RankOptions`; one AST + ASG path matching ranked pack graph build).

**Currency:** HashMap construct counts, per-iteration scratch allocs, node/edge
cardinality, power iterations. Wall-clock is supporting evidence only (not
recorded here).

| Fixture | nodes (`n`) | edges (`e`) | iterations (`I`) | HashMap constructs (`3+I`) | per-iter scratch |
|---------|-------------:|-------------:|-----------------:|---------------------------:|-----------------:|
| `r00_payments_ledger/main.cpp` | 1951 | 1976 | 49 | 52 | 49 |
| `r01_risk_gateway/main.cpp` | 1951 | 1976 | 49 | 52 | 49 |
| `r02_order_router/main.cpp` | 1951 | 1976 | 49 | 52 | 49 |
| `r03_inventory_svc/main.py` | 1771 | 1803 | 38 | 41 | 38 |
| `r04_auth_bff/main.js` | 1864 | 1889 | 43 | 46 | 43 |
| `r05_settlement_core/SettlementCore.java` | 2117 | 2142 | 55 | 58 | 55 |
| `r06_market_data/main.rs` | 1823 | 1848 | 48 | 51 | 48 |
| `r07_compliance_rules/main.kt` | 1774 | 1799 | 41 | 44 | 41 |
| `r08_reporting_etl/main.py` | 1771 | 1803 | 38 | 41 | 38 |
| `r09_shared_memory_bridge/main.cpp` | 1951 | 1976 | 49 | 52 | 49 |
| **Range** | **1771..=2117** | **1799..=2142** | **38..=55** | **41..=58** | **38..=55** |

Additional (not in `3+I`): one `StructuralGraph.adjacency` HashMap per graph,
plus a temporary `functions: HashMap<String, u64>` during `from_ast`.

### 2302 counter targets (informational)

| Counter | Before (this spike) | After (2302 target) |
|---------|---------------------|---------------------|
| HashMap constructs inside `pagerank` | `3 + I` (41..=58) | **0** for scores / out-degree / inbound / next (index map HashMap at most once at build) |
| Per-iteration scratch allocs | `I` fresh HashMaps | **0** (preallocated `Vec<f64>` ping-pong) |
| nodes / edges | as table | unchanged cardinality for same AST/ASG |
| STREAM-302 retained sets | reference | bit-identical scores **or** ratified ε + identical retained sets |

---

## 6. Acceptance

- [x] Dense layout design written (CSR inbound + `Vec<f64>` ping-pong; §2)
- [x] Before-state counters recorded (alloc / call-count / asymptotic; §5)
- [x] Freeze equality contract drafted (bit-identical vs ratified; §3)
- [x] `pagerank` still HashMap-backed; no STREAM-302 behavior change
- [x] Catalog: CTXPACK-2301 `implemented`; `next_open(21)` → CTXPACK-2302
- [x] No MCP / allowlist / CTXPACK-2400 work

## 7. Out of scope

Dense implementation (CTXPACK-2302), freeze closeout (CTXPACK-2303), surgery
(CTXPACK-2400), MCP surface changes, public Cloud Run `autonomy-edge` allowlist
widen, `SYMBOTREE_ALLOW_TOOLS=all`, reopening completed 1800–2200 / TINF-3100.
