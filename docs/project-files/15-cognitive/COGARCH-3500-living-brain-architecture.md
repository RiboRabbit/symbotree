# COGARCH-3500 | Cognitive Architect — Living-Brain Architecture for Symbotree

**Type:** Architecture design (Cognitive Architect council)  
**Status:** Proposed — design freeze candidate; does **not** open E2–E∞ or Phase 28+ by itself  
**Depends on:** WORLD-3300 E0 (shipped), WORLD-3400 E1 (implemented, promote fail-closed), CTXPACK-1801..1804, ENGINE-401  
**Invariants preserved:** C1–C8 (WORLD-3301); one `pack_context` tool; off `autonomy-edge`; eviction ≻ clamp

---

## 0. System context (restated) + assumptions

| Field | Value |
|-------|--------|
| **System** | **Symbotree** — neuro-symbolic AST engineering platform |
| **Core function** | Parse polyglot source → SQLite \(H_{\mathrm{node}}\) cache → thresholded symbol streams → attention-routed LLM intents → Z3 SMT admission → local AST surgery; MCP agents navigate a Living World Field via `pack_context` modes |
| **What “adaptive” means** | (a) allocate scarce reply budget \(B\) to high-value loci under load; (b) retain a session horizon \(S_t\) that evolves without full re-land; (c) improve contextual good/bad scoring \(\sigma(v\|C)\) from verified outcomes without per-request SGD; (d) degrade by narrowing attention rather than truncating mid-stream or crashing |
| **Current failure modes** | Equal-priority dumps when world session unused; mid-stream clamp if eviction skipped; fixed \(\mathbf{w}(C)\) (E1 weights default-off / gate fail-closed); session amnesia when \(H(S)\) not carried; hard `PlatformError` on unknown modes rather than soft policy fallback |
| **Constraints** | Default \(B=8000\) `approx_cl100k`; private-plane / `autonomy` only for `pack_context`; no `SYMBOTREE_ALLOW_TOOLS=all` on public edge; offline-only \(\mathbf{w}\) learning; existing Rust daemon + CACHE/STREAM/ENGINE/DECODER stack |

**Assumptions (missing details filled explicitly):**

1. The product target is the Living World + clinic organism already chartered in WORLD-3300/3400, not a greenfield chatbot “brain.”
2. “Living brain” here means **coupled** attention, working-memory budget, consolidation, predictive scoring, and homeostasis — not renamed modules.
3. E2–E∞ remain product-gated (WORLD-3300 ultimate epochs); this document sequences *what* those epochs must prove cognitively, not silent execution.
4. Baselines cited from CTXPACK-1802/2002 and WORLD-3302 KPI evidence unless marked illustrative.

---

## 1. Biological / AI model selection (The “Why”)

Four mechanisms. Each maps to a shipped or chartered Symbotree locus.

### 1.1 Limited working memory + selective attention

**[Cognitive Neuroscientist]:** Biological working memory is capacity-limited (~4±1 chunks; Cowan’s model). Prefrontal / parietal attention gates what enters that buffer; everything else is never fully processed. Attention is a scarce resource, not a metaphor for “importance flags.”

**Engineering property:** Under a hard token budget \(B\), prefer *which* loci to keep over *how much* of everything to dump. Prevents silent mid-stream amputation.

**Software formalization:**

\[
\max_{S\subseteq V}\;\sum_{v\in S} u(v)
\quad\text{s.t.}\quad
\sum_{v\in S} c_v \le B
\]

where \(u(v)\) is Approx-PPR / σ-biased value and \(c_v\) is stream cost. This is a 0-1 knapsack; land/roam use value-density greedy (fractional knapsack approximation).

**[Algorithmic Master]:** Exact 0-1 knapsack is pseudo-poly \(O(nB)\). Value-density sort + greedy is \(O(n\log n)\) and within factor \(\tfrac12\) of OPT for the fractional relaxation when items are indivisible and one item does not dominate \(B\) (classic greedy analysis). WORLD-3302’s `evict_until_fits` implements this eviction loop.

**[AI/ML Specialist]:** Approx personalized PageRank with teleport \(\alpha\) toward `focus` is the same family as transformer attention as a softmax over keys — here keys are graph nodes, values are packed hub streams, and the “query” is the agent’s current focus. Divergence: we do **not** backprop through PPR online; teleport mass is policy input.

**Maps to:** `pack_context` `land`/`roam`, `HorizonLocus.value`, ENGINE-401 `symbolic_attention`, `PagedKvCache` pin/evict.

