# OPT-council-architecture-20260826

**Type:** Architecture analysis + surgical OPT ship (not a catalog epic)  
**Status:** Phase 0 shipped on this branch (`OPT-evict-b-exact`, `OPT-query-warm-skip`)  
**Plane:** private MCP only. `mcp_tools_new=0`. No `autonomy-edge` widen.  
**Evidence surface:** live `pack_context` land/roam/travel/edit + `query_ast_node` + `list_*` this session (`world_id=arch-opt-council-2bd9`).  
**Catalog:** do **not** invent Phase 50. OPT notes follow LIVE-AUDIT / OPT-platform-pack-clamp discipline.

---

## Assumptions (stated before claims)

1. Live heal queue is empty (`list_heal_queue.item_count=0`). Unsolved work is **algorithmic leftover**, not an open bug ticket.
2. STREAM-302 dense PageRank (CTXPACK-2300..2303) is **frozen bit-identical**. This note does not reopen damping, CSR layout, or score equality.
3. `pack_context` on public `autonomy-edge` stays forbidden (R7).
4. TTFT/thermal numbers from `simulate_ttft_us` remain **simulated**, not GPU traces.
5. Horizon size in production is \(n\lesssim 250\) loci and \(B\le 8000\) tokens unless a caller passes a larger budget.
6. `nodes.named` in SQLite is a **boolean**, not an identifier string. Named locate still needs source spans.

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

Locate now uses the same predicate and skips upsert when warm. Parse is still paid (named locate walks `find_named_subtree` on the in-memory tree; `nodes.named` is a boolean, not a DNS NAME).

**Complexity.**

| Path | Before | After (this ship) | Next (Phase 1, not shipped) |
|------|--------|-------------------|-----------------------------|
| Cold locate | parse \(\Theta(N)\) + upsert \(\Theta(N)\) writes | same | same |
| Warm hash/node_id/index | parse + upsert | parse + **0 writes** | **0 parse**, cache queries only |
| Warm named | parse + upsert + walk | parse + **0 writes** + walk | `cached_tree` \(O(N)\) SQL + walk, 0 parse |

**Metric + target.**

| Metric | Target | How measured |
|--------|--------|----------------|
| `cache_warm` on 2nd `query_ast_node(name=greet)` | `true` | unit `query_ast_node_warm_skips_upsert_until_source_hash_changes` |
| Match `hash`/`node_id` identity warm vs cold | equal | same test |
| Cold after content change | `cache_warm=false` | Phase 1 (not in this unit; hash mismatch ⇒ upsert) |

**[Cognitive Neuroscientist]:** this is **working-memory reuse**, not plasticity. Warm skip is hippocampal pattern completion of an unchanged engram (source_hash). It does not update \(\sigma\) weights (`LOAD=0` still fail-closed).

---

### P3 — World `evict_until_fits` is \(O(n^2 R)\) (NOT shipped)

Live code (edit-pack node_id 14869): each victim **re-sorts** and **rebuilds JSON** then tokenizes:

\[
T = \sum_{k=1}^{n} \bigl(O(k\log k)+R_k\bigr) = O(n^2\log n + n\cdot R)
\]

where \(R=\) `ApproxCl100kTokenizer.count(payload.to_string())`. COGARCH-3501 already named the preferred fix (one sort + pop) and parked exact DP as "unnecessary." P1 shows DP **is** cheap for additive costs. World payload cost is **not additive** (JSON envelope), so exact knapsack on `c_v` can still overshoot `estimate_payload_tokens`.

**[Applied Mathematician] — chemical potential search.** If \(T(\text{drop }k\text{ lowest-}\rho\text{ items})\) is monotone nonincreasing in \(k\), binary search \(k^\star\) with \(O(\log n)\) rebuilds. Monotonicity can fail if compact JSON encoding grows when an array shrinks (rare). Gate: if a midpoint is *larger* than fewer drops, fall back to linear.

**Metric (Phase 1):** p95 `evict_until_fits` wall time on \(n=128\) synthetic hubs, \(R\approx 2\) ms/rebuild. Target: \(\le 8\) rebuilds vs \(\le 128\) today (\(\ge 16\times\) fewer tokenizations). Measure via a unit that counts `rebuild` closures.

