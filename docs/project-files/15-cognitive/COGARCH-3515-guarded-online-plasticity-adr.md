# COGARCH-3515 | Guarded online plasticity (Cal gate; LOAD=0 pin; no edge mutators)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3514 E∞ Cov soak; COGARCH-3513 E6 sticky; COGARCH-3512 E3 CRDT; COGARCH-3511 adaptive τ+replay; COGARCH-3508/3509/3510 live non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed ladder; **3507 cross-tenant refuse**; **3512–3514 honesty non-regress**; **fail-closed plasticity default** via `SYMBOTREE_PLASTICITY=0`  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; CLOUD-1607 full E4 FS stitch; continuous STDP; multi-host plastic weight sync; silent maturity-file mutation

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3515 only**. 3510–3514 stay non-regress; thin marker/catalog wiring only.
2. **[Systems Architect]:** Plasticity honesty rides existing `land` / `roam` / `evolve` as envelope field `plasticity` — **no new MCP tool, no new mode enum**.
3. **[Senior Developer]:** Session-local weight overlay only; never silently rewrite `.symbotree/sigma-weights-maturity-v1.json`.
4. **[Algorithmic Master]:** Per admitted update \(O(d)\) with \(d=40\) (4 contexts × 10 features); refuse unbounded spike history (cap ≤ 64 samples/turn).
5. **[AI/ML]:** Loss uses existing credit residuals (hub score/confidence vs target), not a parallel ranking universe.
6. **[Cognitive Neuroscientist]:** Clip+prior ≈ synaptic scaling / homeostatic bound on weight norms; Cal gate ≈ consolidation gate; `LOAD=0` / `PLASTICITY=0` ≈ plasticity off during measurement.
7. **[Out-of-the-Box]:** Constraint is the feature — fail-closed default makes CI/eval deterministic without arguing for continuous learning.
8. **Product ask:** approved 2026-08-08; sequence frozen \(3510\to\ldots\to3514\to3515\).

---

## 1. Problem

After E∞ Cov soak (3514), fleet cognition still lacks a **guarded** path for online σ-weight adaptation. Unconstrained online updates risk (a) silent maturity drift under eval pins, (b) Cal(\(σ\)) bypass, (c) weight explosion, (d) public-edge mutators. Need discrete, auditable, fail-closed plasticity — not continuous STDP.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Synaptic scaling / homeostatic plasticity | Project onto compact set \(\mathcal{C}\) (box clip around prior) | \(\|w-w_0\|_\infty\le\varepsilon\) always |
| Gated consolidation | Cal(\(σ\)) + env pins admit write | No silent long-term write |
| Offline-prior SGD | Ridge pull \(\lambda(w-w_0)\) | Catastrophic-forgetting control without full CL circus |
| Measurement quiescence | `LOAD=0` and/or `PLASTICITY=0` | Deterministic σ ranks in CI |

Explicitly **not** continuous STDP: updates are discrete, gated, and capped.

### 2.2 Formal update

Let \(w_t\in\mathbb{R}^{d}\) be session plastic weights, \(w_0\) the offline calibrated prior (3508 maturity `ee35f1f…`), credit residual \(r_t= \hat\sigma_t - y_t\) from existing hub score signals, features \(s_t\).

\[
\tilde w_{t+1}
=
\Pi_{\mathcal{C}}
\Big(
  w_t - \eta_t\big(r_t\, s_t + \lambda (w_t - w_0)\big)
\Big)
\]

with box projection \(\Pi_{\mathcal{C}}(w)_i=\mathrm{clip}(w_i,\, w_{0,i}-\varepsilon,\, w_{0,i}+\varepsilon)\).

**[Applied Mathematician]:** For \(L(w)=\tfrac12(w\cdot s-y)^2+\tfrac{\lambda}{2}\|w-w_0\|_2^2\), the gradient step above is exact for the linear score model (σ-linearized). With \(\tanh\) link the PoC uses the same first-order residual form; closed-form global optimum is not claimed — PoC proves gate+clip invariants.

**Admission predicates (all required; else `applied=false`):**

1. `SYMBOTREE_SIGMA_WEIGHTS_LOAD≠0` (LOAD=0 ⇒ hard no-op).
2. `SYMBOTREE_PLASTICITY∈{1,true,on,yes}` (default **off** / fail-closed).
3. Cal gate: `weight_source == calibrated:<SIGMA_WEIGHTS_MATURITY_CONTENT_HASH>`.
4. At least one credit sample in the bounded buffer (else `reason=no_credit_signal`).
5. Never write maturity bytes; overlay is session-local + auditable.

### 2.3 Systems placement

