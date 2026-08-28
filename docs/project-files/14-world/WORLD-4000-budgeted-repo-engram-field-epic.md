# WORLD-4000 | Budgeted Repo Engram Field (BREF)

**Status:** Complete — Pass D live envelope on private-plane; `gate_pass=true` ⇔ `phase_51_complete=true` (2026-08-28). WORLD-4001–4008 remain `implemented`. `next_open(51)=None`. No WORLD-4009.  
**Epic id:** WORLD-4000  
**Catalog phase:** 51 Complete (`phase_51_complete` ⇔ `gate_pass`; see [`WORLD-4000-final-live-envelope-notes.md`](./WORLD-4000-final-live-envelope-notes.md))  
**Parent lineage:** WORLD-3600 World↔Repo Multi-Agent Field (3601–3608 single-host proven) → AGENT-3700 Fluency → **this epic adds site-local agent trails + prediction-error team protocol** without a second MCP tool  
**Out of scope by default:** new MCP tool / new `pack_context` mode; public `autonomy-edge` widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; L5 auto-merge to `main`; STREAM-302 rewrite; silent maturity overwrite; whole-repo omniscience; Slack-style agent chat as the coordination primitive

**Evidence:** [`WORLD-4001-feasibility-evidence.json`](./WORLD-4001-feasibility-evidence.json) · [`WORLD-4000-final-live-envelope-evidence.json`](./WORLD-4000-final-live-envelope-evidence.json)

---

## 0. Assumptions (explicit)

1. **Product ask (this ticket):** convert a repo into a *budgeted* object that AI / multi-agent teams can work in parallel, leaving a trail of work at sites (git-commit-shaped summaries), and let agents coordinate as a team using existing Symbotree tools.
2. **This is not already shipped as a product.** WORLD-3600 shipped a **budgeted working set** \(S_t\) bound to `git_sha`, **leases**, and a **central orchestrator**. It did **not** ship (a) a whole-repo dual index you can compile once, (b) per-site agent trails, or (c) peer talk. SYMBODOC-3903 is a session ring of 8 pack bodies, not a site ledger. Fluency compiles **one** agent’s next call, not a team protocol.
3. **“Convert the repo”** does **not** mean rewrite source into a smaller tree. Git remains source of truth. Conversion = compile a **quotient dual** (WorldCommit + hub/archetype engram index) under budget \(B\). Claiming a packed dump of every file is \(\Theta(N)\) and is refused (live math below).
4. **Mutations** remain surgery/closed-loop sandbox + human merge. L5 forbidden.
5. **Pinned constants** are from CTXPACK-1802, WORLD-3606, AGENT-3701, and a live private-plane land/roam on tip `13f32ea` (2026-08-28). Communication / Amdahl numbers for \(K>4\) are **estimator** results under stated work-unit and bandwidth models — not a live Cursor swarm.

---

## 1. Council verdict

[Systems Architect]: Do **not** add `pack_context` mode=`engram` or a `mission` MCP tool. Hang the ledger off WorldCommit loci that already exist (`CommitLocus`, `LeaseRecord`). Team coordination is a **library + Fluency playbook**, same shape as WORLD-3606.

[Senior Developer]: WorldCommit today is one current `{git_sha, H(S), leases[]}`. The missing data structure is an append-only **per-site log**, not a second git of source bytes. If we persist transcripts, we will page the disk and the context window. Cap hot engrams with the same Evict\(_B\) already in `world.rs`.

[Applied Mathematician]: Whole-repo pack is information-theoretically the wrong objective. Maximize \(I(Y;S,\Lambda)\) (goal-relevant structure + trails) subject to \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\), not \(I(X;S)\) (faithful dump of source \(X\)). That is the information bottleneck already used as STREAM percentile cutoff (UNIFY-2400 / Tishby–Pereira–Bialek), applied to a **new** variable \(\Lambda\).

[Cognitive Neuroscientist]: Biological team coordination is not broadcast of working memory. **Predictive processing** (only prediction-error is propagated) plus **hippocampal sharp-wave-ripple replay** (compressed offline consolidation of recent episodes into cortex) are the mechanisms. Engineering properties borrowed: (1) write a residual only when site prediction fails, (2) replay recent engrams into \(S\) under Evict\(_B\), not full transcripts. Working-memory capacity limits already appear as \(B\); we do not add a second “brain.”