**Do not ship** in the same PR as P1: world.rs KPI soak (`cogarch_3501_overload_soak_eviction_beats_clamp`) is the freeze. Binary search is a **behavior-preserving** transform only under monotonicity.

---

### P4 — PageRank mixing is over-tight for rank *order* (parked; freeze)

Dense Jacobi (edit-pack `pagerank`, node_id 2954): damping \(d=0.85\), stop \(\|x_{t+1}-x_t\|_1<10^{-8}\). Google-matrix contraction \(\lambda\le d\):

\[
\|x_t-\pi\|_1 \le \frac{\|x_{t+1}-x_t\|_1}{1-d} \le \frac{10^{-8}}{0.15}\approx 6.7\cdot 10^{-8}.
\]

CTXPACK-2302 after-state pins **38..=55** iterations. Percentile cutoff only needs pairwise order. Inversions require \(|\pi_i-\pi_j|\lesssim 10^{-4}\) at \(\varepsilon=10^{-4}\) stop — far looser.

**[Algorithmic Master]:** Gauss–Seidel / Anderson acceleration typically halves iterations on the same unique \(\pi\) (Perron vector of the column-stochastic Google matrix). **Forbidden here** without a new freeze: 2303 is bit-identical dense vs hashmap Jacobi.

**Metric if ever reopened:** STREAM-304 \(\bar r\ge 0.75\), `context_loss=0`, iteration p95 \(\le 25\), \(\|x^{\mathrm{GS}}-x^{\mathrm{Jacobi}}\|_1\le 2\varepsilon\). Until product asks: **document, do not ship** (LIVE-AUDIT already green).

Personalized docs PPR already caps iters at 43 (SYMBODOC P16). Graph build is \(O(n^2)\) `claims_related`; \(n\le 80\) (neighborhood cap) ⇒ \(6400\) comparisons. Not a hot spot.

---

### P5 — Named locate is a zone-file scan, not a NAME index (parked)

**[Out-of-the-Box / DNS]:** BIND does not walk the zone file for every `A? greet`. It has an in-memory NAME index. Symbotree stores `nodes.named INTEGER` (tree-sitter `is_named`), **not** the identifier. `find_named_subtree` walks the tree and slices source at `[start_byte,end_byte)`.

A `nodes.ident TEXT` column (or a sidecar `CREATE INDEX idx_nodes_ident ON ident(path, ident)`) would make named locate \(O(\log N)\) after a warm hash check, matching the COGARCH-3525 `query(name)→edit` happy path.

**Cost of adding it:** CACHE schema bump, Merkle-irrelevant (ident is not in \(H_{node}\)), backfill on upsert, secret masking must hash/redact idents that look like credentials.

**Metric (Phase 2):** p95 named locate on `platform.rs` (~5k+ nodes). Target: warm named \(\le 5\) ms vs current parse+walk. Measure `std::time` in a daemon unit with a fixture copy of a large file.

**Simpler approach that can outperform:** process-local LRU of `(path, source_hash) → Arc<AstNode>` (DNS resolver cache, TTL = process lifetime). No schema change. Hit rate \(\approx 1\) inside a session. Loses across daemon restart (acceptable; SOA re-transfer).

---

### P6 — Negative caching for named misses (parked)

LIVE-0005 already returns `not_found=true` with \(O(N)\) work. RFC 2308 NXDOMAIN caching: store `(path, source_hash, name) → miss` with TTL.

**Bound.** If an agent retries a typo \(k\) times, cost \(k\cdot T_{\mathrm{parse}}\). With negative cache, \(T_{\mathrm{parse}}+ (k-1)\cdot O(1)\). Target: second miss \(\le 0.2\) ms. Invalidate on `source_hash` change (serial).

**Breaks down:** names that appear only after unmasking (`masked_parse` honesty path) must **not** be NXDOMAIN-cached from the masked miss.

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
| DNS | NAME index / NXDOMAIN TTL | \(O(\log N)\) locate / \(O(1)\) miss | Phase 2 |
| Statistical physics | Google-matrix mixing \(1-d=0.15\) | iteration cap / early stop | P4 parked (freeze) |
| Chemistry | van't Hoff \(\pi=Mt/B\); Kraft \(\sum 2^{-t}\le 1\) | MUST-Split / codec floor | already SYMBODOC-3804 |
| Chemistry | Le Chatelier (drop lowest-priority species) | conflict priority | already 3807 |
| Spectral graph | Cheeger / Ising | docs conflict (opt-in) | already 3807 |
| Neuro | synaptic pruning = percentile cutoff | STREAM-302 | frozen |
| Neuro | working memory \(K=8\) | pack-reply journal | SYMBODOC-3903 |
| Control | homeostasis \(L_t\) vs \(\tau\) | evict ≻ clamp | COGARCH-3501 live |

