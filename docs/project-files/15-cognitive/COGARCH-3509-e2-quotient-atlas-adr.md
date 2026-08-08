# COGARCH-3509 | E2 Quotient Atlas PoC — Archetype Buckets over \(H_{\mathrm{node}}\) Signature

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3508 deploy honesty (calibrated σ live); WORLD-3300 E2 charter; WORLD-3302 land  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`  
**Out of scope:** E3 CRDT; E5 clinic depth; E6 sticky atlas; E∞ Cov; adaptive τ+replay; online plasticity

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **E2 PoC only**. Later epochs stay catalogued but unopened.
2. **[Systems Architect]:** Quotient is a **layer above STREAM** — land JSON may emit archetype hubs + instance refs; STREAM-302 math and IntentOp vocabulary are untouched.
3. **[Algorithmic Master]:** Full pairwise graph isomorphism is too slow for land; we give up exact class optimality for \(O(n)\) expected hashing + \(O(n\log n)\) greedy cover.
4. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — deepen land honesty, do not add MCP tools.
5. **[Senior Developer]:** At advertised floor \(B=3600\), quotient envelope must not empty the atlas; lean baseline hubs win when E2 JSON overflows reply_cap (CLOUD-1611).

---

## 1. Problem

Land emits full hub stream bodies per retained locus. When many hubs share structural intent shape, token cost scales as \(\sum_i s_i\) instead of an archetype atlas cost \(\propto m + \sum_i O(\log s_i)\) (instance refs). Charter E2 asks for multiplicity \(m^\star\!\approx\!3.18\) fitting one reply; PoC gate is softer (reuse ≥ 0.25).

---

## 2. Mechanism

### 2.1 Structural signature (not graph iso)

- Strip retained names from hub stream lines; keep IntentOp tokens.
- Form an **order-invariant op set** (sort + dedup); SHA-256; take hex prefix length \(L=16\).
- **[Cognitive Neuroscientist / AI/ML]:** Borrowed property is **lossy schema compression under attention budget** (predictive-coding style: shared template + instance pointer), not “brain-like” flavor. Biological parallel: cortical sparse codes reuse motifs; engineering property: fewer prefill tokens at fixed coverage.
- Exact file-root \(H_{\mathrm{node}}\) is recorded on loci for CACHE honesty but is too sparse across distinct crates for PoC bucketing (prefix collisions on distinct roots would be false friends).

### 2.2 Bucket build + greedy cover

- **Bucket build:** HashMap keyed by signature — \(O(n)\) expected.
- **Greedy cover:** Sort classes by size; admit under budget with cost  
  \(\mathrm{cost}(C) = s_{\mathrm{arch}} + \sum_{i\in C\setminus\{\mathrm{arch}\}} \min(R, s_i)\)  
  where \(R=8\) is the instance-ref token proxy. Sort is \(O(n\log n)\).
- **Closed-form OPT under \(B\):** set-cover — **not tractable**. Report reuse empirically.

### 2.3 Land emission

- Horizon still stores full bodies (H(S) / quest / rehydrate unchanged).
- Reply JSON: `role=arch|inst`, `aid=<prefix>`, optional `ref=true`; compact `quotient` object.
- **LAND_tokens** uses quotient billed cost; **LAND_base** is full-body baseline at same hub set.
- If rich E2 JSON exceeds `reply_cap`, fall back to lean pre-E2 hubs (floor safety).

---

## 3. Math claim

Let \(n\) instances, \(m\) classes, sizes \(s_i\), mean multiplicity \(\mu=n/m\).

\[
\mathrm{reuse} = 1 - \frac{1}{\mu} = \frac{n-m}{n}.
\]

Target reuse ≥ 0.25 ⟹ \(\mu \ge 4/3\). Charter \(m^\star=3.18\) ⟹ reuse \(\approx 0.686\) (aspiration, not PoC gate).

Token ratio claim (when classes large):

\[
\frac{T_{\mathrm{quotient}}}{T_{\mathrm{baseline}}}
\approx
\frac{m\cdot \bar s_{\mathrm{arch}} + (n-m)R}{\sum_i s_i}
\le 0.85
\quad\text{(empirical gate)}.
\]

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Live 3508 non-regress | hubs `weight_source` starts with `calibrated:` under default LOAD; `LOAD=0` → `fixed` | Live MCP `land`/`quest` |
| Land token ratio | ≤ 0.85× on high-μ cover (synthetic / \(\mu\!\ge\!3\)); monorepo reports measured ratio | `quotient.ratio`; synthetic unit |
| Archetype reuse | ≥ 0.25 on monorepo land hubs (\(n\ge 4\)) **and** synthetic | `quotient.reuse` |
| `context_loss` / `clamped` | false on happy path | Live + unit land |
| STREAM dialect | IntentOp vocabulary unchanged | Schema prefix / fixture assert |
| New MCP tools | 0 | Allowlist diff |
| Edge allowlist | unchanged; no `pack_context` | Frozen edge set |

---

## 5. Falsifiers

- Land hubs under default LOAD stamp `fixed` after 3508 redeploy (blocks E2 claim).
- Reuse gate fails on monorepo with \(n\ge 4\) after signature coarsening.
- Quotient path empties land@3600 (lean fallback must keep ≥1 hub).
- STREAM-302 marker vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- L5 auto-merge / E3–E∞ opened in this PR.

---

## 6. Stress-test

- **Breaks:** Bucket collisions merge distinct semantics → wrong roam focus if agents treat `aid` as iso proof. Mitigate: `aid` is PoC signature, not CACHE equality; surgery still needs `query_ast_node` + `node_id`.
- **Scales badly:** Greedy cover suboptimality vs OPT set-cover; very large \(m\) with \(\mu\approx 1\) gives no savings (ratio→1).
- **Dumb wins:** Known path → `query_ast_node` + `edit` beats world navigation; CI `policy=fast` + `LOAD=0` for D7/eval honesty.
- **CACHE hash stability:** Signature ignores names; CACHE \(H_{\mathrm{node}}\) still text-shape stable per CACHE-202 — do not equate `aid` with root hash.

---

## 7. Residual risks

1. **Bucket collision** — distinct hubs share op-set signature.
2. **Cover suboptimality** — greedy ≠ OPT under \(B\).
3. **CACHE hash stability** — agents must not treat `aid` as surgery address; use `H_node` + `node_id`.
4. **Floor lean fallback** — at \(B=3600\) quotient object may be omitted; KPI land ratio measured at default B / synthetic corpus.

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3509 (this)** | Signature buckets + land arch/inst + ADR/KPI | 3508 live calibrated | reuse≥0.25; ratio≤0.85 empirical | evidence JSON | tests + draft PR |
| 3510 | E5 clinic depth sandbox | 3509 merge+redeploy | precision@K≥0.7 | clinic evidence | sandbox main_untouched |
| 3511 | Adaptive τ+replay | 3510 | fatigue dynamics | soak | homeostasis gates |
| 3512 | E3 CRDT | 3507 Phase 0 | merge commutativity | isolation=0 leak | multi-client ask |
| 3513 | E6 sticky atlas | 3512+E4 | blast radius | fleet KPI | sticky host |
| 3514 | E∞ Cov soak | prior | Cov→1 under B | soak | honesty laws |
| **3515** | Guarded online plasticity | 3514 + product ask (approved 2026-08-08) | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5; plus Cov advertised without continuous \(B\)-bounded evidence.