[AI/ML Specialist]: Multi-agent **credit assignment** fails if the only trace is a global git commit. Site engrams are the eligibility trace at \(H_{\mathrm{node}}\). Catastrophic interference (overlapping writes without leases) is already refused by WORLD-3605; PEG must not reopen that. Do not train online; PEG threshold \(\tau\) is a frozen hyperparameter until an offline fit exists (COGARCH-3522 discipline).

[Algorithmic Master]: Chat is \(\Theta(K^2)\) tokens/round. PEG writes are \(\Theta(K\cdot p\cdot s)\). Under the measured WORLD-3606 work-unit model, chat at \(K=8\) **fails** the W6 \(0.6K\) bound; expected PEG **meets** it. Complexity: append \(O(1)\) amortized; lookup \(O(1)\) expected; compile_bref \(O(|C|)\) land + \(O(|H|)\) index, never \(\Theta(N)\) dump.

[Out-of-the-Box Thinker]: The constraint *is* the feature. Agents should not talk. They should **fail to predict** each other’s sites. The trail is not a diary; it is the **nonzero residual field** on the E2 quotient atlas (live \(m=8\) archetypes over \(n=13\) hubs). That object does not exist in git, in RAG, or in agent-chat products.

[Master Roadmapper]: Ship estimator + ADR first (this PR). Then ledger, then PEG, then team Fluency, then eval, then gate. Zero new MCP tools unless a later ticket proves the envelope insufficient (default refuse).

[Ultra-Realistic Creative]: *Illustrative, not a live soak:* Agent A holds write lease on `agent_leases.rs`. After `execute_ast_surgery` dry_run it appends an 80-token STREAM summary at that hub: “admit: refuse empty_lease_set remains; no schema fork.” Agent B, leased to `task_orchestrator.rs`, predicts `H(leases)` unchanged. On evolve, prediction error at the lease hub exceeds \(\tau\); B **roams that one file** instead of asking A “what did you do?” in a 400-token chat. That is the team.

[QA Architect / Engineer / Specialist]: Phase 0 proof is closed-form + Monte Carlo + live land/roam honesty — **not** a live 8-agent Cursor wall-clock. Fixture-only lift cannot set a fleet `gate_pass` (WORLD-3405). Acceptance: estimator tests green; `mcp_tools_new=0`; maturity pin unchanged; catalog phase 51 present.

---

## 2. Honest gap matrix (what exists vs this ask)

| User-facing ask | On `main` today | Gap this epic owns |
|-----------------|-----------------|--------------------|
| Budgeted repo for AI | STREAM-304 \(\bar\rho=0.8933\); land/roam/evolve; \(\|S\|_c\le B\); WorldCommit | No one-shot `compile_bref` that materializes a durable dual index; agents still land per session |
| Trail at sites like git commits with summaries | Git = source history; WorldCommit = **one** current horizon; SYMBODOC-3903 = session ring of **8** pack bodies | Per-\(H_{\mathrm{node}}\) Merkle engrams with STREAM summaries, bound to `git_sha` |
| Parallel work with Symbotree tools | WORLD-3605 leases; WORLD-3606 orchestrator; Fluency playbooks; surgery `agent_id` | Orchestrator is fixture-evaluated (\(K\le 4\)); no site-trail side effect on apply |
| Agents talk as a team | `mode=merge` CRDT of horizons; no peer dialogue | **Prediction-Error Gossip** (not chat). Fluency stays one-agent until WORLD-4005 |

**End-state FAIL if:** a “budgeted repo” API dumps packed source; agents are told to pack the whole tree; team chat becomes the coordination bus; engrams fork source bytes; new MCP tool ships by default; maturity silent-mutates; L5 auto-merges.

---

## 3. North star (falsifiable) — KPIs B1–B8