No Arrhenius joules or Landauer \(k_BT\ln 2\) in session accounting (SYMBODOC P17 still holds).

---

## 3. What this branch ships (Phase 0)

1. **`knapsack_evict_b`** — exact DP when \(n(B+1)\le 2\cdot 10^6\); \(O(n\log n)\) greedy otherwise; MUST `cost=0` pinned; original survivor order preserved.
2. **`query_ast_node`** — skip `upsert_parse` when masked `source_hash` matches; honesty fields `cache_warm`, `warm_skip_ticket=OPT-query-warm-skip`, `warm_skip_claim_bound=query_locate_warm_skip_upsert_not_stale_ast`.

Non-goals held: no new MCP tool/mode; no STREAM-302 change; no world.rs eviction rewrite; no edge allowlist; `main` untouched.

---

## 4. Buildable roadmap

### Phase 0 — this PR (gate: unit tests)

- **Build:** P1 DP + P2 warm skip.  
- **Deps:** none.  
- **Claim:** OPT on the textbook gap; second locate does not rewrite SQLite.  
- **Metric:** tests named above green; `cargo test -p symbotree-decoder knapsack`; `cargo test -p symbotree-daemon query_ast_node_warm`.  
- **Gate:** those tests + existing media/docs knapsack MUST recall.

### Phase 1 — world Evict_B rebuilds + skip-parse locate

- **Build:** (a) `evict_until_fits` one-sort + monotone binary search on \(k\) with linear fallback; (b) warm hash/node_id/index locate without Tree-sitter (`cached_tree` / `nodes_by_hash` only).  
- **Deps:** Phase 0 in main; COGARCH-3501 soak still green.  
- **Claim:** rebuild count \(O(\log n)\) when monotone; warm hash locate \(O(\log N)\) SQL.  
- **Metric:** p95 warm `query_ast_node(hash=…)` on `samples/hello/hello.py` \(\le 2\) ms; world soak `clamped=false`.  
- **Gate:** 3501 soak + world KPI floors (`LAND*/B`, `TravelEfficiency`).  
- **Falsify:** binary search increases tokens vs linear on any fixture → keep linear.

### Phase 2 — DNS NAME index + NXDOMAIN

- **Build:** optional `ident` column **or** process LRU of parsed trees; negative cache keyed by `(path, source_hash, name)`.  
- **Deps:** Phase 1 skip-parse so the index is the hot path, not a second parse.  
- **Claim:** warm named locate \(O(\log N)\) or \(O(1)\) LRU.  
- **Metric:** p95 named locate `greet` on a ≥5k-node file \(\le 5\) ms; second miss \(\le 0.2\) ms.  
- **Gate:** CACHE-203 masking tests; no ident leaking secrets.  
- **Falsify:** LRU stale after surgical install without invalidation.

### Phase 3 — PageRank early-stop *order* oracle (product ask only)

- **Build:** optional \(\varepsilon=10^{-4}\) for STREAM rank (not cache hashes).  
- **Deps:** explicit freeze re-ratify vs 2303 **order** (keep-set equality), not bit-identical scores.  
- **Metric:** keep-set Jaccard \(=1\) vs \(\varepsilon=10^{-8}\) on STREAM-304; iters p95 \(\le 25\).  
- **Falsify:** any STREAM-304 fixture keep-set changes.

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
- **[Master Roadmapper]:** Phase 0 now; Phase 1 skip-parse + world \(k\)-search; Phase 2 NAME/NXDOMAIN; Phase 3 PageRank only on ask.  
- **[Ultra-Realistic]:** an agent that `query_ast_node`s `knapsack_evict_b` twice in one turn used to wipe/rewrite every node row; now the second call is a read.  
- **[Out-of-the-Box]:** the constraint (integer token costs, tiny \(nB\)) **is** why exact DP is free — the "unnecessary" remark in COGARCH-3501 was the leftover.