---

### 1.2 Memory consolidation + synaptic pruning

**[Cognitive Neuroscientist]:** Hippocampal → neocortical consolidation promotes repeatedly recalled / high-salience traces into long-term storage; unused synapses are pruned (homeostatic synaptic scaling). Sleep-like offline replay is when systems reorganize without competing with online perception.

**Engineering property:** Decide what persists across turns (\(S_t\), \(H(S_t)\)) vs what is dropped; update structure from CACHE deltas only (`evolve`), never full re-parse of the world every turn.

**Software formalization:**

- **Promotion:** locus \(v\) stays in \(S_{t+1}\) if value density \(\rho(v)=u(v)/c_v\) ranks in the surviving set after eviction.
- **Decay:** unused loci lose mass when Approx-PPR restarts from new focus (no explicit exponential decay needed — mass redistributes). Optional explicit decay: \(u_{t+1}=(1-\lambda)u_t\) for non-focus nodes.
- **Offline consolidation:** E1 ridge/logistic fit of \(\hat{w}(C)\) from outcome rows — analogous to systems consolidation during “sleep” (batch job), never online in the sensory path (`pack_context`).

**[Algorithmic Master]:** Merkle \(H(S)\) update after evolve is \(O(|\Delta|\log |S|)\) with a standard Merkle tree vs \(O(|S|)\) naive rehash — within a \(\log\) factor of the information-theoretic need to certify structural identity of the retained set.

**Maps to:** `evolve` + CACHE-200 changed roots (C5); world registry; E1 offline trainer (`sigma_weight_train`); KV LRU outside focus.

---

### 1.3 Predictive processing + reward prediction error (RPE)

**[Cognitive Neuroscientist]:** The brain maintains top-down predictions; ascending prediction error drives updating (predictive coding). Midbrain dopamine encodes reward prediction error \(\delta = r - \mathbb{E}[r]\) (Schultz), not raw reward — enabling sample-efficient credit assignment.

**[AI/ML Specialist]:** Symbotree’s \(\sigma(v\|C)=\tanh(w^\top s(v))\) is a bounded utility predictor. Clinic/soak outcomes \(y\) generate signed labels; offline updates of \(w\) reduce calibration error. This is **batch supervised calibration**, not online TD learning inside the daemon — by design (WORLD-3401 D1), to avoid catastrophic feedback loops (\(\sigma\) biases travel → biased \(y\)).

**Engineering property:** Cheaply bias roam/travel/quest toward loci predicted helpful for context \(C\in\{\mathrm{explore},\mathrm{security},\mathrm{heal},\mathrm{latency}\}\) without full-detail processing of the whole repo.

**Software formalization:**

\[
\delta_i = y_i - \sigma_i,\qquad
\hat{w} = \arg\min_w \sum_i \ell(y_i,\tanh(w^\top s_i)) + \lambda\|w-w_0\|_2^2
\]

with \(\| \hat{w}-w_0 \|\) capped so \(\beta\)-bias remains eviction-safe (\(\beta=0.35\)).

**Claim (calibration):** If labels are i.i.d. from a fixed policy snapshot, ridge/logistic reduces expected Brier (or log-loss) on a held-out set vs fixed \(w_0\) when the linear feature model is correctly specified up to noise — standard M-estimator consistency. **Closed form for finite-sample lift is not claimed**; evaluation is held-out Cal(\(\sigma\)) per WORLD-3401.

**Maps to:** WORLD-3304 ontology σ; WORLD-3400–3406 calibration plane; quest tint; hunt policy.

---

### 1.4 Homeostasis / allostatic load (graceful fatigue)

**[Cognitive Neuroscientist]:** Organisms defend set-points (glucose, sleep pressure, attentional arousal). Under sustained load they do not “throw an exception” — they narrow goals, shed peripheral tasks, and raise thresholds (attentional tunneling under stress).

**Engineering property:** Soft targets before hard ceilings: VRAM soft working set → LRU; response budget → density eviction before `clamped:true`; capacity governors for CI/act. Overload response = **attention narrowing** (fewer hubs, higher threshold, hunt→fast), not process death.

**Software formalization:** Define load \(L_t = (\sum c_v)/B\). Policy ladder:

| \(L_t\) | Response |
|--------:|----------|
| \(\le 0.85\) | Normal land/roam |
| \(0.85 < L_t \le 1.0\) | Evict lowest \(\rho\); prefer `clamped=false` |
| \(> 1.0\) after eviction | Raise STREAM threshold; shrink hub \(K\); emit honesty (`coverage` drop) |
| Sustained \(L_t>1\) for \(k\) turns | Fatigue mode: refuse new continents; roam-only on \(S_t\) |

**[Systems Architect]:** Failure isolation: SMT stays on CPU pool asynchronous to GPU/attention path (ENGINE-401) so validation overload cannot starve the attention set-point loop.

**Maps to:** `evict_until_fits` / `evict_until_fits_with_bank`; `PagedKvCache` soft target; CIOPS capacity governor pattern; response budget clamp as last resort (honesty via `clamped`).

---

## 2. Architecture (The “How”) + §5 Optimization rigor

### 2.1 Component map

```text
                    ┌─────────────────────────────────────────┐
   Source / CACHE   │  SENSORY CORTEX analog                  │
   Tree-sitter →    │  parser + H_node + secret mask          │
   STREAM rank      │  thresholded symbol stream              │
                    └──────────────┬──────────────────────────┘
                                   ▼
                    ┌─────────────────────────────────────────┐
   land / roam      │  WORKING MEMORY + ATTENTION             │
   Approx-PPR       │  atlas A_t, horizon S_t, ∑c≤B           │
   symbolic_attn    │  ENGINE-401 hits + paged KV pins        │
                    └──────────────┬──────────────────────────┘
                                   ▼
                    ┌─────────────────────────────────────────┐
   σ / quest        │  PREDICTIVE / VALUATION                 │
   w(C)·s(v)        │  contextual utility; hunt/safe/fast π   │
                    └──────────────┬──────────────────────────┘
                                   ▼
                    ┌─────────────────────────────────────────┐
   travel / probe   │  ACTION SELECTION                       │
   A* / corridor    │  least-cost path; k-hop probe           │
                    └──────────────┬──────────────────────────┘
                                   ▼
                    ┌─────────────────────────────────────────┐
   intents → SMT →  │  MOTOR / EFFECTORS                      │
   decoder surgery  │  Excise|Inject|Replace on NodeHash      │
   clinic mutators  │  heal queue / closed-loop (sandbox)     │
                    └──────────────┬──────────────────────────┘
                                   ▼
                    ┌─────────────────────────────────────────┐
   evolve + E1 fit  │  CONSOLIDATION (offline / diff)         │
   H(S) ratchet     │  Merkle horizon; batch ŵ(C); prune S    │
                    └─────────────────────────────────────────┘
```

**World state (normative, WORLD-3301 D2):**

\[
W_t=\bigl(G_t,\mathcal{A}_t,\kappa,\Phi,\alpha,\sigma,\pi,u,S_t,H(S_t),\mathcal{K}_t\bigr)
\]

### 2.2 Data flow (system terms)

1. **Sensory input:** file paths / CACHE roots / focus loci enter `pack_context`.
2. **Working memory:** `land` builds \(\mathcal{A}_t\) under LAND\*/\(B\le 0.35\); `roam` refills \(S_t\) under residual \(B\).
3. **Long-term storage:** SQLite AST cache (structural memory); versioned `.symbotree/sigma-weights-vN.json` (procedural valuation); Merkle \(H(S)\) (episodic session identity).
4. **Action/output:** travel/probe streams; SurgeryIntents; clinic dry_run proposals — never raw syntax from the LLM (R6).

### 2.3 State & memory rules

| Store | Kept when | Decays / evicted when | Promoted when |
|-------|-----------|----------------------|---------------|
| Horizon \(S_t\) | High \(\rho=u/c\) under \(B\) | Lowest \(\rho\) first | Recalled via focus / high σ |
| KV pages | In attention focus | LRU outside focus / soft VRAM | Re-pin on hit |
| \(\sigma\) weights | Gated promote + ops flag | Rollback to \(w_0\) on Cal regress | Held-out Cal beats floor |
| CACHE \(H_{\mathrm{node}}\) | Parse identity | Invalidated on structural edit | Diff roots feed `evolve` |

### 2.4 Decision logic (attention allocation)

1. Compute scores \(u(v)\) = Approx-PPR mass × \((1+\beta\sigma(v\|C))\) under policy \(\pi\).
2. Sort by \(\rho(v)\); fill until \(B\); evict if over.
3. If still over: raise threshold / drop peripheral continents (fatigue ladder).
4. Emit honesty: `coverage`, `context_loss`, `clamped`, `weight_source`.