| # | Invariant | Metric / target | Measure |
|---|-----------|-----------------|---------|
| B1 | Attention law | \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\); `compile_bref` never \(\Theta(N)\) dump | estimator + live land; `dump_calls_at_B>1` |
| B2 | Site trail | every lease-admitted apply appends one engram at the locus | unit; target **100%** on fixture |
| B3 | Summary rate | mean \(\|\varepsilon\|\le 80\) tokens; \(\ge 4\times\) smaller than 400-token git-commit equivalent | harness tokenizer |
| B4 | PEG vs chat | \(\mathbb{E}[C_{\mathrm{PEG}}]/C_{\mathrm{chat}}\le 1/K\) for \(K\in\{4,8\}\) | closed-form + MC |
| B5 | Team speedup | \(K\le 4\): retain W6 \(\mathrm{wall}\le\mathrm{solo}/(0.6K)\); \(K=8\) PEG expected: same bound under stated model | estimator now; live swarm = 4007 |
| B6 | Isolation | W5 non-regress: lease-violation refuse **100%**; cross-tenant leakage **0** | 3605 tests + PEG refuse |
| B7 | Meaning | engram schema valid; Hess/NLI of summaries **deferred to 4006** (not claimed in Phase 0) | schema unit |
| B8 | Edge honesty | `mcp_tools_new=0`; pack_context off autonomy-edge; maturity sha256 unchanged | inventory + pin |

---

## 4. Formal core

### 4.1 Why “convert the whole repo” cannot mean pack-everything

[Algorithmic Master / Applied Mathematician]

Live rust+python corpus (pinned \(7\,053\,322\) bytes; CTXPACK-1802 \(4754/1353\approx 3.514\) bytes/token):

\[
T_{\mathrm{raw}}=\frac{7\,053\,322}{4754/1353}\approx 2.007\times 10^{6}\ \mathrm{tokens}
\]

STREAM-304 measured file reduction \(\rho=0.893336\) (CTXPACK-1802, 10 files, `context_loss=0`):

\[
T_{\mathrm{packed}}=T_{\mathrm{raw}}(1-\rho)\approx 2.141\times 10^{5}
\]

At \(B=8000\):

\[
\frac{T_{\mathrm{packed}}}{B}\approx 26.76
\quad\text{sequential packed dumps to cover the dual once.}
\]

Live land on this repo (2026-08-28): \(\mathrm{LAND}=1712\) tokens, 12 continents, 13 hubs, `clamped=false`, `context_loss=false`:

\[
\frac{\mathrm{LAND}}{B}=0.214\le 0.35\quad\text{(WORLD-3302 LAND* bound still holds)}
\]

\[
\frac{T_{\mathrm{raw}}}{\mathrm{LAND}}\approx 1173,\qquad
\frac{T_{\mathrm{packed}}}{\mathrm{LAND}}\approx 125
\]

**Proof sketch (attention law).** Any procedure that ships \(T_{\mathrm{packed}}\) tokens into an LLM context violates \(\|S\|_c\le B\). Land is an \(O(|C|)\) atlas. Therefore a “budgeted repo” is the atlas + demand-paged roam/evolve, not a converted source tree. □

**Optimality gap vs raw dump:** \(1173\times\) fewer tokens to *enter* the repo; still not omniscience (`claim_bound=working_set_coverage_under_B_not_omniscience`, live).

### 4.2 Quotient Engram Field (QEF) — the object that is not git

[Out-of-the-Box / Cognitive Neuroscientist]

Git history is a **global** linear log of byte diffs. Agent work is **spatial**: it happens at CACHE nodes. Define a site engram

\[
\varepsilon_{v,t}=\bigl(\mathrm{parent}(\varepsilon),\;H_v,\;\mathrm{git\_sha},\;H(S_t),\;a,\;J,\;\sigma_{\mathrm{STREAM}}\bigr)
\]

with Merkle link \(H(\varepsilon)=\mathrm{hash}(\mathrm{parent}\|H_v\|\sigma\|\mathrm{git\_sha})\). \(\sigma_{\mathrm{STREAM}}\) is a STREAM-304 body, target \(|\sigma|\le 80\) tokens (B3). Source bytes stay in git.

**Quotient (COGARCH-3509, live land \(n=13,m=8,\mathrm{ratio}=0.996\)):** store the *hot* working set of trails on \(m\) archetypes, not every hub.

\[
\|\Lambda_{\mathrm{hot}}\|_c = m\cdot d\cdot e = 8\cdot 8\cdot 80 = 5120 \le B
\]

Hub-indexed hot set \(13\cdot 8\cdot 80=8320>B\) — **this is why the quotient is load-bearing**, not decoration. Disk may keep per-hub history (append-only, \(O(|H|d)\)); Evict\(_B\) holds the quotient.

**Hippocampal replay (mechanism = sharp-wave ripples / systems consolidation):** periodically merge recent \(\varepsilon\) into \(S\) via evolve, then evict cold trails. Complexity: same evolve \(O(n\log n)\) capped; unbounded engram RAM refused.

