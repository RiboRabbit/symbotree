# SYMBODOC — v3 engine physics / chemistry / math ratchet

**Read:** live `pack_context` (comprehend + edit) on private plane, this session.  
**Bytes source:** `plane_checkout` (`fs_identity=session`). Schema prefix emitted once (`schema_emitted: true` then `schema_ref` only).  
**Does not exist:** a measured docs-pack session ρ. **Does exist:** ENGINE-401 / Evict_B / attention / KV / SMT / roam constants in the binary.  
**Honesty:** numbers below are **computed from those functions**. They are not GPU traces and not SYMBODOC-3809.

Calculator: `docs/project-files/17-symbodoc/scripts/engine_physics_metrics.py`  
Prior thermal ledger: `SYMBODOC-3800-engine-prefill-evict-metrics.md` (P1–P8 still hold).

---

## 0. What `pack_context` measured this session

| Call | Paths | raw | stream | ρ | prefix |
|------|-------|----:|-------:|--:|--------|
| 1 | `prefill.rs` | 1787 | 84 | **0.9530** | `schema_emitted: true` |
| 2 | `raw_sql.c` (fixture smoke) | 170 | 20 | 0.8824 | `schema_ref` |
| 3 | edit `simulate_ttft_us` node_id **500** | 28 | verbatim | — | `schema_ref` |
| 4 | `vram` + `attention` + `kv_cache` + `smt/budget` + `constrained/decode` | 8672 | 384 | **0.9557** | `schema_ref` |
| 5 | edit `knapsack_evict_b` node_id **2445** | 224 | verbatim | — | `schema_ref` |
| 6 | edit `media_cost_tokens` node_id **2244** | 21 | verbatim | — | `schema_ref` |
| 7 | edit `symbolic_attention` node_id **269** | 607 | verbatim | — | `schema_ref` |

Comprehend bodies combined (calls 1+4): **10459 → 468**, ρ **0.9553**.

Verbatim laws:

```text
TTFT(n) = 250 + 12 n          // µs
W(n)    = n · TTFT(n) · 1e-6
c_m     = (bytes + 3) / 4
weight  = score + 10·anchor + 20·modified + 5·worthy
slots   = 8 + min(depth, 16)
```

`context_loss=false` on every comprehend. R4b honoured.

---

## 1. Computed metrics (script asserts all PASS)

| Scenario | \(n_r\) | \(n_s\) | TTFT speedup | Thermal red | ≥0.75 |
|----------|--------:|--------:|-------------:|------------:|:-----:|
| This session combined | 10459 | 468 | **21.44×** | **0.9979** | yes |
| This session `prefill.rs` | 1787 | 84 | **17.24×** | **0.9973** | yes |
| v1 query vs 4 pages | 7400 | 232 | **29.35×** | **0.9989** | yes |
| 1 page vs v1 pack | 1850 | 512 | **3.51×** | **0.9212** | yes |
| 1 page vs v0 pack | 1850 | 3215 | **0.58×** | **−2.006** | **FAIL** |

Physics still agrees with Doc-R1b: a fat STREAM prefix + v0 body is **thermodynamically worse** than one raw page.

---

## 2. New solutions these numbers justify (P9–P17)

### P9 — Bind claim rank to `symbolic_attention`, do not fork a scorer

MUST ⇒ `is_anchor` (**+10**). A just-cited `H_claim` ⇒ `modified` (**+20**).

**Theorem (unit simplex).** If PageRank scores live in \([0,1]\) (STREAM-302 probability vector), then

\[
w_{\mathrm{MUST}}\ge 10 > 1 \ge w_{\mathrm{EXAMPLE}}
\]

so MUST always sorts above EXAMPLE. Crossover would require \(\mathrm{score}_E > \mathrm{score}_M + 10\), which is impossible on a simplex.

**Metric:** MUST precision@\(k\) = **1.0** for \(k\ge|MUST|\) on the shared attention path. Suite analogue of `attention_prefers_insecure_and_modified`.

### P10 — Cite working set = KV pages, not adjectives

Each attention hit `pin_focus`es **one** 256 KiB page (`token_slots ≪ PAGE_BYTES` ⇒ `pages_needed=1`).

| Quantity | Value |
|----------|------:|
| 16 cites | 16 pages = **4.00 MiB** |
| occupancy | \(16/4096=\) **0.003906** |
| max resident working set | **1 GiB** (4096×256 KiB) |
| VRAM soft / hard | 16 / 24 GiB |

**Gate:** cite occupancy \(\le 0.01\) (16 cards PASS with 2.6× slack). Refuse a cite that would push occupancy \(>0.01\) rather than silently LRU a MUST pin.

Slots: \([8,24]\) per hit; 16 hits × 16 avg = **256** token_slots, same order as v1 body 232.

### P11 — SMT 50 ms is OpenAPI Hess, not MiniLM

`SMT_TIME_BUDGET=50ms` is ENGINE-403 CPU proof time. String/schema Hess for OpenAPI MUST fits in that envelope. Neural NLI does **not**. Sequential 16 cards × 50 ms = 800 ms — too slow for the 3803 p95 200 ms extract budget anyway.

**Rule:** default 3805 backend = exact OpenAPI / hash equality (fail-closed, \(O(1)\) per card). Neural NLI is opt-in with its **own** p95 (200 ms) and never claims the SMT 50 ms number.

### P12 — NLI stress at \(T=1.5\) (chemistry: Boltzmann)

`HALLUCINATION_STRESS_TEMPERATURE=1.5`. Logistic with logit gap 2:

\[
P(T)=\bigl(1+e^{-2/T}\bigr)^{-1}
\]

| \(T\) | \(P\) |
|------:|------:|
| 1.0 | **0.880797** |
| 1.5 | **0.791392** |