**[Senior Developer]:** On every successful `land` / `roam` / `evolve`, emit `plasticity` honesty envelope (always). Attempt guarded update only when predicates pass. Envelope fields: `applied`, `reason`, `cal_gate`, `clip`, `delta_l2`, `load0_pin`, `plasticity_enabled`, `prior_hash`, `complexity`, `ticket=COGARCH-3515`.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Guarded update | \(O(d)=O(1)\) for fixed \(d=40\) |
| Credit buffer ingest | \(O(k)\), \(k\le 64\) |
| Space | \(O(d)\) overlay + \(O(k)\) buffer; refuse unbounded history |
| Exact Bayes / full continual learning | **refused** |

**Stability sketch:** Under box \(\mathcal{C}\) compact and \(\eta\lambda\in(0,1)\), \(\|w_{t+1}-w_0\|_\infty\le\varepsilon\) by construction of \(\Pi_{\mathcal{C}}\) — weight explosion falsifier is therefore a clip bug, not a learning-rate guess.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Silent drift under LOAD=0 | **0** | maturity `content_hash` + weights byte-identical across N sessions |
| Cal bypass | **0** | adversarial: fixed/uncalibrated ⇒ `applied=false` |
| Edge mutator | **0** | `AUTONOMY_EDGE_TOOLS` byte-stable; no write path |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) always | unit + soak |
| Eval determinism | LOAD=0 + PLASTICITY=0 ⇒ identical σ ranks | CI |
| Non-regress 3508–3514 | honesty envelopes present | live MCP land/roam/evolve/merge/sticky + `e_infinity` |
| `mcp_tools_new` | **0** | schema / tool inventory |
| Auto-merge | false | promote status / policy |

Defaults: \(\eta=0.01\), \(\lambda=0.1\), \(\varepsilon=0.25\).

---

## 5. Falsifiers

- Silent maturity mutation under `LOAD=0`.
- Cal bypass (`applied=true` without calibrated maturity hash).
- Edge allowlist gains `pack_context` or any plastic mutator tool.
- \(\|w-w_0\|_\infty>\varepsilon\) after an admitted update.
- New MCP tool or new `pack_context` mode for plasticity.
- L5 auto-merge / `main` promotion by closed-loop.
- 3508–3514 honesty envelopes regress on private-plane.

---

## 6. Stress-test

- **Breaks:** Tiny corpora game credit residuals → rapid clip saturation; Cal-gate starvation (`applied=false` forever if deploy honesty regresses to `fixed`); prior over-pull (\(\lambda\) large) kills adaptation.
- **Scales badly:** Unbounded per-spike history without cap; multi-host plastic sync without E4 bit-identity.
- **Dumb wins:** Frozen calibrated weights only (3508 maturity, `PLASTICITY=0`) beat fancy online updates on short deterministic eval fixtures — that is the intended CI path.
- **σ tint nondeterminism:** Eval pins `policy=fast` + `LOAD=0` + `PLASTICITY=0` (+ `ADAPTIVE_TAU=0` when fixed ladder required).

---

## 7. Residual risks

1. Credit-signal sparsity → chronic `no_credit_signal` under enablement.
2. Session overlay not yet spliced into ontology scoring by default (Phase 1 follow-on) — honesty proves gates/math first.
3. Multi-host plastic sync blocked on E4.
4. Adversarial label injection if clinic/human credit is untrusted (out of scope; clinic stays sandbox).

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0 (this PR)** | Module + gates + clip SGD + envelope + harness | 3514 | \(\Pi_{\mathcal{C}}\) bound; \(O(d)\) | LOAD=0 drift=0; Cal bypass=0; edge=0 | tests + draft PR + live MCP |
| **1** | Optional session overlay → ontology tint when `PLASTICITY=1` | Phase 0 | rank lift under held Cal | ΔPrecision@K ≥ 0 on clinic sandbox | enablement flag evidence |
| **2** | Durable plastic artifact (separate from maturity prior) | Phase 1 | hash-audited promote | promote_ready=false until human | refuse silent maturity overwrite |
| **N (final)** | Multi-host plastic sync iff E4 lands | E4 + Phase 2 | CRDT/LWW on plastic deltas | cross-host drift=0 under same tenant | else prove single-host only |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity, enabling plasticity admits clipped updates with `applied=true` and Cal gate pass; under `LOAD=0` or `PLASTICITY=0`, N≥3 land sessions leave maturity hash `ee35f1f…` and σ ranks identical. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- CLOUD-1607 full E4 FS stitch.
- Continuous STDP / unbounded spike logs.
- Reopen 3510–3514 as product work beyond non-regress + thin wiring.