### 2.5 Optimization rigor (per major component)

| Component | Time / space | Optimality / tradeoff |
|-----------|--------------|------------------------|
| STREAM PageRank threshold | \(O(m+n)\) per rank pass; stream \(O(k)\) emit | Drops low-centrality mass; risk: `context_loss` if anchors lost — mitigated by anchor exemption (STREAM-303) |
| Land pyramid (\(\alpha=0.5623\), \(L=4\)) | \(O(C\cdot H\log H)\) hub select | Measured LAND\*/\(B=0.2457\) ≪ 0.35 floor (WORLD-3302) |
| Approx-PPR roam | Near-linear in touched edges with early stop | Approximation error vs exact PPR: standard \(\varepsilon\)-Approx-PPR; **closed-form regret vs OPT knapsack not claimed** — gate on KPI \(\eta\), coverage |
| Value-density eviction | \(O(n\log n)\) sort + linear rebuild | ≥½ OPT fractional when no single item \(>B\); bank path handles one expensive hub (CLOUD-1611) |
| Travel A* | \(O((|E|+|V|)\log\|V|)\) with consistent heuristic | Exact least-cost on meta-graph; mean Travel\* ≤120 tok floor |
| σ = tanh(\(w^\top s\)) | \(O(d)\) with \(d=10\) | Linear model bias vs nonlinear truth — accepted; Cal(\(\sigma\)) measures residual |
| E1 ridge/logistic | \(O(nd^2+d^3)\) offline | No online regret guarantee; held-out Cal is the contract |
| SMT gate (CPU pool) | Solver-dependent; budgeted deadline | Exactness traded for deadline — refuse (`GateVerdict`) rather than soft-admit |
| Paged KV | \(O(1)\) pin/touch amortized; eviction \(O(\#\text{pages})\) | Soft target before hard 24 GiB ceiling |

**[Out-of-the-Box Thinker]:** The constraint \(B\) is the feature. Brains do not get infinite cortex per percept; Symbotree’s product advantage is *forced* compression that also cuts TTFT and prompt cost. Removing \(B\) would regress both cognition and economics.

---

## 3. Stress test (The “Edge Cases”)

### 3.1 Sustained overload

**Designed behavior:** density eviction → coverage honesty → threshold raise → roam-only fatigue. Prefer `clamped:false` on happy path; `clamped:true` is an honesty failure signal, not a success mode.

**Falsification:** Under synthetic load \(L_t=1.5\) for 20 turns, if p95 reply still sets `clamped:true` while `coverage` stays 1.0 without eviction events, homeostasis is not implemented — only the clamp.

### 3.2 Where the biological metaphor breaks

| Brain | Code divergence |
|-------|-----------------|
| Continuous spike-time plasticity | Discrete batch weight updates; no STDP |
| Massive parallelism / analog noise | Deterministic AST hashes; noise is adversarial input, not neural |
| Embodiment / metabolic cost | Token/\(B\) and VRAM are *proxies*, not joules |
| Emotion / social valence | \(\sigma\) is task utility, not affect |
| True forgetting as interference | We *choose* eviction; catastrophic forgetting of neural nets is a failure mode we avoid by not online-SGD in the hot path |

Pretending STDP lives in `pack_context` would be bad engineering. E1’s offline fit is the honest consolidation analog.

### 3.3 Where a “dumb” logical approach wins

**[Senior Developer] + [Ultra-Realistic Creative] (illustrative, not a production claim):**

An agent that already knows the exact file path `crates/symbotree-daemon/src/world.rs` and only needs one function body should use `query_ast_node` + `pack_context` `edit` — not land→roam→travel→quest. Full Living World navigation would spend LAND\* tokens and Approx-PPR for zero decision gain.

Similarly, a byte-identical replay test wants deterministic comprehend of a fixed path list, not σ-biased hunt. **Predictive scoring adds variance; regression CI should pin policy=`fast` and fixed \(w_0\).**

---

## 4. Build roadmap — Path to the living brain

Phases align with shipped work where possible; later phases are **chartered proofs**, not silent opens of E2–E∞.

### Phase 0 — Stub / PoC (SHIPPED as CTXPACK + ENGINE-401)

**Mechanism slice:** Attention over modified/insecure symbols + budgeted stream.

**Mathematical claim:** For stream size \(k\) vs raw \(n\), expected prefill work satisfies \(\mathbb{E}[W_{\mathrm{stream}}]/\mathbb{E}[W_{\mathrm{raw}}] \approx k/n\) under linear TTFT model \(W=a\cdot\text{tokens}+b\).

**Derivation sketch:** CTXPACK TTFT model uses µs/token linearity (STREAM-304). With measured \(k/n \approx 25438/715115 \approx 0.0356\) (CTXPACK-2002), expected work ratio ≈ 3.6% of raw for the ranked body (prefix amortization separate).

**Metric / target:** Session reduction ≥ 0.49 on 12-turn envelope (1802 baseline); `context_loss=false`; `clamped_count=0` on 2002 corpus.

**Gate to Phase 1:** Those floors green in CI evidence JSON.

---

### Phase 1 — Working-memory world session (SHIPPED WORLD-3302)

**Claim:** Value-density eviction achieves \(\sum_{v\in S}c_v\le B\) with LAND\*/\(B\le 0.35\) and hub_stream_cov \(\ge 0.45\).

**Proof sketch:** Feasibility by construction of `evict_until_fits`. LAND\* bound is empirical knapsack under pyramid budgets; measured 0.2457 ≤ 0.35.

**Metric / target:** LAND\*/\(B\le 0.35\); hub_stream_cov ≥ 0.45; continent coverage = 1.0; schema prefix once per `world_id`.

**Gate:** WORLD-3302 KPI evidence JSON.

---

### Phase 2 — Goal-directed action (SHIPPED WORLD-3303)

**Claim:** Mean travel token cost \(T\) satisfies \(T\le 120\) and efficiency \(\eta=\text{dump_tokens}/T \ge 10\) on Cargo meta-graph paths.

**Derivation:** Hierarchical A\* on continent graph; dump cost ≈ dest continent stream. Measured η ≈ 24× in ADR citations.

**Metric / target:** mean Travel\* ≤ 120; η ≥ 10; probe never full dest dump.

**Gate:** 3303 evidence; enables quest-weighted policies.

---

### Phase 3 — Predictive valuation (SHIPPED WORLD-3304; E1 plane WORLD-3400–3406)

**Claim:** With fixed \(w(C)\), \(\sigma\in(-1,1)\) and bias factor \((1+\beta\sigma)\) with \(\beta=0.35\) preserves eviction≻clamp (no systematic budget violation vs unbiased roam).

**Proof sketch:** \(|\beta\sigma|<0.35\) ⇒ multiplicative weight in \((0.65,1.35)\). Eviction still enforces \(\sum c\le B\); bias only reorders \(\rho\). **Feasibility invariant holds regardless of \(w\)** as long as eviction runs after scoring.

**E1 learning claim:** Held-out Cal(\(\sigma\)) with \(\hat{w}\) ≥ floor vs \(w_0\) on non-fixture corpus (WORLD-3401 floors). Closed-form finite-sample guarantee: **not tractable** without strong convexity + sub-Gaussian noise assumptions; substitute: bootstrap CI on held-out Cal with explicit label i.i.d. assumption and fixed-policy snapshot (ADR risk table).

**Metric / target:** E1 `gate_pass:true` on matured corpus; `promote_ready` only then; runtime load still ops opt-in.

**Gate to Phase 4:** Non-fixture `gate_pass` **and** explicit product ask (do not open E5 from fixtures).

---

### Phase 4 — Diff consolidation organism (SHIPPED WORLD-3305/3306 MVP; deepen)

**Claim:** `evolve` patch size \(\|\Delta\|_c = o(\|S\|_c)\) when CACHE changed-root fraction \(f\ll 1\); specifically \(\mathbb{E}[\|\Delta\|_c] \le f\cdot\|G\|_c + O(\log|S|)\) Merkle overhead.

**Assumptions:** Changes localize to subtree roots (C5); Merkle update logarithmic.

**Metric / target:** Session reduction vs raw (12-turn) ≥ **0.55** (beat 0.4931); break-even turn ≤ **3** (beat 4); `clamped_count=0`.

**Gate:** WORLD-3305 KPI ratchet evidence; clinic remains sandbox (C7).

---

### Phase 5 — Homeostatic overload controller (COMPLETE — COGARCH-3501)

**Status:** Implemented — `HomeostasisState` on world session; \(L_t\) / fatigue ladder / soak evidence green (`COGARCH-3501-overload-soak-evidence.json`).

**Claim:** Under Poisson arrivals of roam focus with mean cost rate \(\lambda \bar{c}\), if \(\lambda \bar{c} > B\) per turn, a shedding policy that drops lowest-\(\rho\) until fit yields expected overflow \(0\) and expected coverage

\[
\mathbb{E}[\mathrm{Cov}] \ge 1 - \frac{(\lambda\bar{c}-B)_+}{\lambda\bar{c}}
\]

under uniform item costs (fluid approximation). **Exact stochastic knapsack expectation:** not closed-form; simulate with \(N\ge 10^4\) turns, report 95% CI.

**Metric / target:** At offered load 1.5×\(B\), `clamped_rate ≤ 0.01`; coverage drop monotone in load; p95 latency of pack reply ≤ baseline×1.2 (shedding must not thrash).

**Gate:** Overload soak evidence JSON; required before calling homeostasis “done.”

---

### Phase 6 — Calibrated attending clinic (E5 — PRODUCT GATED)

**Depends on:** Phase 3 promote + explicit E5 ask.

**Claim:** Auto-Dx→Rx proposals improve heal precision@K vs fixed-\(\sigma\) baseline by Δ ≥ ADR floor, without L5 auto-merge.

**Metric / target:** Precision@K, false-promote rate = 0 to main; human merge required.

**Falsification:** Any merge to `main` without OVERSEER ⇒ phase failed regardless of Cal.

---

### Phase 7 — Shared / fleet cognition (E3+E4+E6 — PRODUCT GATED)

**Claim:** Multi-agent fork/merge of \(H(S)\) preserves budget law per agent and prevents cross-tenant weight merge.

**Metric / target:** Zero cross-tenant leakage in adversarial suite; Cov→1 under \(\|S\|_c\le B\) as asymptotic charter (E∞), measured as rolling Cov with honesty intact.

**WORLD-3608 PoA slice (2026-08-09):** Fleet KPI gate `gate_pass=true` under
`fleet_posture=single_host_proven` (unlock `human_unlock_3523_multi_host_soak`
absent). Multi-host / full E4 two-host soak remains **deferred** — do not read
single-host arrival as E4/E6 multi-host proven. See
`docs/project-files/14-world/WORLD-3608-fleet-kpi-gate-evidence.json`.

**LIVE-0004 hygiene (2026-08-09):** Structured refuse channel for land
budget floor / roam directory focus / blank `world_id` shipped as library
on existing `pack_context` (PR #233 → tip `55e5c34…`). Status:
`structured_refuse_live_proven_post_redeploy`. No new tool/mode.
See `docs/project-files/14-world/LIVE-0004-structured-refuse-evidence.json`.

**LIVE-0005 hygiene (2026-08-09):** Empty/whitespace `query_ast_node` name →
`ok=false` `refuse_code=query_name_blank`; named zero-match → `ok=true`
`not_found=true`; path-only `selector_absent` non-regress. Status:
`live_proven_post_redeploy` (PR #235 → tip `bc9c106…`). No new tool/mode.
See `docs/project-files/14-world/LIVE-0005-query-ast-empty-name-evidence.json`.

---

### Final Phase — Proof of Arrival (“living, breathing brain”)

Symbotree may be called a **living-brain-equivalent architecture** only when **all** of the following hold on a declared corpus + soak (not by naming modules):

| # | Concrete evidence | Target | Falsification |
|---|-------------------|--------|---------------|
| A | **Adaptive attention** — same quest corpus, post-E1 weights vs \(w_0\) | Held-out Cal(\(\sigma\)) ≥ ADR floor; travel η ≥ 10 retained | Cal regress vs \(w_0\) or η < 10 |
| B | **Working-memory discipline** — 12-turn world session | Reduction ≥ 0.55; BE ≤ 3; `clamped_count=0`; `context_loss=false` | Any clamp or context_loss on happy-path suite |
| C | **Graceful degradation** — 1.5× overload soak | `clamped_rate≤0.01`; coverage ↓ as load ↑; no daemon crash | Crash, hang, or clamp-without-eviction dominant |
| D | **Consolidation** — evolve after localized edits | Patch tokens / full re-land ≤ 0.25 at \(f\le 0.05\) changed roots; \(H(S)\) ratchets | Full re-land required for routine edits |
| E | **Coupling** — one organism loop | Documented LAND→ROAM→TRAVEL→PROBE→(clinic)→EVOLVE with single \(W_t\) and shared \(B\) | Parallel “brain-themed” tools or edge pack_context |
| F | **Honesty** | Every reply exposes coverage / σ axes / weight_source / clamped | Missing honesty fields on world modes |

**Non-claim:** Biological consciousness, emotions, or open-ended AGI. Arrival means *engineered cognitive mechanisms with measured contracts*, co-functioning under \(W_t\).

---

## 5. Voice note on speculation vs design

- **Design decisions (normative):** \(W_t\), C1–C8, eviction≻clamp, offline E1, one tool, fatigue ladder completion in Phase 5.
- **Empirical citations:** CTXPACK-1802/2002, WORLD-3302 LAND\* measurements, ADR KPI floors.
- **Speculative / illustrative:** Cowan “4±1” as motivation only (our \(B\) is token-notional, not chunks); dopamine RPE analogy for batch \(\delta=y-\sigma\) — useful pedagogy, not a claim that the daemon implements phasic DA.
- **Simulation substitutes:** Overload Cov expectation; E1 finite-sample Cal lift — stated where closed form fails.

---

## 6. Immediate next engineering slice (Master Roadmapper)

Without silent opens — **explicit product ask recorded 2026-08-08** unlocks E5 + default-on + fleet Phase 0:

1. ~~**Complete Phase 5**~~ — done (COGARCH-3501; soak `pass: true`, `clamped_rate=0`).
2. ~~**Mature E1 promote**~~ — evidence green (WORLD-3406: `gate_pass: true`, `promote_ready: true`, `fixture_heavy: false`).
3. ~~**Wire Proof-of-Arrival checklist**~~ — done as **COGARCH-3502** (`arrival: true`).
4. ~~**Ops opt-in calibrated σ load gate**~~ — done as **COGARCH-3503**.
5. ~~**Opt-in calibrated-load session evidence**~~ — done as **COGARCH-3504**.
6. ~~**Default-on σ load (product authorized)**~~ — done as **COGARCH-3505** (`load_enabled_default: true`; explicit `LOAD=0` for ADR D7 eval).
7. ~~**E5 attending clinic (sandbox)**~~ — done as **COGARCH-3506** (`sandbox_human_merge`; `false_promote_to_main=0`; L5 auto-merge still false).
8. ~~**Fleet cognition Phase 0**~~ — done as **COGARCH-3507** (tenant isolation; E2–E∞ charter opened; full E2/E3/E4/E6/E∞ implementations remain follow-ons).
9. ~~**Deploy honesty / calibrated σ live**~~ — done as **COGARCH-3508** (committed maturity+fixture, walk-up search roots, embedded prior, refresh sync, CI `LOAD=0`; live non-fixed after plane refresh/rebuild).

**Still deferred (chartered follow-ons, not silent):** ~~full E2 quotient atlas (**COGARCH-3509**)~~ shipped as PoC; ~~E5 clinic depth (**COGARCH-3510**)~~ shipped as sandbox depth (Precision@K credit assignment; `main_untouched`); ~~adaptive \(\tau\)+replay (**COGARCH-3511**)~~ shipped (closed-form τ schedule + offline/session replay on evolve; `SYMBOTREE_ADAPTIVE_TAU=0` fixed pin); ~~E3 CRDT (**COGARCH-3512**)~~ shipped (same-tenant G-Set×LWW session merge; cross-tenant refuse; `mode=merge` inside `pack_context`); ~~E4 CLOUD-1607/1609 FS stitch (**COGARCH-3520**)~~ shipped as session FS-RPC plastic stitch PoC (PathResolver get/put; `e4_fs_stitch` honesty; ops second-host redeploy residual); ~~E6 sticky multi-host (**COGARCH-3513**)~~ shipped as single-host sticky PoC (host-affinity pin + continent blast-radius; E4-absent stub); ~~E∞ continuous Cov→1 (**COGARCH-3514**)~~ shipped as Cov soak PoC (cumulative working-set hub coverage under \(B\); land/roam/evolve `e_infinity` honesty); ~~guarded online plasticity (**COGARCH-3515**)~~ shipped as guarded offline-prior SGD + box clip + Cal(\(σ\)) gate (land/roam/evolve `plasticity` honesty; `LOAD=0` / `SYMBOTREE_PLASTICITY=0` fail-closed; session overlay; no edge mutators); ~~plastic overlay → ontology tint (**COGARCH-3516**)~~ shipped (gated inference tint of σ ranks from session overlay; `tint_applied` honesty; fail-closed under CI pins); ~~durable plastic artifact (**COGARCH-3517**)~~ shipped (hash-audited separate `sigma-weights-plastic-v1.json`; `promote_ready=false` until human authorize; never silent maturity overwrite); ~~E4-gated multi-host plastic sync (**COGARCH-3518**)~~ shipped (same-tenant shared_fs / LWW of plastic adapter under `fs_identity`; refuse cross-tenant; never maturity overwrite); ~~remote plane_split plastic RPC / E4 bit-identity (**COGARCH-3519**)~~ shipped (hash-audited peer-path / FS-RPC stand-in under `SYNC_RPC`; `plane_split_rpc` bit-identical or LWW; refuse without peer/RPC pin; never maturity overwrite); ~~live CLOUD-1609 session FS-RPC plastic stitch / E4 `e4_fs_stitch` honesty (**COGARCH-3520**)~~ shipped (PathResolver get/put under `WORKSPACE_SESSION`+`SYNC_RPC`; `sync_transport=session_fs_rpc`; sticky `e4_fs_stitch=session_fs_rpc_proven` only after hash proof; never maturity overwrite; ops second-host redeploy residual); ~~element-wise float CRDT plastic merge (**COGARCH-3521**)~~ shipped (same-tenant per-coordinate LWW-Register join + box clip under `SYMBOTREE_PLASTIC_CRDT`; `sync_mode=crdt_ew`; never maturity overwrite; CRDT pin off keeps whole-artifact LWW); ~~offline maturity retrain / new calibrated pin (**COGARCH-3522**)~~ shipped (hash-rotated `57319b31…` / sha256 `5e29a6ec…`; prior `ee35f1f…` archived; plastic prior_hash migrate-or-refuse; `retrain_ticket` honesty; never silent); ~~live MCP soak heal/optimize (**COGARCH-3524**)~~ shipped (LIVE-0001 full-file AST `read_full` vs 32KB RPC budget; blank `world_id` refuse; absent `list_promote_status` structured honesty; edge byte-stable; maturity unchanged); ~~agent tool-use standard (**COGARCH-3525**)~~ shipped (naming/calling/optimal-path playbooks; `selector_absent` honesty on bare `query_ast_node`; MCP schema docs for land floor / file focus / R3 path; `agent_tool_paths` \(J=\alpha T+\beta S+\gamma E\) harness; `mcp_tools_new=0`; maturity unchanged); **World↔Repo Multi-Agent Field (**WORLD-3600** / Phase 46)** — **WORLD-3601..3608** shipped under stated honesty: WorldCommit↔`git_sha`, repo↔world sync, leases, orchestrator, 3607 unlock-absent multi-host honesty, **3608 fleet KPI `gate_pass=true` with `fleet_posture=single_host_proven`** (unlock still absent; multi-host / full E4 deferred; fixture-only cannot pass; L5 forbidden). **Ultimate Agent Fluency (**AGENT-3700** / Phase 47)** — **AGENT-3701..3714** shipped; **AGENT-3714** end-state PoA `gate_pass=true` closes `next_open(47)` on non-fixture F1–F14 cite-and-verify (F10/multi-host/MCP `quarantine_unlock_absent`; plane tip lag residual; **not** a “complete living brain” or omniscience claim). Residual: true multi-host soak (**COGARCH-3523** / WORLD-3607 unlock + two-host; AGENT-3712 plane residual); L5 auto-merge to `main` (unlock-gated AGENT-3710); LIVE-0004..0010.

Hard dependency: Phase 5 soak **before** advertising homeostasis; E1 promote **before** E5 clinic; PoA aggregator **before** branding “living brain arrival”; opt-in session evidence **before** default-on; sandbox `main_untouched` **before** any clinic apply path; **deploy honesty (3508) before E2**; **E2 PoC (3509) before E5 clinic depth (3510)**; **3510→3511→3512→3513→3514→3515→3516→3517→3518→3519→3520→3521→3522→3525; WORLD-3601→3608 (world↔repo multi-agent; 3607 multi-host unlock; L5 residual)**.

---

## 7. References (in-repo)

- `docs/project-files/14-world/WORLD-3301-living-world-architecture-adr.md`
- `docs/project-files/14-world/WORLD-3300-ultimate-epochs.md`
- `docs/project-files/14-world/WORLD-3400-e1-calibrated-intuition.md`
- `docs/project-files/14-world/WORLD-3401-e1-calibration-adr.md`
- `docs/architecture/CONTEXT.md`
- `crates/symbotree-daemon/src/world.rs` — horizon, Approx-PPR, eviction
- `crates/symbotree-engine/src/attention.rs` — symbolic attention
- `crates/symbotree-engine/src/kv_cache.rs` — paged working set
