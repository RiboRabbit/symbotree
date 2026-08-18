# SYMBODOC — ENGINE-401 thermal / Evict_B / PPR metric ledger

**Read:** live `pack_context` comprehend + `query_ast_node` → `mode=edit`  
**Files:** `crates/symbotree-engine/src/prefill.rs`, `crates/symbotree-decoder/src/media_adapter.rs`  
**This session pack:** raw **14560** → stream **571**, reduction **0.9608**, `context_loss=false`, prefix once then `schema_ref`.

These solutions are **not new physics engines**. They **bind SymboDoc to formulas already in the binary**, with numbers computed from those formulas.

---

## 1. Measured in-tree laws (verbatim via edit)

**TTFT (ENGINE-401):**

\[
\mathrm{TTFT}(n)=250\,\mu\mathrm{s}+12\,\mu\mathrm{s}\cdot n
\]

(`SIMULATED_BASE_OVERHEAD_US=250`, `SIMULATED_US_PER_TOKEN=12`.)

**Thermal work proxy (EX14):**

\[
W(n)=n\cdot\mathrm{TTFT}(n)\cdot 10^{-6}
\]

(`thermal_work`; `THERMAL_WORK_SCALE=1e-6`.)

**Thermal reduction:** \(1-W(n_s)/W(n_r)\). Suite test: \(\ge 0.75\).

When \(n\gg 250/12\approx 21\), \(W\propto n^2\), so

\[
1-\left(\frac{n_s}{n_r}\right)^2
\]

is an excellent approximation (rel error \(<10^{-4}\) on the rows below).

**Evict_B:** drop any item with `cost > B`; then repeatedly remove **min** `value/cost` (`value_density`; `cost=0` ⇒ density \(+\infty\), never victim). Returns count evicted. **½-approx** of 0-1 knapsack (greedy).

**Media cost:** `media_cost_tokens(bytes)=(bytes+3)/4` (≈ 4 bytes/token). Admit iff `sum_c + c_m ≤ B`.

**MD ingress already exists:** `markdown_sections` / `parse_atx_heading` (AGENT-3707). Do not invent a second Markdown grammar for 3803.

---

## 2. Computed metrics (same formulas)

| Scenario | \(n_r\) | \(n_s\) | TTFT speedup | Thermal red | Meets ≥0.75? |
|----------|--------:|--------:|-------------:|------------:|:------------:|
| This MCP batch | 14560 | 571 | **24.64×** | **0.9984** | yes |
| STREAM-304 suite totals | 12966 | 1383 | **9.25×** | **0.9885** | yes |
| Docs corpus vs v1 body | 88800 | 232 | **351×** | **0.999993** | yes |
| 4 pages vs v1 | 7400 | 232 | **29.35×** | **0.9989** | yes |
| 1 page vs v1 | 1850 | 232 | **7.40×** | **0.9831** | yes |
| 1 page vs v0 pack (3215) | 1850 | 3215 | **0.58×** | **−2.01** | **FAIL** |

Physics agrees with Doc-R1b: **fat prefix+body is thermodynamically worse than one raw page**.

12-turn session thermal red (v1 replies vs 4×1850/turn): **0.9995** (derived; same \(W\)).

**KV / VRAM (schema 24 GiB ceiling):** crude \(2\cdot 32\cdot 4096\cdot 2\) B/token ⇒ ~**49k** tokens fill 24 GiB. v1 body/4-page = **0.031** of that KV. Target: docs pack seq_len ≪ 49k (already true at 232).

**Landauer at 300 K:** \(k_B T\ln 2 \approx 2.87\times 10^{-21}\,\mathrm{J/bit}\). Erasing \(88800-232\) tokens ×32 bits ≈ \(8\times 10^{-15}\,\mathrm{J}\) — **not an engineering metric** (CMOS ≫ floor). Do **not** put Landauer joules in 3809. Keep only reversible-cite (pointer) as the useful dual.

---

## 3. Solutions these numbers justify

### P1 — Score SymboDoc with ENGINE-401, not adjectives
3809 must emit `ttft_raw_us`, `ttft_stream_us`, `thermal_reduction_ratio` using `simulate_ttft_us` / `thermal_work`. Gate: thermal_red \(\ge 0.75\) (same as prefill tests). Stretch: speedup \(\ge 8\) on \(\hat p\ge 2\) (STREAM-304 analogue 9.25).

### P2 — MUST as `BudgetItem { cost: 0 }` or infinite value in `knapsack_evict_b`
Proof: `value_density` is \(+\infty\) at `cost=0` ⇒ never min-victim. If `cost>B`, `retain` drops it → **MUST-Split** (already EC1). Reuse the function; do not fork knapsack.

### P3 — Cite cost = `media_cost_tokens(|evidence|)`
Evidence 95 tokens ≈ 380 bytes ⇒ `c_m=(380+3)/4=95`. Admit `sum_c+c_m≤B`. Same inequality as YAML/MD media.

### P4 — Ingress via `markdown_sections` (already packed)
\(O(n)\) ATX split. 3803 should call this, not tree-sitter-md, unless ATX-only fails fixtures.

### P5 — PageRank iterate \(\lceil \log\varepsilon/\log 0.85\rceil\) times
\(\varepsilon=10^{-3}\) ⇒ **43** iters; \(10^{-6}\) ⇒ **86**. Bound \(\lambda_2\le d=0.85\) on the Google matrix. Docs PPR (N4) must cap iters (don’t run 1000).

### P6 — PPR hop budget
Walk mass remaining \(\le d^k\): hop 4 → **0.52**, hop 6 → **0.38**. Default probe `k=1` is too local for “auth→order→webhook”; docs roam should use **k=4..6** or until mass \(<0.4\).

### P7 — Q10 freshness (chemistry, ops intensity)
If edit-rate “temperature” +10 (dimensionless), \(k\to 2k\), \(t_{1/2}\) halves. Webhook still required for \(P_{\mathrm{stale}}\le 0.01\); Q10 only sizes sweep cadence when webhooks miss.

### P8 — Do not claim Landauer joules
Informational reversible cite stays; physical \(k_B T\ln 2\) is ~15 orders below CMOS. Honesty.

---

## 4. Stress-test

- TTFT/thermal are **simulated**, not GPU traces (`PrefillMeasurementKind` / mock backends). Speedup 351× vs 88k dump is the **model**, not a wall-clock LLM.
- `knapsack_evict_b` is greedy, not optimal 0-1.
- KV 49k-token ceiling is a **crude** transformer sketch, not the engine’s real allocator (16 GiB soft / 24 GiB hard is the schema claim).

**Ticket hook:** SYMBODOC-3811 + 3809 emit P1–P3 fields; 3803 reuses `markdown_sections`; P5–P6 bound PPR.

**v3 (attention / KV / van't Hoff / Kraft / land-floor):**
`SYMBODOC-3800-engine-physics-chemistry-v3.md`. P9–P18 bind `symbolic_attention`
(+10/+20), KV occupancy 16/4096, \(\pi=Mt/B\), Kraft \(t\ge 8\), and forbid
`land`/`quest`/`travel` for docs \(B=240\).
