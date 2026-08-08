# COGARCH-3516 | Plastic overlay → ontology σ tint

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3515 guarded online plasticity (Phase 0); COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3514 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default** via `SYMBOTREE_PLASTICITY=0`; **3507 cross-tenant refuse**; **3512–3515 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; CLOUD-1607 full E4 FS stitch; durable plastic artifact promote (**3517**); multi-host plastic sync; continuous STDP; silent maturity-file mutation; CI default `PLASTICITY=1`

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3516 only** — 3515 Phase 1 (overlay → ontology tint). 3517 / E4 remain chartered residuals.
2. **[Systems Architect]:** Tint rides the existing `plasticity` honesty envelope on `land` / `roam` / `evolve` — **no new MCP tool, no new mode enum**.
3. **[Senior Developer]:** Session overlay from 3515 may influence σ scoring only when gates pass; maturity FS never written.
4. **[Algorithmic Master]:** Tint weight resolution \(O(d)\) with \(d=40\); no extra full-corpus rescan.
5. **[AI/ML]:** Online weights affect **inference** only when armed; eval remains frozen-prior under `LOAD=0` / `PLASTICITY=0`. Credit still from existing hub residuals.
6. **[Cognitive Neuroscientist]:** Working-memory → long-term write stays gated (Cal + env pins). Tint = **retrieval bias under consolidated session weights**, not continuous STDP. Homeostatic box \(\Pi_{\mathcal{C}}\) remains invariant.
7. **[Out-of-the-Box]:** Constraint is the feature — fail-closed CI keeps ranks deterministic; enablement is ops-explicit.
8. **Product ask:** 3515 ADR froze Phase 1 as overlay→tint; implement now.

---

## 1. Problem

