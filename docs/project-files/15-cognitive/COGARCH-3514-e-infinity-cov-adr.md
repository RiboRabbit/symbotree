# COGARCH-3514 | E∞ Cov Soak (working-set coverage under \(B\))

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3513 E6 sticky; COGARCH-3512 E3 CRDT; COGARCH-3511 adaptive τ+replay; COGARCH-3508/3509/3510 live non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed ladder; **3507 cross-tenant merge/sticky remain refused**; **3512 CRDT laws non-regress**; **3513 sticky honesty non-regress**  
**Out of scope:** **online plasticity weight updates (3515 — remains chartered)**; full CLOUD-1607 remote bit-identity (E4); new MCP tools; edge widen; STREAM-302 rewrite

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **E∞ Cov soak (3514) only**. 3515 stays **chartered**. Zero plasticity SGD.
2. **[Systems Architect]:** Cov honesty rides existing `land` / `roam` / `evolve` paths as an envelope — no second MCP tool, no new mode enum value.
3. **[Senior Developer]:** Reuse WorldState hub bank + homeostasis / sticky / CRDT paths; prefer evolve / sticky / merge over full re-land for multi-turn soak.
4. **[Algorithmic Master]:** Cov update \(\le O(n\log n)\) over hubs/loci per turn; space \(O(n)\) with caps; refuse full-corpus rescan / exponential history.
5. **[AI/ML]:** This is **coverage / retrieval completeness under budget**, not plasticity. \(\sigma\) weights are never updated online here (3515).
6. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — better measured coverage under the same `pack_context`.
7. **[Cognitive Neuroscientist]:** Working-set coverage under capacity is the borrowed property (attention as scarce resource / limited short-term store), not “brain-like omniscience.”
8. **Charter silent on numeric soak floors:** propose primary floor `cum_hub_cov ≥ 0.45` (WORLD-3302 hub_stream_cov floor reused), `clamped_rate=0`, `cross_tenant_leakage=0`, horizon \(T=8\) default PoC.

---

## 1. Problem

After E6 sticky (3513), fleet cognition still lacks an explicit **continuous Cov→1 under \(B\)** honesty law. Instantaneous `hub_stream_cov=1.0` on a small operable land does **not** prove asymptotic coverage under tight budgets or multi-turn exploration. Product sequence requires a **measurable Cov soak** before guarded online plasticity (3515).

---

## 2. Mechanism (named — no metaphor)

### 2.1 Borrowed engineering property

**[Cognitive Neuroscientist / Systems Architect]:** “Coverage → 1” is **not** omniscience. Borrowed property is **working-set coverage under capacity \(B\)**: as land→roam→travel→probe→evolve (and sticky/merge when applicable) proceeds over a declared corpus + horizon, retained loci’ measured Cov rises toward 1 *without* violating eviction≻clamp.

### 2.2 Formal Cov metrics

**[Applied Mathematician]:** Let \(C\) be the declared corpus of hub paths (candidate bank at first land, capped). Let \(S_t\) be the Evict\(_B\)-bounded retained hub set at turn \(t\), and \(W_t=\bigcup_{i\le t}S_i\). Primary:

\[
\mathrm{Cov}^{\mathrm{cum}}_{\mathrm{hub}}(t)=\frac{|W_t\cap C|}{|C|}.
\]

Secondaries (always exposed): instantaneous `hub_stream_cov`, `continent` coverage, homeostasis `coverage`.

**Bound / protocol (closed-form intractable under adversarial density):** Assume fixed \(B\), `policy=fast`, `LOAD=0` eval pin. If each turn admits \(\ge k\ge 1\) previously-unseen corpus hubs while uncovered remain, then

\[
\mathrm{Cov}^{\mathrm{cum}}(t)\ge\min\!\Bigl(1,\,\frac{tk}{|C|}\Bigr).
\]

