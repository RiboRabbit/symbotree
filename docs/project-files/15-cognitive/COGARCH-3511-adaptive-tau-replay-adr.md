# COGARCH-3511 | Adaptive τ + Offline/Session Replay

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3510 E5 clinic depth sandbox; COGARCH-3501 homeostasis ladder; COGARCH-3508/3509 live non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed ladder  
**Out of scope:** E3 CRDT (3512); E6 sticky (3513); E∞ Cov (3514); **online plasticity weight updates (3515 — remains chartered)**; new MCP tools; edge widen; STREAM-302 rewrite

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **adaptive τ + replay (3511) only**. Plasticity stays **3515 chartered** — zero SGD code.
2. **[Systems Architect]:** Reuse `HomeostasisState` / fatigue ladder; eviction ≻ clamp remains supreme; hook offline consolidation on `evolve` (H(S) ratchet), not a second MCP tool.
3. **[Algorithmic Master]:** τ schedule \(O(1)\)/turn; replay consolidate \(O(M\log M)\) over retained outcomes with \(M\le 64\); refuse full-corpus exponential search.
4. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — better recovery under the same `pack_context`, not more tools.
5. **[AI/ML]:** Adaptive τ is a **controllable closed-form schedule**, not online SGD. SGD / weight updates are 3515.
6. **Charter silent on numeric floors:** assume `clamped_rate=0` happy path; replay recovery turns \(\le\) no-replay under the stated fixture soak; fixed path byte-deterministic for identical \(L_t\) sequences.

---

## 1. Problem

COGARCH-3501 shipped an explicit \(L_t\) / fatigue ladder with a **one-shot** \(\Delta\theta=+5\) on ThresholdUp entry. Under sustained overload the threshold does not continue to schedule, and recovery waits purely on fatigue step-down — no offline consolidation of session outcomes. After 3510 clinic depth, product sequence requires **adaptive τ + replay** before E3/E6/E∞/plasticity.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Adaptive τ schedule

**[Cognitive Neuroscientist / AI/ML]:** Borrowed property is **attentional thresholding under load** (narrow selectivity when overloaded), not “brain-like intelligence.”

\[
\tau_{t+1}=\mathrm{clip}_{[\tau_{\mathrm{base}},\,99]}\bigl(\tau_t+\Delta(L_t,F_t)\bigr)
\]

| Predicate | \(\Delta\) | Notes |
|-----------|-----------:|-------|
| Enter ThresholdUp | \(+5.0\) | Classic 3501 entry |
| Adaptive armed ∧ \(F\ge\) ThresholdUp ∧ \(L_t>1\) ∧ \(k\ge 2\) | \(+2.5\) | Sustained schedule |
| Adaptive ∧ \(F=\) Normal ∧ \(L_t\le 0.70\) ∧ \(\tau>\tau_{\mathrm{base}}\) | \(-2.5\) | Soft online recover |
| Else | \(0\) | Fail-closed hold |

`SYMBOTREE_ADAPTIVE_TAU=0` forces the classic fixed ladder (eval honesty companion to `LOAD=0`).

### 2.2 Offline / session replay

**[Cognitive Neuroscientist]:** Sleep-like **offline replay** = reorganize / re-score under residual budget **without competing with online perception**.

**Engineering property:** batch consolidation of session horizon / outcome rows between turns (prefer `evolve` / H(S) ratchet).

Ring buffer \(M\le 64\) of \((L_t,\mathrm{Cov},\tau,\mathrm{salience})\). Consolidate:

1. Sort by salience \(O(M\log M)\), \(\mathrm{salience}=\mathrm{Cov}/(1+|L_t-1|)\).
2. Top-half credit set: recover-majority \(\Rightarrow\) \(\Delta=-2.5\) toward base; else hold.
3. Never below \(\tau_{\mathrm{base}}\), never above \(99\).

### 2.3 Systems placement

**[Systems Architect]:** `on_turn` records outcomes; `pack_context_evolve` calls `replay_offline` after the turn. Online `land`/`roam` stay perception-critical; eviction ≻ clamp unchanged.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Adaptive τ apply | \(O(1)\) |
| Replay push | \(O(1)\) amortized |
| Replay consolidate | \(O(M\log M)\), \(M\le 64\) |
| Space | \(O(M)\) outcomes |
| Full-corpus / exponential AST search | **refused** |

