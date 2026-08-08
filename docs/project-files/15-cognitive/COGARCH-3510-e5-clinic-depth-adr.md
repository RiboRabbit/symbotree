# COGARCH-3510 | E5 Clinic Depth (Sandbox) — Ranked Dx→Rx under Scarce \(B\)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3509 E2 quotient atlas PoC live; COGARCH-3506 E5 Phase 0; COGARCH-3508 deploy honesty  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`  
**Out of scope:** adaptive τ+replay (3511); E3 CRDT (3512); E6 sticky (3513); E∞ Cov (3514); **online plasticity weight updates (3515 — catalog only)**; new MCP tools; edge widen

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **E5 clinic depth (3510) only**. Plasticity is product-approved but catalogued as **3515** — zero SGD code in this PR.
2. **[Systems Architect]:** Depth reuses the existing heal/closed-loop bridge; private-plane only; no second MCP tool; no `pack_context` mode=clinic.
3. **[Algorithmic Master]:** Ranking/proposal is \(O(n\log n)\) over candidate loci. Full AST exponential search is **refused**.
4. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — better Dx→Rx under the same `pack_context`, not more tools.
5. **[Senior Developer]:** Prefer `query_ast_node` + `edit` / SurgeryIntent for known loci; world navigation is the fallback when loci are unknown.
6. **Precision@K floor:** Charter silent on the depth floor; **assume \(\mathrm{P@K}\ge 0.7\)** (prior 3506 floor was \(0.66\)). Measured via labeled gold loci.

---

## 1. Problem

COGARCH-3506 opened E5 as sandbox auto-Dx→Rx with human merge, but proposals were thin: default σ fixtures + stub SurgeryIntents, Precision@K hovering at the \(0.66\) floor. Product ask after 3509 redeploy: deepen attending clinic **in sandbox only** — stronger Dx→Rx grounded in packed loci / SAST / heal-queue signals — without boiling the ocean into 3511–3515 implementations.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Attention as scarce budget + ranked σ

**[Cognitive Neuroscientist / AI/ML]:** Clinic “attention” is **not** “brain-like diagnosis.” The borrowed engineering property is **scarce resource allocation**:

\[
\mathrm{Attention}(C) \;=\; \bigl(B,\; \mathrm{rank}\{\sigma(v\mid C)\}_v\bigr)
\]

where \(B\) is the reply token budget and \(\sigma(v\mid C)\) is the WORLD-3304 contextual score. Fatigue / homeostasis still own eviction ≻ clamp upstream.

### 2.2 Dx→Rx as Precision@K credit assignment

Dx→Rx is **credit assignment over labeled clinic outcomes** already ingested (WORLD-340x fixtures + heal-queue / SAST signals), not open-ended codegen:

\[
\mathrm{P@K} \;=\; \frac{\lvert \mathrm{top}\text{-}K \cap \mathrm{Gold}\rvert}{K}.
\]

Target: \(\mathrm{P@K}\ge 0.7\) at \(K=5\) (assumption §0.6). Gold set is the committed fixture locus set enumerated in `e5_clinic_depth.GOLD_LOCI`.

### 2.3 Resolve preference

**[Senior Developer]:** When a locus is gold or carries `node_id`/`hash`, mark `resolve_path=query_ast_node_edit` and emit SurgeryIntent with `edit_preferred=true`. Unknown loci stay `world_navigation` stubs. Apply path remains dry_run / sandbox; `force_push_main=false`; `l5_auto_merge=false`.

### 2.4 Multi-signal fuse (still one tool)

Candidates fuse from: DEFAULT_WORLD_LOCI (3506), SAST findings JSON, heal-queue failing-tests JSON, optional live `pack_context` land/quest reply. Callers supply world replies; the module does not invent MCP tools.

---

## 3. Math claim / complexity