### 4.3 Prediction-Error Gossip (PEG) — team talk without chat

[Cognitive Neuroscientist / AI/ML / Algorithmic Master]

Mechanism borrowed: **predictive processing** (cortex transmits prediction error, not the sensory full-bandwidth stream) and **stigmergy** (coordination via environment traces, not messages).

Each agent \(a\) maintains a predictor \(\hat H_v\) for sites outside its write lease (read may be wider — WORLD-3605). On evolve / merge:

\[
\mathrm{emit}(a,v)\iff d(H_v,\hat H_v)>\tau
\quad\text{or a new }\varepsilon\text{ landed at }v.
\]

Token cost per round (writes; pulls are demand-driven roam):

\[
C_{\mathrm{chat}}(K)=K(K-1)m,\quad m=400
\]

\[
\mathbb{E}[C_{\mathrm{PEG}}(K)]=K\cdot p\cdot s\cdot e,\quad p=0.25,\; s=4,\; e=80
\]

Measured estimator (seed 4000, 2000 MC rounds; closed form in parentheses):

| \(K\) | \(C_{\mathrm{chat}}\) | \(\mathbb{E}[C_{\mathrm{PEG}}]\) | chat/PEG | MC mean PEG |
|------:|----------------------:|--------------------------------:|---------:|------------:|
| 2 | 800 | 160 | \(5\times\) | — |
| 4 | 4800 | 320 | \(15\times\) | 314.72 (vs 320) |
| 8 | 22400 | 640 | \(35\times\) | — |

B4 target \(\mathbb{E}[C_{\mathrm{PEG}}]/C_{\mathrm{chat}}\le 1/K\): \(K=4\Rightarrow 320/4800=0.067\le 0.25\); \(K=8\Rightarrow 640/22400=0.029\le 0.125\). **Pass** under stated \(p,s,e,m\).

**Complexity:** PEG write \(O(1)\) per surprising site; chat \(\Theta(K^2)\). PEG is **not** information-theoretically optimal for arbitrary all-to-all bits (that bound is \(\Omega(K)\) even for rumor spreading). It is optimal among *site-addressed* protocols that only move surprise: if \(p\to 0\), cost \(\to 0\); chat does not.

### 4.4 Amdahl + communication (when a swarm loses to one Fluency agent)

WORLD-3606 fixture (equal work_units \(=10\), leased wall-clock \(=12\) including straggler): already **measured** \(K=2\): \(12\le 20/(0.6\cdot 2)=16.67\); \(K=4\): \(12\le 40/2.4=16.67\); J vs naive \(65.8\%\) / \(60.5\%\) reduction.

Extend with communication, bandwidth \(500\) tokens per work-unit (stated):

\[
T(K)=\underbrace{10+2}_{\mathrm{compute+straggler}}+\frac{C(K)}{500}
\]

| Protocol | \(K=8\) \(T\) | speedup vs solo \(80\) | meets \(0.6K\) bound \(16.67\)? |
|----------|---------------|------------------------|----------------------------------|
| PEG \(p=0.25\) | \(13.28\) | \(6.02\times\) | **yes** |
| PEG worst \(p=1\) | \(12+2560/500=17.12\) | \(4.67\times\) | no (misses by \(0.45\)) |
| Chat \(m=400\) | \(56.8\) | \(1.41\times\) | **no** |

Chat wall-clock **exceeds sequential solo** at \(K^\star=13\) under this model (estimator `crossover_k_chat_exceeds_solo`).

Largest surprise rate that still meets \(0.6K\) at \(K=8\): \(p\le 0.911\). Default \(p=0.25\) has slack. **If surprise is always-on (\(p=1\)), PEG at \(K=8\) also misses W6** — same honesty WORLD-3606 already stated for chaotic swarms.

[QA Specialist]: Phase 0 **does not** claim live Cursor \(K=8\) wall-clock. WORLD-4007 is that gate.

### 4.5 Fluency \(J\) composition

Frozen \(J=T+50S+200E\). Job A \(\Gamma=8.64\) (\(J_{\mathrm{naive}}=1900,J_{\mathrm{opt}}=220\)). Team cost

\[
J_{\mathrm{team}}=\sum_{i=1}^{K} J_i + C_{\mathrm{protocol}}
\]