3515 admits clipped session overlays but does **not** splice them into ontology scoring. Without 3516, `applied=true` is honesty-only: ranks stay on calibrated/fixed priors. Need gated inference tint with full audit fields and zero silent maturity drift.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Gated consolidation (WM→LTM) | Cal(\(σ\)) + `LOAD`/`PLASTICITY` pins | Overlay influences retrieval only after predicates pass |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) from 3515 | \(\|w-w_0\|_\infty\le\varepsilon\) after tint path |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` | Deterministic σ ranks in CI / measurement |
| Inference-only online weights | Thread-local tint table on `QuestContext::weights()` | No parallel ranking universe; same \(\sigma=\tanh(w^\top s)\) |

### 2.2 Formal tint

\[
\sigma_{\mathrm{eff}}(v\mid C)
=
\sigma\big(v\mid C;\; w^{\mathrm{eff}}\big),
\quad
w^{\mathrm{eff}}
=
\begin{cases}
w^{\mathrm{plastic}}_{\mathrm{session}} & \text{if gates pass}\\
w^{\mathrm{calibrated/fixed}} & \text{otherwise (fail-closed)}
\end{cases}
\]

**Gates (all required):**

1. `SYMBOTREE_SIGMA_WEIGHTS_LOAD≠0`
2. `SYMBOTREE_PLASTICITY∈{1,true,on,yes}`
3. Cal(\(σ\)): `weight_source == calibrated:<ee35f1f…>`
4. Overlay exists for `world_id` with ≥1 admitted update (else `tint_reason=no_overlay`)
5. Never write `.symbotree/sigma-weights-maturity-v1.json`

**[Applied Mathematician]:** With \(\sigma=\tanh(w^\top s)\), Lipschitz of \(\tanh\) is 1, so
\[
\big|\sigma(w)-\sigma(w_0)\big|
\le
\|w-w_0\|_2\|s\|_2
\le
\sqrt{d}\,\varepsilon\,\|s\|_2
\]
under the box clip — score movement is bounded by the same \(\varepsilon\) that bounds weight explosion. No claim of clinic Precision@K lift without held labels; honesty-only is acceptable when data is sparse.

### 2.3 Systems placement

**[Senior Developer]:**

1. At start of `land` / `roam` / `evolve`, `begin_tint_scope(world_id)` evaluates gates and, if armed, installs a thread-local context-weight table into ontology.
2. `QuestContext::weights()` prefers the tint table when installed (else calibrated/fixed resolution unchanged).
3. End-of-turn `record_plasticity_turn` still runs the 3515 guarded update and merges tint honesty into the existing `plasticity` envelope.

Envelope field adds (not a new mode):

- `tint_applied: bool`
- `tint_reason: string`
- `tint_ticket: "COGARCH-3516"`
- `tint_contexts: [...]`
- `rank_delta_summary` (bounded: weight \(\ell_\infty/\ell_2\) deltas + optional capped hub mean \(|\Delta\mathrm{score}|\))
- keep `applied`, `reason`, `cal_gate`, `clip`, `maturity_fs_mutated=false`, `mcp_tools_new=0`

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Tint gate + overlay lookup | \(O(1)\) expected (hash map by `world_id`) |
| Install / resolve tint weights | \(O(d)=O(1)\) for fixed \(d=40\) |
| Per-locus σ under tint | Same \(O(\mathrm{FEATURE\_DIM})\) as today |
| Full-corpus rescan for tint | **refused** |
| Exact Bayes / durable promote | **refused** (3517) |

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Silent drift under LOAD=0 | **0** | maturity `content_hash` + σ ranks identical across N≥3 lands |
| Tint under default CI pins | **0** | `tint_applied=false` always in CI |
| Cal bypass tint | **0** | adversarial suite |
| Edge mutator | **0** | `AUTONOMY_EDGE_TOOLS` byte-stable |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + soak |
| Non-regress 3508–3515 | envelopes present | live land/roam/evolve |
| `mcp_tools_new` | **0** | schema inventory |
| Auto-merge | false | promote/policy |
| Clinic sandbox lift (enablement arm) | ΔPrecision@K ≥ 0 **or** explicit honesty-only if sparse | harness |

Defaults unchanged: \(\eta=0.01\), \(\lambda=0.1\), \(\varepsilon=0.25\).

---

## 5. Falsifiers

- Silent maturity mutation under `LOAD=0`.
- Cal bypass tint (`tint_applied=true` without calibrated maturity).
- Edge allowlist gains `pack_context` or any plastic mutator tool.
- \(\|w-w_0\|_\infty>\varepsilon\) after admitted update + tint path.
- New MCP tool or new `pack_context` mode for tint.
- L5 auto-merge / `main` promotion by closed-loop.
- CI default `PLASTICITY=1`.
- 3508–3515 honesty envelopes regress on private-plane.

---

## 6. Stress-test

- **Breaks:** Sparse hub residuals → overlay barely moves; tint looks like no-op (honesty still required). Cal starvation keeps `tint_applied=false` forever if deploy honesty regresses to `fixed`. Prior over-pull (\(\lambda\) large) damps adaptation before tint matters.
- **Scales badly:** Per-host session overlays without E4 bit-identity diverge under multi-host sticky attach.
- **Dumb wins:** Frozen calibrated weights (3508, `PLASTICITY=0`) beat fancy tint on short deterministic eval fixtures — that is the intended CI path. 3515 honesty-only also beats tint when credits are noise.
- **Overfit:** Few large residuals can pin weights to box corners; tint then systematically biases retrieval toward those corners until session ends.

---

## 7. Residual risks

1. First armed turn has no overlay yet → `tint_reason=no_overlay` until a prior admitted update exists (expected).
2. Durable plastic artifact promote is **3517** — session overlay dies with process.
3. Multi-host plastic sync blocked on E4.
4. Thread-local tint must not leak across parallel tests (serial lock + Drop clear).

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0 (3515 done)** | Guarded overlay + envelope | 3514 | \(\Pi_{\mathcal{C}}\) bound; \(O(d)\) | LOAD=0 drift=0 | live MCP |
| **1 (this PR)** | Overlay → ontology tint + honesty fields | Phase 0 | score Δ bounded by clip | tint CI=0; enablement `tint_applied=true` when operable | tests + draft PR + live MCP |
| **2 (3517)** | Durable plastic artifact (separate from maturity) | Phase 1 | hash-audited promote | promote_ready=false until human | refuse silent maturity overwrite |
| **N (final)** | Multi-host plastic sync iff E4 lands | E4 + 3517 | CRDT/LWW on plastic deltas | cross-host drift=0 same tenant | else prove single-host only |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity and an admitted overlay, enabling plasticity yields `tint_applied=true` with clip-bounded weight deltas and unchanged maturity hash `ee35f1f…`. Under `LOAD=0` or `PLASTICITY=0`, N≥3 land sessions leave maturity hash and σ ranks identical with `tint_applied=false`. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- CLOUD-1607 full E4 FS stitch.
- Durable plastic artifact promote (3517).
- Continuous STDP / unbounded spike logs.
- Reopen 3510–3515 as product work beyond non-regress + thin wiring.
- Make `PLASTICITY=1` the CI default.