- **Fuse:** \(O(n)\) expected HashMap merge by path.
- **Rank:** \(O(n\log n)\) sort with key \((\neg\mathrm{gold},\, \neg\mathrm{edit},\, \sigma,\, -\lvert\sigma\rvert)\) under heal tint.
- **AST search:** refused — no exponential tree walk.
- **Precision@K:** empirical over gold; closed-form OPT ranking under arbitrary label noise is intractable → fixture gold is the measurable proxy.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Precision@K | ≥ 0.7 at \(K=5\) | Unit + evidence `precision_at_k` |
| `main_untouched` | true after every clinic apply attempt | Bridge dry_run + promote status |
| L5 auto-merge | false | Evidence / catalog |
| Live 3508 non-regress | hubs `weight_source` starts with `calibrated:` under default LOAD | Live MCP `land` |
| Live 3509 envelope | `quotient.ticket=COGARCH-3509` or hubs with `role`/`aid` when reply_cap allows | Live MCP `land` |
| `context_loss` / `clamped` | false on happy-path land/quest | Live MCP |
| STREAM dialect | unchanged | Schema / bench markers |
| New MCP tools | 0 | Allowlist / markers |
| Plasticity SGD in 3510 | absent | Source scan + catalog 3515 pending |

---

## 5. Falsifiers

- \(\mathrm{P@K} < 0.7\) on fused fixture gold at \(K=5\).
- Any clinic path sets `main_untouched=false` or force-pushes `main`.
- L5 auto-merge enabled / clinic leaves `sandbox_human_merge`.
- Live land under default LOAD stamps `fixed` (3508 regress).
- E2 quotient / `role`/`aid` envelope disappears when rich path fits (3509 regress).
- STREAM-302 IntentOp vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- Plasticity weight-update / SGD code lands in this PR (must stay 3515).

---

## 6. Stress-test

- **Breaks:** False Dx when gold fixtures ≠ live failure mode; stale SAST `node_id` vs live AST.
- **Scales badly:** Large \(n\) under tiny \(B\) → over-proposal; homeostasis eviction must win over clamp.
- **Dumb wins:** Known path → `query_ast_node` + `edit` beats clinic world navigation for a single locus. CI `policy=fast` + `LOAD=0` for D7/eval honesty.
- **σ overfitting:** Fixture-heavy gold can inflate P@K without generalizing — residual risk; 3511 replay is the intended mitigator (out of scope here).

---

## 7. Residual risks

1. **False Dx** — gold set incomplete relative to production defects.
2. **Over-proposal under \(B\)** — deep fuse surfaces more candidates than reply_cap can narrate.
3. **Sandbox escape** — if bridge miswired to non-dry-run apply (fail-closed checks required).
4. **σ overfitting to fixtures** — P@K looks green while live quest ranking differs.
5. **Stale node_id** — SAST fixture ids may not match live Tree-sitter ids; surgery must re-resolve.

---

## 8. Guarded online plasticity (3515) — catalog only

**Product ask (binding, 2026-08-08):** guarded online plasticity is **explicitly approved**, sequenced **last** among 3510→3515.

**Mechanism charter (no code in this PR):** constrained / offline-prior SGD **or** synaptic-scaling analogue with weight clip + Cal(σ) gate; fail-closed; `LOAD=0` eval pin preserved; no silent weight drift; no public-edge mutators.

**Falsifiers for 3515 (future):** silent weight drift under LOAD=0; Cal gate bypass; edge mutator; promote without human merge.

---

## 9. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3510 (this)** | Multi-signal ranked Dx→Rx + ADR/KPI | 3509 live | P@K≥0.7 | clinic evidence | sandbox `main_untouched` |
| 3511 | Adaptive τ+replay | 3510 merge+redeploy | fatigue dynamics | soak | homeostasis gates |
| 3512 | E3 CRDT | 3507 Phase 0 | merge commutativity | isolation=0 leak | multi-client ask |
| 3513 | E6 sticky atlas | 3512+E4 | blast radius | fleet KPI | sticky host |
| 3514 | E∞ Cov soak | prior | Cov→1 under B | soak | honesty laws |
| **3515** | Guarded online plasticity | 3514 + product ask | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5 and §8.