with \(C\) counted in \(T\). PEG expected at \(K=4\) adds \(320\) token-units vs chat \(4800\). Relative to one Job A (\(T\sim 220\) on the opt path), chat is already a **22×** tax; PEG is a **1.5×** tax. That is the feasibility argument for integration: **do not put a chat bus next to Fluency**.

---

## 5. Integration feasibility (what to hang off)

Roam 2026-08-28 hit, `context_loss=false`, `clamped=false`:

| Existing type | File | BREF use |
|---------------|------|----------|
| `WorldCommit`, `CommitLocus`, `LeaseRecord` | `world_commit.rs` | parent object; engrams keyed by locus |
| `AdmitDecision`, lease refuse | `agent_leases.rs` | PEG write admitted iff write lease (B6) |
| `plan_disjoint_assignments` | `task_orchestrator.rs` | WORLD-4005 assigns PEG neighborhoods from the same plan |
| `mode=merge` | COGARCH-3512 | horizon ⊔ after PEG pulls |
| evolve Evict\(_B\) | WORLD-3305 | hippocampal replay |
| E2 quotient \(m=8\) | COGARCH-3509 | hot \(\Lambda\) support |
| pack-reply ring of 8 | SYMBODOC-3903 | **not** the trail (session-scoped; wrong key) |
| Fluency `next_calls[]` | AGENT-3702 | WORLD-4005 emits per-agent next call; still `mcp_tools_new=0` |

**Feasibility: high** for 4002–4004 (library + WorldCommit sidecar). **Medium** for 4005 (multi-agent Fluency compiler, no new MCP). **Low** for a live heterogeneous Cursor swarm until 4007. **Refuse** a new tool.

---

## 6. Child tickets (build order)

### WORLD-4001 — ADR + estimator + live baseline (this PR)

| | |
|--|--|
| **Builds** | ADR; QEF+PEG math; Python estimator + tests; live land/roam evidence |
| **Deps** | WORLD-3600 (3608 single-host proven); AGENT-3700; CTXPACK-1802 |
| **Claim** | Whole-repo dump is infeasible under \(B\); PEG is the team primitive; no new tool |
| **Metric** | estimator 7 tests; B1/B4/B5 Phase 0 gates; `mcp_tools_new=0` |
| **Gate** | ADR merged before daemon engram code in 4002+ |
| **QA** | live bytes within 20% of pin; maturity pin; catalog phase 51 |

### WORLD-4002 — Site engram ledger

Persist `.symbotree/world/<id>/engrams/<H_node>/<seq>.json` (or a single JSONL sidecar). Append on lease-admitted apply. Load last-\(d\) for roam focus. **Deps:** 4001, 3602, 3605. **Complexity:** append \(O(1)\); lookup \(O(1)\) expected. **Metric:** B2 100% on fixture. **Gate:** unit + WorldCommit schema **extension** documented (no silent fork of `symbotree-world-commit-v1` — additive `engrams_head` digest only).

### WORLD-4003 — Quotient hot set + hippocampal replay

Evict\(_B\) over \(\Lambda_{\mathrm{hot}}\) on the E2 atlas; evolve consolidates recent \(\varepsilon\). **Deps:** 4002, 3305, 3509. **Metric:** \(\|\Lambda_{\mathrm{hot}}\|_c\le B\); hub-hot without quotient fails (Phase 0 already: \(8320>8000\)). **Gate:** replay does not re-land (`never_reland`).

### WORLD-4004 — PEG protocol

Predictor \(\hat H_v\); emit on \(\tau\)-surprise; refuse write outside lease; cross-tenant refuse. **Deps:** 4002, 3605, 3512. **Metric:** B4 closed-form + fixture; B6 non-regress. **Gate:** overlapping write still refuse (do not “chat it out”).

### WORLD-4005 — Team Fluency (still no `mission` MCP)

Mission compiler emits \(K\) `next_calls[]` from a 3606 plan; each agent follows 3525 rails on its lease; PEG residuals are `focus=` hints, not messages. **Deps:** 4004, 3606, 3702. **Metric:** follow-rate \(\ge 0.95\) on fixture team goals. **Gate:** Job A non-steal (3715).

### WORLD-4006 — Summary meaning (Hess/NLI)

Optional entailment that \(\sigma_{\mathrm{STREAM}}\) is faithful to the surgery intent. Fail-closed. **Deps:** 4002; SYMBODOC-3805 pattern. **Metric:** B7; do not block 4002–4005. **Gate:** refuse hallucinated summaries rather than ship flavor.