PoC measures the trajectory under a constrained-\(B\) soak harness; **refuses claiming Cov=1 from a single cold land** when \(|C|\) exceeds what \(B\) retains in one turn.

### 2.3 Systems placement

**[Senior Developer]:** On every successful `land` / `roam` / `evolve`, record a soak turn into a per-`world_id` ledger and emit `e_infinity` honesty envelope + `coverage.cum_hub_cov`. No new MCP tool/mode.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Corpus bootstrap | \(O(n\log n)\) BTreeSet insert, capped |
| Seen-hub union | \(O(n\log n)\) per turn |
| Trajectory push | \(O(1)\) with cap 64 |
| Space | \(O(n)\) hubs ≤ 256 seen / ≤ 512 corpus |
| Full-corpus rescan / exponential history | **refused** |

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Primary Cov soak | \(\mathrm{Cov}^{\mathrm{cum}}_{\mathrm{hub}}\ge 0.45\) over operable soak; lift \(>0\) under constrained \(B\) | Rust + Python harness; land envelope |
| Instantaneous hub_stream_cov | ≥ 0.45 on operable land (non-regress) | Existing WORLD-3302 gates |
| Honesty | `clamped_rate=0`; `context_loss=false`; coverage fields exposed | Live + unit |
| Budget law | retained \(\le B\) each turn | Envelope `budget_ok` |
| Isolation | cross-tenant merge/sticky refuse; leakage \(=0\) | 3507 / 3512 / 3513 suites |
| Non-regress | 3508–3513 live smoke | Evidence JSON |
| STREAM dialect | unchanged | Schema / bench markers |
| New MCP tools | 0 | Allowlist / markers |
| Plasticity SGD | absent; 3515 `chartered` | Source scan + catalog |
| Catalog | 3514 `implemented`; 3515 `chartered` | `agents/tickets.yaml` |

---

## 5. Falsifiers

- Constrained soak final \(\mathrm{Cov}^{\mathrm{cum}} < 0.45\) or non-monotone without eviction excuse.
- Happy-path `clamped_rate>0` or retained \(> B\).
- Single cold land under tight \(B\) advertised as Cov=1 / omniscience.
- Live land under default LOAD stamps `fixed` (3508 regress).
- E2 / 3510 / 3511 / 3512 / 3513 envelopes regress.
- STREAM-302 IntentOp vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- Plasticity weight-update / SGD code lands; 3515 flipped off `chartered`.

---

## 6. Stress-test

- **Breaks:** Tiny corpora game Cov→1 in one turn; \(B\) starvation flattens trajectory; sticky/merge can inflate \(W_t\) without exploration.
- **Scales badly:** Unbounded trajectory / corpus without caps; full-corpus rescan each turn.
- **Dumb wins:** Cold land on a tiny atlas under large \(B\) already saturates Cov — soak tax unnecessary; prefer honesty-only envelope.
- **σ tint nondeterminism:** Eval pins `policy=fast` + `LOAD=0` (+ `ADAPTIVE_TAU=0` when fixed ladder required).

---

## 7. Residual risks

1. Cov metric gaming via tiny corpora.
2. \(B\) starvation flattening Cov.
3. Sticky/merge inflating Cov without true exploration.
4. σ-tint nondeterminism — pin `policy=fast` / `LOAD=0`.
5. Asymptotic Cov→1 is **charter language** — this PoC proves bounded soak lift + honesty laws, not infinite-horizon omniscience.

---

## 8. Guarded online plasticity (3515) — still chartered

**Product ask (binding):** remains approved but **chartered only**. Sequence: 3514→**3515**. Zero plasticity SGD in this PR.

---

## 9. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3514 (this)** | E∞ Cov soak ledger + ADR/KPI | 3513 | \(\mathrm{Cov}^{\mathrm{cum}}\uparrow\) under \(B\); \(O(n\log n)\) | evidence JSON | tests + draft PR |
| **3515** | Guarded online plasticity | 3514 + product ask | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5 and 3515 charter.