Relative drop **10.15%**. Calibration ECE at \(T=1.5\) must still be \(\le 0.05\) or the gate stays fail-closed (no soft rank boost).

### P13 — van't Hoff MUST-Split

Osmotic concentration of MUST tokens in the budget:

\[
\pi = \frac{M\, t}{B}
\]

Split iff \(\pi>1\). After split \(t_{\mathrm{id}}=8\):

| \(M\) | \(\pi(t=12)\) | action | \(\pi(t=8)\) | id-recall |
|------:|-------------:|--------|-------------:|:---------:|
| 8 | 0.400 | fit | 0.267 | 1.0 |
| 18 | 0.900 | fit | 0.600 | 1.0 |
| 22 | **1.100** | **SPLIT** | 0.733 | 1.0 |
| 30 | 1.500 | SPLIT | 1.000 | 1.0 |
| 31 | 1.550 | SPLIT | **1.033** | **FAIL** |

\(M_{\max}=\lfloor B/8\rfloor=30\) at \(B=240\). Same as 3804 claim 1, now named as van't Hoff so EC1 is a concentration overflow, not a special case.

### P14 — Kraft bound on the compact codec

Prefix-free lengths: \(\sum_i 2^{-t_i}\le 1\). Uniform \(t\), \(n\) cards: \(n\cdot 2^{-t}\).

| \(n\) | \(t\) | Kraft | |
|------:|------:|------:|--|
| 16 | 12 | 0.003906 | OK |
| 16 | 8 | 0.062500 | OK (MUST-Split) |
| 30 | 8 | 0.117188 | OK |
| 16 | 4 | **1.000000** | saturated |
| 17 | 4 | **1.062500** | **FAIL** |

**Do not** shrink cards below \(t=8\). \(t=12\) (p95≤16) has >250× Kraft slack.

### P15 — Never `land` / `quest` / `travel` a docs task

| Primitive | Engine floor | Docs task \(B=240\) |
|-----------|-------------:|--------------------:|
| `land`/`quest` | **3600** (2200 headroom + 1400 body) | 240/3600 = **0.067** — **refused** (LIVE-0004) |
| `travel` | Travel/B \(\le 0.05\) ⇒ ≤12 tokens | floor 120/240 = **0.50** — wrong primitive |

Docs uses **`comprehend` / `edit` (cite) / `roam`**. World land is corpus navigation, not claim packing. `mcp_tools_new` stays 0.

### P16 — PPR hop budget (re-assert with roam α)

`ROAM_TELEPORT_ALPHA=0.15` ⇒ \(d=0.85\), mean walk \(1/\alpha\approx 6.67\). Remaining mass \(d^k\): hop 4 = **0.522**, hop 6 = **0.377**. Mixing \(\lceil\ln\varepsilon/\ln 0.85\rceil\): **43** iters at \(10^{-3}\), **86** at \(10^{-6}\). Cap roam iters at 43. Default probe \(k=1\) is too local for API chains; docs roam **k=4..6**.

### P17 — Arrhenius / Q10 only sizes the miss-path sweeper

\(\lambda=2\) edits/day (EC6): \(P_{\mathrm{stale}}(1\mathrm{h})=0.080\), \(P_{\mathrm{stale}}(24\mathrm{h})=0.865\).  
Q10=+10 ⇒ \(\lambda'=4\): 1 h **0.154**, 24 h **0.982**.  
Sweeps for \(P\le 0.01\) without webhook: **0.12 h** (7.2 min). **Webhook remains mandatory.** Do not put Arrhenius joules or Landauer \(k_BT\ln 2\) (\(\sim 10^{-15}\,\mathrm{J}\)) in 3809.

### P18 — Le Chatelier for 3807 (default off)

A contradicting EXAMPLE is a stress. The equilibrium shift drops the **lowest-priority species**, never OpenAPI MUST. Same as Conflict Priority; chemistry name only. Metric unchanged: OpenAPI MUST recall **1.0**. Cheeger/Ising stay opt-in.

---

## 3. Ticket hooks

| ID | Bind |
|----|------|
| 3803 | Reuse `markdown_sections` / `parse_atx_heading` (AGENT-3707). No second MD grammar. |
| 3804 | van't Hoff \(\pi=Mt/B\); Kraft \(t\ge 8\); Evict_B MUST `cost=0`. |
| 3805 | OpenAPI Hess inside 50 ms SMT envelope; neural NLI opt-in; ECE at \(T=1.5\). |
| 3806 | Q10 sizes sweeper only; webhook for \(P_{\mathrm{stale}}\le 0.01\). |
| 3808 | Docs modes = comprehend/edit/roam. **No land/quest/travel** for \(B_{\mathrm{docs}}=240\). |
| 3809 | Emit `ttft_*`, `thermal_reduction_ratio`, `cite_kv_occupancy`, `vant_hoff_pi`, `kraft_ok`. |
| 3811 | P9 attention bonuses; P10 KV occupancy gate; P16 roam k=4..6. |

Invariants unchanged: `mcp_tools_new=0`; `autonomy-edge` byte-stable; no STREAM-302 rewrite; no `SYMBOTREE_ALLOW_TOOLS=all`.

---

## 4. Stress-test / not-proofs

- TTFT/thermal are **simulated** (`PrefillMeasurementKind::Simulated`).
- MUST dominance assumes STREAM scores \(\in[0,1]\). If a ranker emits raw visit counts \(>10\), N3 (anchor flag) is still the mechanism — the +10 is the proof, not the simplex.
- `knapsack_evict_b` is greedy ½-approx, not optimal 0-1.
- van't Hoff here is dimensionless concentration, not pascals.
- Docs session ρ is **not** proven until 3809 `approx_cl100k` harness.