### WORLD-4007 — \(K\)-agent eval harness

Extend 3606 eval with PEG vs chat vs solo; optional live multi-client. **Deps:** 4004, 3606. **Metric:** B5 live or honest fixture label. **Gate:** no `live_K_agent_cursor_swarm` claim from estimator alone.

### WORLD-4008 — BREF fleet gate

Aggregate B1–B8; cannot `gate_pass` from fixture-only (3405). **Deps:** 4003–4005 required; 4006–4007 optional with honesty. **Metric:** `gate_pass` true/false. **Gate:** product review.

---

## 7. Phased delivery

### Phase 0 — Charter + proof (4001, this PR)

**Build:** this epic, ADR, estimator, live land/roam.  
**Claim:** dump is infeasible; PEG dominates chat under the stated model; integration hangs off WorldCommit.  
**Metric:** tests green; B1 dump_calls \(26.76>1\); B4 ratios; B5 PEG \(K=8\) \(T=13.28\le 16.67\); chat \(K=8\) fails.  
**Gate:** merge before 4002 daemon writes.

### Phase 1 — Ledger (4002)

Hard dep: 4001. Metric B2.

### Phase 2 — Replay + PEG (4003→4004)

Hard dep: 4002. Metrics B1 hot-set, B4, B6.

### Phase 3 — Team Fluency (4005)

Hard dep: 4004 + 3606 + 3702. Metric follow-rate.

### Phase 4 — Meaning + eval (4006→4007)

4006 may lag. 4007 is the first allowed live-swarm claim.

### Phase 5 — Fleet gate (4008)

### Final phase — End-state falsifiers

**Achieved (2026-08-28 Pass D):** repo entered under \(B\) via land; ≥1 Merkle site trail \(\|\varepsilon\|=19\le 80\) from lease-admitted apply; PEG without chat bus (`peg_tau=0`, `chat_used=false`); W5 isolation (empty_lease_set + overlap refuse, leakage \(=0\)); `mcp_tools_new=0`; maturity pin unchanged; `measurement_kind=live` on the product envelope (quiet evolve stays `fixture_only`); `gate_pass=true`; `phase_51_complete=true`; `live_K=false` (no swarm timed); \(p\to 1\) miss and chat-\(K=8\) fail still visible. Evidence: [`WORLD-4000-final-live-envelope-notes.md`](./WORLD-4000-final-live-envelope-notes.md).

**Not achieved if:** packed whole-repo API ships; omniscience claimed; agents “talk” by dumping transcripts; engrams duplicate git blobs; chat \(K=8\) is advertised as the team design; fixture-only `gate_pass`; L5; edge widen.

---

## 8. Stress-test (own output)

1. **Where QEF breaks:** a one-file homework repo. Land + git log already beats engrams. BREF earns keep at **restart**, **\(K\ge 2\)**, and **monorepo \(T_{\mathrm{packed}}\gg B\)** (this repo: \(26.8\times B\)).
2. **Scales badly:** \(p\to 1\) (every site surprising) → PEG \(\to\) \(K\cdot s\cdot e\), and at \(K=8\) W6 fails (\(T=17.12>16.67\)). A **single** Fluency agent on Job A (\(\Gamma=8.64\)) beats a noisy swarm. WORLD-3606 already said this; PEG does not repeal it.
3. **Simpler approach wins:** disjoint-lease orchestrator **without** trails, if humans read git commits. Trails earn keep when the *next* agent must know *intent* at a node without reading the diff.
4. **Analogy breakdown:** biological SWR replay is lossy and not Merkle. Our replay must keep `context_loss` / coverage honesty. Predictive processing in cortex is analog and approximate; PEG \(\tau\) is a crude scalar — do not claim “we implemented a brain.”
5. **Chat can win:** debugging a *semantic* disagreement that is not localized to an \(H_{\mathrm{node}}\) (product intent, UX copy). PEG has nothing to gossip. Keep a human channel; do not force stigmergy on non-site work.

---

## 9. Opening rule

This epic may proceed because **product explicitly asked** (2026-08-28) whether Symbotree can convert a repo into a budgeted multi-agent field with site trails and team coordination. Child tickets 4002–4008 stay **pending** until implemented. Do not widen edge. Do not open L5. Do not add an MCP tool. Do not claim live \(K\)-agent wall-clock from the Phase 0 estimator.

**Next concrete ticket after this PR:** WORLD-4002 site engram ledger.
