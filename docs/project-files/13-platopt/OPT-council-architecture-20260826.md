# OPT-council-architecture-20260826

**Type:** Architecture analysis + surgical OPT ship (not a catalog epic)  
**Status:** `live_proven_post_redeploy` on plane tip `7128193` (PR #306). Phase 0–3 shipped (`OPT-evict-b-exact`, `OPT-query-warm-skip`, `OPT-evict-until-fits-k`, `OPT-query-warm-parse-skip`, `OPT-query-nxdomain`, `OPT-pagerank-order`, `OPT-query-ident`). P7 unlocks remain locked.  
**Plane:** private MCP only. `mcp_tools_new=0`. No `autonomy-edge` widen.  
**Evidence surface:** live `pack_context` land/edit + `query_ast_node` + `list_*` post-redeploy (`world_id=opt-post-redeploy-2bd9`). Matrix: [`OPT-live-mcp-post-redeploy-evidence.json`](OPT-live-mcp-post-redeploy-evidence.json).  
**Catalog:** do **not** invent Phase 50. OPT notes follow LIVE-AUDIT / OPT-platform-pack-clamp discipline.

---

## Assumptions (stated before claims)

1. Live heal queue is empty (`list_heal_queue.item_count=0`). Unsolved work is **algorithmic leftover**, not an open bug ticket.
2. STREAM-302 dense PageRank (CTXPACK-2300..2303) freeze stays **bit-identical at \(\varepsilon=10^{-8}\)** for `pagerank` + `RankOptions::default`. Thresholded STREAM keep-sets use the Phase 3 order oracle (\(\varepsilon=10^{-4}\)) with keep-set Jaccard \(=1\).
3. `pack_context` on public `autonomy-edge` stays forbidden (R7).
4. TTFT/thermal numbers from `simulate_ttft_us` remain **simulated**, not GPU traces.
5. Horizon size in production is \(n\lesssim 250\) loci and \(B\le 8000\) tokens unless a caller passes a larger budget.
6. `nodes.ident` is a **masked** NAME index (v7). `#CRED_*` / secret-shaped names are stored NULL. `nodes.named` remains the tree-sitter boolean.

## Live post-redeploy (2026-08-26T12:27Z)

PR #306 merged to `main` (`7128193`). User redeployed latest MCP via tinf `n1` [run 32967534136](https://github.com/RiboRabbit/tinf/actions/runs/32967534136) (step 18 hold after health/tools assert). Live `pack_context` land reports `plane_tip_git_sha=7128193`, `lag_kind=none` vs `origin/main`. Public `autonomy-edge` allowlist diff vs pre-306 is empty.

| Case | Observed |
|------|----------|
| Warm named `pagerank` | `ident_hit=true`, `parse_skipped=true`, `cache_warm=true`, `node_id=3019` |
| Second named miss | `nxdomain_hit=true`, `not_found=true`, `match_count=0` |
| STREAM order oracle | `stream_threshold` + `pagerank_options_for_keep_set` + keep-set Jaccard test present in `rank.rs` stream |
| L5 / plasticity / P7 | `promote_ready=false`, `l5_unlock_present=false`, `plasticity_enabled=false` |
| Heal queue | `item_count=0` |
| Tools | 17, `mcp_tools_new=0` |

---

## 0. What the live world actually is

Land (`mode=land`, \(B=8000\), `clamped=false`, `context_loss=false`) returned 12 Cargo continents. Hot-path scores: `symbotree-daemon` 0.577 / `symbotree-stream` 0.578. Heal surface: `symbotree-decoder` 0.473. Travel stream→engine: 1 hop, `Travel*/B=0.0136`, \(\eta\approx 490\times\) vs dumping the dest continent stream.

Homeostasis this session: \(L_t\) fell 0.78 → 0.23 after roam; policy `passthrough`; `evicted_count=0`. Plasticity envelope present but `plasticity_enabled=false` (`LOAD=0` pin). Tip lag none vs `origin/main`.

**[Systems Architect]:** the product is already a bounded working-set machine (atlas + horizon + Evict_B + Merkle \(H(S)\)). Remaining pain is **locate cost**, **eviction optimality**, and a few **honesty/UX** gaps — not missing continents.

---

## 1. Formal leftover problems (ranked)

### P1 — Evict_B was \(\tfrac12\)-approx 0-1 knapsack (SHIPPED this branch)

**Mechanism borrowed:** 0-1 knapsack DP (Kellerer/Pferschy/Pisinger), not "smarter eviction." Cost-0 MUST items are a **hard pin** (infinite chemical potential), analogous to a conserved species that cannot be the reaction product of a density sort.

**Claim.** Let items \((v_i,c_i)\) with \(c_i\in\mathbb{N}\), \(v_i\ge 0\), capacity \(B\). Density-greedy eviction (drop \(\arg\min v_i/c_i\) until \(\sum c\le B\)) is a \(\tfrac12\)-approximation of

\[
\mathrm{OPT}=\max\Bigl\{\sum_i v_i x_i : \sum_i c_i x_i\le B,\ x_i\in\{0,1\}\Bigr\}
\]

when every remaining item has \(c_i\le B\). It is **not** OPT.

**Proof sketch (standard greedy gap).** Instance \(A=(v=1,c=1)\), \(B_*=(v=1.9,c=2)\), budget \(B=2\). Densities \(\rho_A=1>\rho_{B_*}=0.95\). Greedy keeps \(A\) (value \(1\)). OPT keeps \(B_*\) (value \(1.9\)). Ratio \(1/1.9<\tfrac12\) is avoided only because the textbook \(\tfrac12\) proof also takes \(\max(\text{greedy fill},\text{best single})\); **plain min-density eviction does not**, so the live code could return value \(1\) on this instance.

Exact DP fill:

\[
\mathrm{dp}[t][w]=\max\bigl(\mathrm{dp}[t-1][w],\ \mathrm{dp}[t-1][w-c_t]+v_t\bigr)
\]

with take-bits for \(O(n)\) reconstruction. Time/space \(\Theta(nB)\).

**When exact is admissible.** Cell cap \(n(B+1)\le 2\cdot 10^6\) (~2 MiB). For \(n=250\), \(B=8000\): \(2.0\cdot 10^6\) cells — on the cap, microseconds. For \(n=3\), \(B=10^6\): fall back to one \(O(n\log n)\) density sort (same survivors as the old \(O(n^2)\) min-scan; densities are set-independent).

**Metric + target.**

| Metric | Before | Target | How measured |
|--------|--------|--------|----------------|
| Value on the \((1,1.9)\) instance | \(1.0\) (greedy) | \(1.9\) (OPT) | unit `knapsack_evict_b_exact_closes_half_approx_gap` |
| MUST recall @ \(B=5\) with two cost-5 rivals | \(1.0\) | \(1.0\) hold | `knapsack_evict_b_exact_pins_cost_zero_must` |
| Feasibility \(\sum c\le B\) | exact by loop | hold | existing media + docs suites |
| Time | \(O(n^2)\) min-scan | \(O(nB)\) exact or \(O(n\log n)\) greedy | Big-O; \(nB\le 2\cdot 10^6\) ops |

**Distance to theory.** DP is OPT for integer costs. We give up OPT only when \(n(B+1)>2\cdot 10^6\), where greedy \(\ge\tfrac12\) OPT remains.

---

### P2 — `query_ast_node` rewrote the zone on every locate (SHIPPED this branch)

**Mechanism borrowed:** DNS SOA serial / NXDOMAIN negative-cache *admission*, not "smarter search." RFC 2308: if the zone serial is unchanged, a resolver serves from cache and does not re-transfer the zone. CTXPACK-2102 already did this for `pack_context`. Locate did not.

**Measured structure (edit-pack of `upsert_parse`, node_id 2606):** every `upsert_parse` does `DELETE FROM nodes/edges/files` + full re-insert. Cost \(\Theta(N)\) writes for \(N=\) AST nodes. `query_ast_node` always parsed **and** upserted.

`pack_context` warm path:

\[
\texttt{masked\_digest}=H(\mathrm{mask}(\mathrm{raw})),\qquad
\texttt{warm}\iff \texttt{files.source\_hash}=\texttt{masked\_digest}.
\]

Warm named now reconstructs the tree from SQLite (`subtree_as_ast`) or a process LRU of 8 `Arc<AstNode>` (DNS resolver cache, TTL = process lifetime). Tree-sitter is not run when `files.source_hash` matches the masked digest. `nodes.named` is still a boolean — there is no `ident` column — but the walk is on a cached tree, not a re-parse.

**Complexity.**

| Path | Before | After Phase 0 | After Phase 1–2 (this ship) |
|------|--------|---------------|-----------------------------|
| Cold locate | parse \(\Theta(N)\) + upsert \(\Theta(N)\) writes | same | same |
| Warm hash/node_id/index | parse + upsert | parse + **0 writes** | **0 parse**, cache queries only |
| Warm named | parse + upsert + walk | parse + **0 writes** + walk | `subtree_as_ast` / LRU + walk, 0 parse |
| Warm named miss (2nd) | parse + walk | parse + walk | **NXDOMAIN \(O(1)\)** |

**Metric + target.**

| Metric | Target | How measured |
|--------|--------|----------------|
| `cache_warm` on 2nd `query_ast_node(name=greet)` | `true` | unit `query_ast_node_warm_skips_upsert_until_source_hash_changes` |
| Match `hash`/`node_id` identity warm vs cold | equal | same test |
| `parse_skipped` on 2nd named / hash locate | `true` | `query_ast_node_warm_skips_parse_on_hash_node_id_and_index` |
| `nxdomain_hit` on 2nd typo miss | `true` | `query_ast_node_nxdomain_hits_on_second_named_miss` |

**[Cognitive Neuroscientist]:** this is **working-memory reuse**, not plasticity. Warm skip is hippocampal pattern completion of an unchanged engram (source_hash). It does not update \(\sigma\) weights (`LOAD=0` still fail-closed).

---

### P3 — World `evict_until_fits` is \(O(n^2 R)\) (SHIPPED this branch)

Live code used to re-sort and rebuild JSON on every victim:

\[
T = \sum_{k=1}^{n} \bigl(O(k\log k)+R_k\bigr) = O(n^2\log n + n\cdot R)
\]

where \(R=\) `ApproxCl100kTokenizer.count(payload.to_string())`.

**Shipped:** one density sort + binary search for the smallest drop-count \(k^\star\) with \(O(\log n)\) rebuilds. Gate: sampled \(T(k)\) must be monotone nonincreasing; if a midpoint *grows* when more items drop (JSON envelope is not additive), **linear fallback** on the same precomputed order (behavior = historical drop-one-by-one). `evict_until_fits_with_bank` uses the same search with `min_keep=1`, then the existing cheapest-bank rehydrate.

**Metric:** unit `evict_until_fits_binary_search_matches_linear_and_logs_rebuilds` — \(n=64\), rebuilds \(\le 12\) vs linear 64, survivors identical. Non-monotone spike fixture still fits or empties. Bank rehydrate non-regress.

---

### P4 — PageRank mixing is over-tight for rank *order* (SHIPPED order oracle; freeze scores untouched)

Dense Jacobi (edit-pack `pagerank`): damping \(d=0.85\), freeze stop \(\|x_{t+1}-x_t\|_1<10^{-8}\). Google-matrix contraction \(\lambda\le d\):

\[
\|x_t-\pi\|_1 \le \frac{\|x_{t+1}-x_t\|_1}{1-d} \le \frac{10^{-8}}{0.15}\approx 6.7\cdot 10^{-8}.
\]

CTXPACK-2302 after-state still pins **38..=55** iterations on `RankOptions::default` (freeze). Percentile cutoff only needs pairwise order. Thresholded `rank_symbol_stream` now stops at \(\varepsilon=10^{-4}\) (`STREAM_RANK_ORDER_TOLERANCE`). Cache hashes and `pagerank()` freeze tests stay at \(10^{-8}\). Gauss–Seidel / Anderson still **forbidden** (2303 bit-identical Jacobi).

**Metric (shipped):** `opt_pagerank_order_oracle_keep_set_jaccard_one_on_stream_304` — STREAM-304 keep-set Jaccard \(=1\) vs \(\varepsilon=10^{-8}\); order-oracle iters p95 \(\le 25\).

---

### P5 — Named locate is a zone-file scan, not a NAME index (SHIPPED `nodes.ident` + process LRU)

**[Out-of-the-Box / DNS]:** BIND does not walk the zone file for every `A? greet`.

**Shipped:** CACHE schema v7 `nodes.ident TEXT` (masked source only; `#CRED_*` / secret-shaped names stored NULL) + `idx_nodes_path_ident`. Warm `query_ast_node(name)` is a SQLite NAME lookup (`ident_hit=true`) matching `find_named_subtree` preference. Process LRU (cap 8) remains the fallback when ident is NULL (surgical install without source). No unmasked secrets in SQLite.

Honesty: `ident_hit=true`, `ident_ticket=OPT-query-ident`.

### P6 — Negative caching for named misses (SHIPPED)

LIVE-0005 already returns `not_found=true`. RFC 2308 NXDOMAIN: store `(path, source_hash, name) → miss` (cap 1024, overflow clear). Checked **before** tree walk when the zone is warm. Inserted only after a real miss. **Not** cached for `masked_parse` (name in raw source, absent from masked AST).

Honesty: `nxdomain_hit=true` on cache hit. Second miss of a typo skips parse **and** `subtree_as_ast`.

---

### P7 — Unlock-gated / multi-host leftovers (not OPT)

WORLD-3608 `fleet_posture=single_host_proven`; AGENT-3712 `live_multi_host_claimed=false`; L5 `promote_ready=false`. These are **product locks**, not math bugs. Do not "optimize" them into existence.

Plasticity `eta=0.01`, `lambda=0.1`, clip box \(\varepsilon=0.25\) is fail-closed. Online SGD here would be **catastrophic forgetting** of calibrated \(\sigma\) (`57319b31…`) without the Cal gate.

---

## 2. Physics / chemistry / maths / DNS map (only where the mechanism exists)

| Field | Mechanism | Engineering property | Status |
|-------|-----------|----------------------|--------|
| Combinatorial opt | 0-1 knapsack DP | OPT value under integer \(c\) | **shipped** P1 |
| DNS | SOA serial | skip zone rewrite when serial matches | **shipped** P2 |
| DNS | NAME index / NXDOMAIN TTL | \(O(\log N)\) locate / \(O(1)\) miss | **shipped** P5 ident + P6 |
| Control | homeostasis \(L_t\) vs \(\tau\) | evict ≻ clamp; \(O(\log n)\) rebuilds | **shipped** P3 |
| Spectral | Jacobi order oracle | STREAM keep-set at \(\varepsilon=10^{-4}\) | **shipped** P4 |

No Arrhenius joules or Landauer \(k_BT\ln 2\) in session accounting (SYMBODOC P17 still holds).

---

## 3. What this branch ships (Phase 0–3)

1. **`knapsack_evict_b`** — exact DP when \(n(B+1)\le 2\cdot 10^6\); \(O(n\log n)\) greedy otherwise; MUST `cost=0` pinned; original survivor order preserved.
2. **`query_ast_node` SOA skip-upsert** — skip `upsert_parse` when masked `source_hash` matches; `cache_warm` / `OPT-query-warm-skip`.
3. **`evict_until_fits` \(k\)-search** — one density sort + monotone binary search with linear fallback; bank path unchanged (`min_keep=1`).
4. **`query_ast_node` skip-parse** — warm hash/node_id/index are SQL only; warm named uses `subtree_as_ast` + process LRU (cap 8). Honesty: `parse_skipped` / `OPT-query-warm-parse-skip`.
5. **NXDOMAIN** — `(path, source_hash, name)` miss cache (cap 1024). Honesty: `nxdomain_hit` / `OPT-query-nxdomain`. Never caches `masked_parse`.
6. **STREAM order oracle** — thresholded `rank_symbol_stream` Jacobi \(\varepsilon=10^{-4}\); 2303 freeze scores stay \(10^{-8}\). Ticket `OPT-pagerank-order`.
7. **`nodes.ident` NAME index** — CACHE v7; masked names only. Honesty: `ident_hit` / `OPT-query-ident`.

Non-goals held: no new MCP tool/mode; no STREAM-302 CSR/damping change; no edge allowlist; `main` untouched; **P7 unlocks not touched**.

---

## 4. Buildable roadmap

### Phase 0 — this PR (gate: unit tests)

- **Build:** P1 DP + P2 warm skip.  
- **Deps:** none.  
- **Claim:** OPT on the textbook gap; second locate does not rewrite SQLite.  
- **Metric:** tests named above green; `cargo test -p symbotree-decoder knapsack`; `cargo test -p symbotree-daemon query_ast_node_warm`.  
- **Gate:** those tests + existing media/docs knapsack MUST recall.

### Phase 1 — world Evict_B rebuilds + skip-parse locate (SHIPPED this PR)

- **Build:** (a) `evict_until_fits` one-sort + monotone binary search on \(k\) with linear fallback; (b) warm hash/node_id/index locate without Tree-sitter (`nodes_by_hash` / `subtree` / `node_hashes` only).  
- **Claim:** rebuild count \(O(\log n)\) when monotone; warm hash locate is SQL only.  
- **Metric:** `evict_until_fits_binary_search_matches_linear_and_logs_rebuilds`; `query_ast_node_warm_skips_parse_on_hash_node_id_and_index`.  
- **Falsify:** binary search increases tokens vs linear on any fixture → keep linear (implemented).

### Phase 2 — process LRU + NXDOMAIN (SHIPPED this PR)

- **Build:** process LRU of `(path, source_hash) → Arc<AstNode>` (cap 8); negative cache keyed by `(path, source_hash, name)`.  
- **Claim:** warm named locate is a cached-tree walk; second miss is \(O(1)\).  
- **Metric:** `query_ast_node_warm_skips_upsert_until_source_hash_changes` now also asserts `parse_skipped`; `query_ast_node_nxdomain_hits_on_second_named_miss`.  
- **Falsify:** LRU stale after surgical install — cold `source_hash` mismatch forces parse+upsert and invalidates the path.

### Phase 3 — PageRank order oracle + NAME index (SHIPPED this PR)

- **Build:** (a) thresholded STREAM rank \(\varepsilon=10^{-4}\) (`STREAM_RANK_ORDER_TOLERANCE`) without changing freeze `pagerank` default \(10^{-8}\); (b) CACHE v7 `nodes.ident` masked NAME index.  
- **Claim:** STREAM-304 keep-set Jaccard \(=1\) vs freeze; warm `query_ast_node(name)` is SQL.  
- **Metric:** `opt_pagerank_order_oracle_keep_set_jaccard_one_on_stream_304`; `query_ast_node_ident_index_matches_find_named_subtree`; `query_ast_node_warm_named_p95_under_5ms`.  
- **Falsify:** any STREAM-304 fixture keep-set changes; ident `node_id` ≠ `find_named_subtree`; `#CRED_*` stored in `ident`.

### Phase N — end-state (falsifiable)

**Achieved iff all hold on a 12-turn private-plane session against this repo:**

1. Session token reduction \(\ge 55\%\) vs raw (WORLD-3300 target; 1802 baseline 49.31%).  
2. `clamped_count=0`, `context_loss=0`.  
3. Warm `query_ast_node(name)` p95 \(\le 5\) ms on the largest first-party file that still fits the reply budget.  
4. Evict_B value on the textbook instance \(=1.9\) (already Phase 0).  
5. `mcp_tools_new=0`, edge allowlist byte-stable, `main` unforced.

**Failed iff any of:** keep-set regression on STREAM-304; MUST recall \(<1.0\) at \(B=240\); warm locate returns a different `node_id` than cold for an unchanged file; `cache_warm=true` after a content edit; public edge gains `pack_context`.

---

## 5. Stress-test of this analysis

- **Analogy breakdown:** DNS SOA is *bytes of a zone*; `source_hash` is *masked* text. Comparing raw hashes would false-miss on `#CRED_*` files (CTXPACK-2102). Warm skip must stay on the masked digest.
- **Exact DP scales badly** when someone passes \(B=10^9\) with \(n=10^3\) (\(10^{12}\) cells). The cell cap **refuses** that and greedy-falls back. That is the feature.
- **Simpler outperforms DP:** if all costs are equal, greedy *is* OPT and sorting is enough. Docs MUST-only packs with `cost=0` never enter DP. The textbook gap only appears when costs *differ*.
- **Simpler outperforms warm skip:** a process LRU of parsed trees would skip parse too; skip-upsert alone still pays Tree-sitter. Phase 0 is the SOA rewrite skip, not the full resolver cache.
- **World binary search** can lose to "just sum `c_v`" if the JSON tokenizer is replaced by additive stream_tokens (then P1 DP applies directly and is simpler).

---

## 6. Council one-liners

- **[Systems Architect]:** isolate OPT in decoder knapsack + daemon locate; do not touch stream rank freeze.  
- **[Senior Developer]:** skip-upsert is the 3am win — SQLite DELETE of `platform.rs` on every `greet` lookup was the footgun.  
- **[Applied Mathematician]:** DP is OPT; greedy gap is constructive, not vibes.  
- **[Algorithmic Master]:** \(O(nB)\) with a hard cell cap; greedy \(O(n\log n)\) fallback.  
- **[Cognitive Neuroscientist]:** working-memory reuse (hash match), not plasticity.  
- **[AI/ML]:** do not train Evict_B; credit assignment into \(\sigma\) stays Cal-gated.  
- **[QA Architect]:** unit gap instance + MUST pin + warm/cold locate; soak stays 3501.  
- **[QA Engineer]:** `greet` on `samples/hello/hello.py`; blank-name LIVE-0005 non-regress.  
- **[QA Specialist]:** acceptance = those tests green; defect escape = warm `node_id` drift.  
- **[Master Roadmapper]:** Phase 0–3 `live_proven_post_redeploy` on `7128193`; P7 unlocks stay locked.  
- **[Ultra-Realistic]:** an agent that `query_ast_node`s `knapsack_evict_b` twice in one turn used to wipe/rewrite every node row **and** re-parse; now the second call is a cache read (`parse_skipped=true`).  
- **[Out-of-the-Box]:** the constraint (integer token costs, tiny \(nB\)) **is** why exact DP is free — the "unnecessary" remark in COGARCH-3501 was the leftover. World \(k\)-search is the same idea for non-additive JSON cost.