**Optimality:** Closed-form schedule is optimal for *deterministic eval reproducibility*, not for Bayes-optimal τ under unknown load processes (intractable without a load prior). Soak gates feasibility + recovery lift, not OPT gap.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| `clamped_rate` happy path | \(=0\) | Unit + soak proxy (retained ≤ B) |
| Adaptive τ honesty | moves only under §2.1 predicates | Unit `adaptive_tau_moves_only_under_lt_predicates` |
| LOAD=0 / fixed path | deterministic identical \(L_t\) ⇒ identical \(\tau\) | Unit + `SYMBOTREE_ADAPTIVE_TAU=0` |
| Replay lift | turns_with ≤ turns_without (fixture soak) | Rust + Python KPI |
| Live 3508 | `weight_source` starts with `calibrated:` | Live MCP `land` |
| Live 3509 | `quotient.ticket=COGARCH-3509` or hubs `role`/`aid` | Live MCP `land` |
| Live 3510 | `e5_clinic_depth.py` present on plane checkout | Path probe |
| `context_loss` / `clamped` | false on happy-path land | Live MCP |
| STREAM dialect | unchanged | Schema / bench markers |
| New MCP tools | 0 | Allowlist / markers |
| Plasticity SGD | absent; 3515 remains `chartered` | Source scan + catalog |

---

## 5. Falsifiers

- \(\tau\) rises under \(L_t\le L_{\mathrm{soft}}\) with no eviction (predicate violation).
- Happy-path `clamped_rate>0` while coverage honesty claims 1.0 without eviction.
- Replay arm recovers **slower** than no-replay on the stated fixture soak.
- Fixed/`ADAPTIVE_TAU=0` path nondeterministic for identical inputs.
- Live land under default LOAD stamps `fixed` (3508 regress).
- E2 quotient / `role`/`aid` envelope disappears when rich path fits (3509 regress).
- 3510 clinic module missing from plane checkout.
- STREAM-302 IntentOp vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- Plasticity weight-update / SGD code lands; 3515 flipped off `chartered`.

---

## 6. Stress-test

- **Breaks:** \(\tau\) oscillation if hysteresis (\(L_{\mathrm{recover}}<L_{\mathrm{soft}}\)) is ignored near the soft band.
- **Scales badly:** Unbounded replay buffer \(\Rightarrow\) \(O(t\log t)\) growth; **cap \(M=64\)** is mandatory.
- **Dumb wins:** Fixed \(\tau\) + no replay beats fancy adaptive schedule on short deterministic eval fixtures (`policy=fast` + `LOAD=0` + `ADAPTIVE_TAU=0`).
- **B starvation:** Aggressive sustained \(+\Delta\tau\) under tiny \(B\) can over-shed — eviction must still win; soak watches coverage honesty.

---

## 7. Residual risks

1. **τ oscillation** — borderline \(L_t\) near soft/hard without enough recover streak.
2. **Replay overfitting to fixtures** — synthetic recover-majority may not match live session mix.
3. **Fatigue ladder regression** — adaptive path must not skip RoamOnly / admit gates.
4. **B starvation under aggressive τ** — higher \(\tau\) shrinks streams; monitor Cov under fixed B.

---

## 8. Guarded online plasticity (3515) — still chartered

**Product ask (binding):** remains approved but **chartered only**. Sequence: 3511→3512→3513→3514→**3515**. Zero plasticity SGD in this PR.

---

## 9. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3511 (this)** | Adaptive τ + replay buffer + ADR/KPI | 3510 | \(O(M\log M)\) consolidate; clamped_rate=0 | evidence JSON | tests + draft PR |
| 3512 | E3 CRDT | 3507 Phase 0 | merge commutativity | isolation=0 leak | multi-client ask |
| 3513 | E6 sticky atlas | 3512+E4 | blast radius | fleet KPI | sticky host |
| 3514 | E∞ Cov soak | prior | Cov→1 under B | soak | honesty laws |
| **3515** | Guarded online plasticity | 3514 + product ask | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5 and 3515 charter.
