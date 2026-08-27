# UNIFY-2400 | Unified Residual Push with Control Barriers (URP-CBF)

**Type:** Epic (Phase 0 kernel + Phase 1 roam adapter + Phase 2 homeostasis ladder + Phase 3 IB \(\theta^\star=80\) + Phase 4 FORA/QP gate + Phase N ResidualState unification shipped)
**Status:** Phase N implemented (ingest \(\pi_{\mathrm{PR}}\); `pagerank` unwired; eval-only STREAM-304 L1). STREAM-302 `pagerank` is still unused as a residual caller.
**Depends on:** STREAM-302 (dense PageRank freeze), WORLD-3302/3303/3304, COGARCH homeostasis, ENGINE-402 SMT
**Out of scope:** new MCP tool, public `autonomy-edge` allowlist, `SYMBOTREE_ALLOW_TOOLS=all`, CTXPACK-2300 retained-set freeze

---

## Assumptions

1. The live pipeline already has many *correct* custom solvers. The defect is that they do not share a state, an error certificate, or a safety law.
2. AST graphs in this repo are small (\(n \lesssim 10^4\) nodes per file). Sublinear PPR is a roam/local win, not a STREAM-304 global-rank win.
3. SMT remainders NP-hard; this kernel treats `GateVerdict` as a **hard** discrete barrier, not a relaxed QP slack.
4. Literature claims below are used as *mechanisms with named properties*, not as flavor.

---

## 1. What is already custom in Symbotree

Trace: [Systems Architect] + [Algorithmic Master]. Measured from `pack_context` land/roam/comprehend and an edit-pack of `pagerank`.

| Solver | Location | Problem it currently solves | Complexity (as implemented) | Bound / honesty |
|--------|----------|-----------------------------|-----------------------------|-----------------|
| Dense pull PageRank | `crates/symbotree-stream/src/rank.rs` `pagerank` | STREAM-302 symbol ranking | \(O(I m)\) time, \(O(n+m)\) CSR inbound; \(I\sim 38{-}55\) on STREAM-304 | Freeze: retained-set equality vs HashMap baseline; damping \(d=0.85\) |
| Percentile cutoff + EX05 CF keep | `rank_symbol_stream_with_asg` | Token budget vs context_loss | \(O(n\log n)\) sort + linear retain | CTXPACK-2003 floor; anchors bypass percentile |
| Semantic anchors | `crates/symbotree-stream/src/anchor.rs` | Never-drop risk/alloc/cross-lang | \(O(n)\) name scan | STREAM-303: anchors survive 99th percentile |
| Approx-PPR roam | WORLD-3302 `pack_context` mode=`roam` | Horizon patch under residual budget \(B\) | Residual forward-push, \(\alpha=0.15\), \(O(\#\text{edges examined})\) | `teleport_alpha` + `guidance.residual` (`nodes_touched`, \(\|r\|_1\), source hub) |
| Docs PPR neighborhood | `crates/symbotree-decoder/src/symbodoc/pack.rs` `approx_ppr_neighborhood` | MUST-in-\(C_q\) vs lexical | Residual `ppr` on claim graph | MUST occupies reserved slots before score fill |
| Dijkstra travel | `crates/symbotree-daemon/src/world.rs` `dijkstra_path` | Least-cost continent path | \(O(m + n\log n)\) | Policies `fast\|safe\|hunt` |
| \(\sigma(v\mid C)\) tint | `crates/symbotree-daemon/src/ontology.rs` | Explore/security/heal/latency ranking | \(O(d)\) dot product, \(d=10\) frozen | Cal hash pin; fail-closed on dim mismatch |
| Homeostasis ladder | `crates/symbotree-daemon/src/homeostasis.rs` | Load \(L_t\), threshold fatigue, hub cap | \(O(n\log n)\) hub sort + \(O(1)\) turn | Adaptive \(\tau\), replay buffer; `threshold_delta=5` |
| Evict_B by density | `world.rs` `evict_until_fits` | Working-set under token budget \(B\) | Binary search when monotone, else linear | `h_budget` analogue, not named as CBF |
| SMT gate + BMC localize | `crates/symbotree-engine/src/smt/` | Surgery admission | BMC on modified-hash neighborhood; 50 ms default budget | Cascading fallback **never** admits decoder |
| Quant risk axiom | `crates/symbotree-quant/src/risk_gate.rs` | `risk_check` before `order_execute` | AST walk + SMT | ENGINE-402 axiom EX01 |
| Mission \(J=T+50S+200E\) | Fluency compiler | Playbook selection | \(O(\|P\|), \|P\|\le 32\) | Frozen cost model |
| Online plasticity | COGARCH-3515 envelope | Clip-bounded \(\eta=0.01,\lambda=0.1\) overlay | \(O(d)\), \(d=40\) | Cal gate; never silent maturity overwrite |
| CRDT LWW / element-wise float | COGARCH-3521 | Multi-host plastic merge | \(O(d)\) | Clip box \(\varepsilon=0.25\) |

These are one-problem solvers that *happen* to share a graph. They do not share a residual, a Lyapunov function, or a barrier.

---

## 2. Literature brought in (mechanism, not metaphor)

| Paper / method | Mechanism named | Engineering property borrowed |
|----------------|-----------------|-------------------------------|
| PageRank-Nibble (Andersen, Chung, Lang 2006); FORA / SpeedPPR; Wei–Wen–Yang ICDT 2024; Yang et al. 2025 near-optimality | Forward push + residual \(( \pi, r )\); \(\|\hat\pi-\pi\|_1\le\|r\|_1\) | Local PPR without a full-graph power iteration; explicit error certificate |
| StackIndex (ACM TODS 2025) | One index, many damping factors via loop-erased walks | Future: vary \(\alpha\) per roam policy without rebuild. **Not in Phase 0.** |
| Information bottleneck (Tishby–Pereira–Bialek 2000) | Minimize \(I(X;\tilde X)\) s.t. \(I(\tilde X;Y)\ge I_0\) | Percentile cutoff is a hard-threshold IB; \(Y=\) anchors + high-\(\pi\) symbols |
| Control barrier + CLF QP (Ames et al., TAC 2017; ECC 2019 tutorial) | Forward invariance of \(\{h\ge 0\}\); QP mediates CLF vs CBF | Homeostasis + SMT + budget as *named* barriers with a discrete projection |
| CEGIS Lyapunov nets + SMT (De Bauche et al., NeSy 2025, PMLR 288) | Learner proposes \(V\), SMT verifies \(\dot V\le 0\) | Future: learn a load Lyapunov; Phase 0 uses the analytic \(V(r)=\|r\|_1\) |
| Neuro-symbolic planning + Z3 (NSPA 2025) | HTN + SMT unsat core prunes search | Already the ENGINE-402 pattern; kernel treats unsat as hard CBF |

S-AI “hormonal homeostasis” preprints (Zenodo 2025) are **not** used. They lack an implementable residual/barrier correspondence to this codebase; invoking them would be flavor.

---

## 3. The unifying object

Trace: [Applied Mathematician] + [Out-of-the-Box Thinker].

**Constraint-as-feature:** the residual \(r\) *is* the working set. Ranking, roam, eviction, soak, and load control are queries against one pair \((\pi, r)\) under a teleport \(t\) and a discrete control \(u\).

Teleport instantiations (same operator `rank_from_teleport`):

| Problem | Teleport \(t\) | Query on \((\pi, r)\) |
|---------|----------------|------------------------|
| STREAM-style global rank | \(t_i=1/n\) | descending \(\pi\) |
| WORLD roam / docs neighborhood | \(t=\delta_s\) (or query sources) | top-\(k\) of \(\pi\) |
| \(\sigma\) tint (ontology) | \(t_i\propto\max(\sigma_i,0)\) | descending \(\pi\) |
| Budget eviction | any of the above | ascending \(\pi\), drop until \(\sum c\le B\) |
| Soak / unseen hubs | uniform on unseen support | residual mass on unseen = next soak set |
| Error certificate | — | \(\|r\|_1\) |

### 3.1 Forward push (ACL)

Absorb probability \(\alpha=0.15\) (WORLD `teleport_alpha`; STREAM \(d=1-\alpha=0.85\)).

\[
\pi_u \leftarrow \pi_u + \alpha r_u,\qquad
r_v \leftarrow r_v + \frac{(1-\alpha)r_u}{\deg(u)}\ (v\in N(u)),\qquad
r_u \leftarrow 0.
\]

Dangling \(u\): \((1-\alpha)r_u\) is re-injected along \(t\) (Google matrix), matching STREAM-302 dangling share.

### 3.2 Lyapunov (CLF)

\[
V(r)=\|r\|_1=\sum_i r_i \ge 0.
\]

Each push at \(u\) gives \(\Delta V=-\alpha r_u\le 0\), with equality iff \(r_u=0\). Mass \(\|\pi\|_1+\|r\|_1\) is conserved in \(\mathbb{R}\).

**Proof sketch.** Residual leaving \(u\) is \(r_u\). Fraction \(\alpha\) is moved to \(\pi_u\) (removed from \(V\)). Fraction \(1-\alpha\) is added to neighbors or to \(t\) (stays in \(V\)). Sum of those pieces is \(r_u\). \(\square\)

### 3.3 Error certificate

Let \(\pi^\star\) be the exact PPR (power-iteration limit). After any prefix of pushes,

\[
\|\pi^\star-\hat\pi\|_1 \le \|r\|_1.
\]

**Proof sketch.** The linear system is \(\pi=\alpha t+(1-\alpha)P^\top\pi\). Forward push is a Gauss–Southwell splitting: \(\hat\pi\) accounts for absorbed mass; \(r\) is the still-unabsorbed walk mass. Every continuation of those walks contributes at most \(\|r\|_1\) in L1 to \(\pi^\star\). \(\square\)

This is tighter and cheaper than “iterate until successive L1 delta \(<\varepsilon\)” (STREAM-302's stopping rule), because it is a bound on the **true** error, not on iterate-to-iterate change.

### 3.4 Discrete CLF–CBF controller (`unify_turn`)

Ames QP in continuous time:

\[
\min_u \|u-u_{\mathrm{des}}\|^2
\quad\text{s.t.}\quad
\dot V+\gamma V\le 0,\quad
\dot h_i+\alpha(h_i)\ge 0.
\]

On this discrete graph the admissible \(u\) is a fatigue mode, not a real vector. Closed-form projection, \(O(1)\):

| Barrier | \(h\) | Control if \(h<0\) |
|---------|-------|--------------------|
| SMT (hard) | \(\mathbf{1}[G=\mathrm{Allow}]\) | `refuse_decoder`; **no slack** |
| Budget | \(B-\mathrm{cost}(K)\) | `threshold_delta=+5` (`threshold_up`) |
| Load ladder | \(\tau_L-L_t\) | shedding at \(1.5\tau\), roam-only at \(2\tau\) |
| Coverage | \(\mathrm{Cov}_t-\mathrm{Cov}_{t-1}\) | `soak_unseen` only when also \(L\le\tau\) (do not soak under overload) |

**Why not a real QP in Phase 0.** [Senior Developer]: a 4-constraint QP per MCP turn adds a solver dependency and a new failure mode at 3am, for a control that homeostasis already implements as a ladder. The kernel *names* the barriers and matches the existing ladder so later phases can swap in a QP without changing callers.

### 3.5 Information bottleneck (stream cutoff)

Percentile cutoff is the IB with a deterministic encoder \(\tilde X=\mathbf{1}[\pi\ge\theta]\). Anchors force \(Y\)-bits through. Phase 0 does not retune \(\theta\) from mutual information (that needs a labeled \(Y\)); it exposes \(\pi\) so a later IB estimator can pick \(\theta\) against measured `context_loss`.

---

## 4. Metrics (not adjectives)

| Claim | Target | How measured |
|-------|--------|----------------|
| Lyapunov decrease | \(\Delta V\le -\alpha r_u + 10^{-12}\) per push | unit test `lyapunov_decreases_and_mass_is_conserved` |
| Mass conservation | \(\lvert(\|\pi\|_1+\|r\|_1)-1\rvert < 10^{-9}\) | same + `l1_error_bounded_by_residual_mass` |
| Error certificate | \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1 \le \|r\|_1 + 10^{-9}\) and \(<10^{-6}\) after tight push | vs `power_iteration` on barbell \(n=12\) |
| Locality | disconnected 8+8 cliques: PPR from A touches **exactly 8** nodes; B stays 0 | `local_ppr_does_not_cross_disconnected_component` |
| Budget CBF | \(\mathrm{cost}(K)\le B\) when must-set fits | `budget_cbf_never_exceeds_b_when_must_fits` |
| Multi-query consistency | eviction order = reverse(rank order); keep cost \(\le B\) | `one_state_answers_rank_evict_roam_and_keep` |
| SMT hard CBF | `smt_allow=false` ⇒ `refuse_decoder=true` even if \(L=0.2\) | `unify_turn_smt_is_hard_cbf` |
| Homeostasis ladder | Fast / +5 ThresholdUp / Shedding / RoamOnly at \(L/\tau\in\{0.5,1.2,1.6,2.1\}\) | `unify_turn_climbs_homeostasis_ladder` |

Wall-clock vs STREAM-302 **is not a Phase 0 claim**. On global rank, dense pull PR is expected to win (sequential inbound CSR, no queue). Residual push is claimed faster only on **local** teleport, measured as `nodes_touched` (not ns).

---

## 5. Complexity vs known bounds

| Algorithm | This kernel | Known bound | Gap |
|-----------|-------------|-------------|-----|
| Local PPR (absolute error \(\varepsilon\)) | Queue push, \(O(\#\text{edges examined})\) | ACL \(O(1/(\alpha\varepsilon))\); Wei et al. 2024 \(\tilde O(\sqrt m/\varepsilon)\) directed SSPPR-A | Phase 0 does not implement FORA Monte-Carlo hybrid or the \(\sqrt m\) algorithm. Gap is polynomial on large graphs; **irrelevant on per-file ASTs**. |
| Global PageRank | Same push with uniform \(t\) | Power iteration \(O(I m)\), \(I\sim 1/\lvert\log d\rvert\) | STREAM-302 dense PR is the right solver here; kernel is a *certificate + local* tool |
| Keep-set under budget | Sort \(O(n\log n)\) | Optimal 0-1 knapsack is NP-hard; greedy by \(\pi\) is exact for unit costs, 1/2-approx for general costs (knapsack greedy) | Costs in pack-path are token counts (nearly uniform per symbol). Greedy is exact when \(c_i\equiv 1\). |
| `unify_turn` | \(O(1)\) | Ames QP is \(O(1)\) for 4 constraints too | Ladder is a feasible point of the QP, not necessarily the minimizer of \(\|u-u_{\mathrm{des}}\|^2\) |

---

## 6. Roadmap

### Phase 0 — kernel (this PR)

- **Build:** `crates/symbotree-core/src/residual.rs` + tests. Wire `pub mod residual`.
- **Depends on:** nothing in daemon/stream. No MCP change.
- **Math:** Lyapunov + mass + L1 certificate (above).
- **Metric:** all tests in §4 green; `cargo test -p symbotree-core residual`.
- **Gate:** tests pass; STREAM-302 benches unchanged (module is unused by rank.rs).

### Phase 1 — roam adapter (this follow-up)

- **Build:** WORLD-3302 roam calls `ppr` on the continent hub graph instead of a scalar mix. Docs `approx_ppr_neighborhood` shares `ResidualGraph::from_edges` + `ppr`.
- **Depends on:** Phase 0; WORLD hubs as `ResidualGraph` (intra-continent edges only).
- **Math:** locality on disconnected continents (adapter tests + kernel tests).
- **Metric:** roam `nodes_touched` / `graph_n` \(\le 0.5\) on a two-continent 8+8 fixture; bit-stable hub ids vs current roam on `samples/hello`.
- **Gate:** no change to STREAM-304 retained sets (adapter is roam/docs, not `pagerank`).
- **Note:** `docs/project-files/18-unify/UNIFY-2400-phase1-roam-adapter.md`

### Phase 2 — homeostasis reads \(V(r)\) (implemented)

- **Build:** `HomeostasisState.on_turn` reads `residual_energy` from the last roam push. `unify_turn` is the single mode selector.
- **Depends on:** Phase 1 so a residual exists per roam turn.
- **Math:** discrete CBF projection with streak/hysteresis mapped into `UnifyInputs.load`; \(K_\star=3\) still required for RoamOnly.
- **Metric:** existing homeostasis unit tests stay green; `unify_turn` reason strings appear in pack honesty JSON.
- **Gate:** no change to `threshold_delta=5` semantics; SMT refuse still bypasses the ladder.
- **Note:** `docs/project-files/18-unify/UNIFY-2400-phase2-homeostasis-ladder.md`

### Phase 3 — IB threshold (implemented; negative result \(\theta^\star=80\))

- **Build:** pick percentile \(\theta\) to minimize stream tokens s.t. `context_loss=false` on STREAM-304.
- **Depends on:** Phase 0 \(\pi\); STREAM-304 fixtures.
- **Math:** IB with deterministic encoder; no closed form — grid-search \(\theta\in\{60,70,80,90,95\}\) (already the ops knobs).
- **Metric:** mean `stream_tokens` down vs default 80 with `context_loss=false` on all STREAM-304 rows; retained-set Jaccard vs freeze oracle \(\ge 0.99\).
- **Gate:** freeze fail ⇒ revert to percentile 80. Do not ship a \(\theta\) that flips anchors.
- **Measured:** only \(\theta=80\) is feasible (60/70/90/95 all fail Jaccard \(\ge 0.99\); 90 is cheaper on tokens but \(J\in[0.58,0.67]\)). Default stays 80. Note: `docs/project-files/18-unify/UNIFY-2400-phase3-ib-threshold.md`.

### Phase 4 — FORA / QP gate (implemented; negative result)

- **Build:** measure WORLD atlas \(n,m\) on `samples/hello` and `samples/benchmark` land+roam. FORA / QP **only if** gates pass.
- **Measured:** production \(n=14\ll 10^5\), directed clique \(m=2\); two-continent fixture \(n=16\), \(m=112\). Clique inequality \(\sqrt{n(n-1)}/10^{-6}\ge 10^{6}\) vs \(O(n^2)\) scan. QP soak 180 turns, 0 mode mismatches.
- **Math:** Wei–Yang \(\tilde O(\sqrt{m}/\varepsilon)\) is the **losing** bound on these graphs; push-only \(O(\#\text{edges examined})\) stays.
- **Metric:** honesty `kernel=forward_push`; L1 certificate unchanged.
- **Gate:** FORA not merged into `ppr` / `pack_context_roam`; QP not built.
- **Note:** `docs/project-files/18-unify/UNIFY-2400-phase4-fora-qp.md`.

### Phase N — ResidualState unification (implemented; `pagerank` unwired)

- **Build:** ingest \(\pi_{\mathrm{PR}}\) onto `ResidualState` (\(r=0\)); `PackTurnResidual` four queries; STREAM-304 L1 eval; one-state test on `samples/benchmark`.
- **Measured:** L1 certificate holds on all 10 STREAM-304 rows (\(\|r\|_1\le 1.3\times 10^{-9}\ll 10^{-6}\)); one-state `stream_n=1951`, `roam_n=14`, `kernel=forward_push`, \(\theta=80\). Jaccard vs freeze \(=1\) because `pagerank` is unwired.
- **Math:** interface identity, not a new solver. Certificate is Gauss–Southwell vs power iteration on the STREAM graph (eval-only).
- **Gate:** freeze + Phase 1–4 + local CI green; no residual-in-`pagerank` wire.
- **Note:** `docs/project-files/18-unify/UNIFY-2400-phase-n-residual-state.md`.

**Achieved iff all of:**

1. One `ResidualState` per pack turn is the source of rank order, roam top-\(k\), eviction order, and \(h_{\mathrm{budget}}\) (asserted in an integration test on `samples/benchmark`).
2. \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1 \le \|r\|_1\) on every STREAM-304 fixture (global \(t\)) with \(\|r\|_1\le 10^{-6}\).
3. SMT deny still yields `refuse_decoder=true` with zero decoder admissions in the existing gatekeep suite.
4. STREAM-302 retained-set freeze and CTXPACK-2302 dense-vs-HashMap equality remain green (kernel must not be wired into `pagerank` unless a new freeze epic ratifies it).
5. `mcp_tools_new=0`; public allowlist byte-stable.

**Failed if any of:**

- Wiring residual push into `pagerank` changes a STREAM-304 keep-set without a freeze epic.
- A “soft” SMT slack admits a decoder intent the current gate would deny.
- Roam PPR leaks into a disconnected continent (`nodes_touched` includes the other side).
- Catalog `next_open` is stolen by parking Phase 1–4 as `pending` tickets before they are staffed.

---

## 7. Stress-test of this design

Trace: [QA Architect] + [Senior Developer].

**Where the analogy breaks.** Ames CBFs assume a control-affine ODE \(\dot x=f(x)+g(x)u\). Pack turns are a hybrid automaton with a queue, a token clamp, and an SMT watchdog. Forward invariance is proven for \(V(r)\) inside `forward_push`, **not** for the whole daemon. `unify_turn` is a policy that *resembles* a CBF projection; it is not a certificate that `HomeostasisState` cannot overshoot \(B\) (evict still has to run).

**Where it scales badly.** Uniform-teleport global rank with many dangling nodes does an \(O(n)\) flush per dangling push. Pathological: \(n\) isolated nodes. STREAM-302 inbound CSR pull is strictly better there. Residual push must not become the STREAM-302 implementation.

**Where simpler wins.**

- **Global STREAM-302:** keep dense power iteration. It is already freeze-gated and allocation-honest.
- **Two-item keep-set:** sorting \(\pi\) is overkill vs a linear scan for max.
- **SMT:** do not fold Z3 into the residual kernel. Unsat cores are logical, not stochastic walk mass.
- **Dijkstra travel:** shortest path on a 12-continent meta-graph is \(n\le 20\). A* with a fancy heuristic cannot beat Dijkstra there.

**QA coverage map**

| Layer | What exists now | Gap this kernel closes | Remaining gap |
|-------|-----------------|------------------------|---------------|
| Unit | residual.rs tests in §4 | Lyapunov, L1, locality, CBF | FP denormals; \(\alpha\to 0\) |
| Integration | Phase 1 roam adapter + docs `ppr`; Phase 2 `on_turn` ← `unify_turn` | Locality, certificate, hub-id golden, \(V(r)\) honesty | IB \(\theta\) retune (Phase 3) |
| E2E / freeze | STREAM-304, homeostasis ladder | Must stay green without wiring | Do not call kernel from `pagerank` |
| Chaos/load | CLOUD-1611 soak | Not applicable | FORA only if atlas \(\ge 10^5\) |

**Acceptance for Phase 0:** `cargo test -p symbotree-core residual` exits 0; defect escape rate for this module is the count of those tests (currently 9). Flakiness target: 0 (deterministic graphs, no RNG).
