# WORLD-4004 | Prediction-Error Gossip protocol (not chat)

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4002 (site ledger `append_engram` / `load_last`), WORLD-3605 (`AdmitDecision`), COGARCH-3512 (`mode=merge`)  
**Soft predecessor:** WORLD-4003 (`Λ_hot` + `never_reland`) — reused, not re-litigated  
**Evidence:** [`WORLD-4004-peg-protocol-evidence.json`](./WORLD-4004-peg-protocol-evidence.json)

Does **not** implement WORLD-4005 (team Fluency \(K\) `next_calls`), 4006 (Hess/NLI), 4007 (live \(K\)-agent swarm wall-clock), 4008 (fleet gate). Does **not** re-implement 4002/4003. Does **not** reopen COGARCH-3511 adaptive \(\tau\).

## Intent

On `mode=evolve` / `mode=merge`, each agent emits a site-addressed surprise residue \(\varepsilon\) (or a pointer to one already on the 4002 ledger) iff the live \(H_v\) diverges from its predictor \(\hat H_v\) by more than a frozen \(\tau\), or a new \(\varepsilon\) just landed — peers pull by roaming that FILE, never by broadcasting a chat transcript — and overlapping writes still refuse under WORLD-3605.

[Cognitive Neuroscientist]: mechanism = **predictive processing** (cortex transmits prediction error, not the full sensory stream) + **stigmergy** (coordination via environment traces, not messages). Borrowed property: **bandwidth**. Engineering: write \(O(1)\) STREAM summaries at surprising loci; peers `roam(focus=file)`. **We did not implement cortex.**

[Out-of-the-Box / ADR D4]: the constraint is the feature. Chat \(C=K(K-1)m\) is quadratic and at \(K=8\) fails W6 (\(T=56.8>16.67\)). PEG \(\mathbb{E}C=Kpse\) is linear and at default \(p=0.25\) meets W6 (\(T=13.28\le 16.67\)). Do not put a chat bus next to Fluency.

## Predictor \(\hat H_v\)

Per agent, per locus, stored **outside** the write lease (read may be wider — 3605). Compact last-seen \((H_{\mathrm{node}}, c, H(\varepsilon), \mathrm{seq})\).

Default watch set = current lease neighborhoods \(\cup\) \(\Lambda_{\mathrm{hot}}\) archetypes already in the evolve envelope, **not** the whole corpus. Cap \(|\mathrm{watch}|\le m\cdot d=64\). `predict_all` is refused.

Lookup \(O(1)\) expected (`HashMap`). Space \(O(|\mathrm{watch}|)\) RAM, not \(O(E)\) and not \(O(N)\). Disk remains the 4002 ledger \(O(E)\).

## Emit law (frozen \(\tau\))

\[
\mathrm{emit}(a,v)\iff d(H_v,\hat H_v)>\tau
\quad\text{or a new }\varepsilon\text{ landed at }v.
\]

**Distance (this ticket; Hess/NLI is WORLD-4006):** Hamming on the discrete identity triple

\[
d=\mathbf{1}[H_{\mathrm{node}}\ne\hat H]+\mathbf{1}[c\ne\hat c]+\mathbf{1}[H(\varepsilon)\ne\hat H(\varepsilon)]\in\{0,1,2,3\}.
\]

\(c\) is `sha256(STREAM body)` at the locus (a STREAM digest). This is a metric: \(d=0\) iff the predictor matches live identity. Frozen \(\tau=0\): any coordinate mismatch is surprise.

First observation with no predictor **sets the prior** (\(d=0\)) and does not gossip the full state. That is why the quiet fixture emits 0.

\(\tau\) is a frozen hyperparameter (`PEG_TAU=0`). It is **not** fitted online. It is **not** COGARCH-3511 adaptive \(\tau\) (load/fatigue ladder). Mutating 3511 \(\tau\) does not change `PEG_TAU`.

On emit:

- **Pointer-only** if a new \(\varepsilon\) is already on the 4002 ledger (do not re-append). Count its STREAM tokens; record `peg_focus_hints` (FILE paths for WORLD-4005).
- **Write** via `append_engram` IFF `admit_write` admitted. Otherwise structured refuse (`peg_refused_out_of_lease`); **do not chat it out**.
- Cross-tenant: `tenant_partition` refuse; `cross_tenant_leakage=0`. Merge (3512) may \(\sqcup\) horizons after PEG pulls; PEG does not bypass merge’s cross-tenant refuse.

Pulls are demand-driven roam of the surprising FILE. No `pack_context` mode=`peg`/`gossip`/`chat`.

## Isolation (B6 / W5 non-regress)

PEG write admitted iff write lease (`AdmitDecision`). Out-of-lease / `empty_lease_set` / overlapping write acquire / cross-tenant → refuse, leakage \(=0\). Reuse 3605 `tenant_partition`.

## Cost honesty (B4; estimator constants frozen)

Closed form already proven in 4001 — reconfirmed, not changed:

\[
C_{\mathrm{chat}}(K)=K(K-1)m,\quad m=400
\]

\[
\mathbb{E}[C_{\mathrm{PEG}}(K)]=K\cdot p\cdot s\cdot e,\quad p=0.25,\; s=4,\; e=80
\]

- \(K=4\): \(320/4800=0.0667\le 1/K=0.25\)
- \(K=8\): \(640/22400=0.0286\le 1/K=0.125\)

Fixture protocol counts emitted PEG tokens with `approx_cl100k_offline`. Deterministic 1-of-4 surprise per agent: \(K\cdot e\) tokens (slack \(=0\)). MC vs closed form slack \(<8\%\) (same as 4001). Constructed all-to-all chat of \(m=400\) is `refuse_code=chat_protocol_forbidden`; `chat_used=false`.

Estimator wall-clock (not live Cursor swarm): PEG \(K=8\) \(T=13.28\le 16.67\); chat \(K=8\) \(T=56.8\) fails; \(p=1\) PEG \(T=17.12\) misses. **Honesty:** do not hide the \(p\to 1\) miss. Protocol still must not switch to chat. B5 live swarm is WORLD-4007.

## Honesty fields (additive JSON)

Schema id stays `symbotree-world-commit-v1`. Additive evolve/merge fields (old replies without them still parse via `serde default`):

`peg_emitted`, `peg_tokens`, `peg_surprise_p`, `peg_tau`, `peg_refused_out_of_lease`, `peg_cross_tenant_refused`, `peg_appended`, `peg_pointer_only`, `never_reland`, `chat_used=false`, `mcp_tools_new=0`, optional `peg_focus_hints` (FILE paths for 4005).

Same pattern as `engrams_head` / `lambda_hot_*`.

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| PEG decide emit | \(O(1)\) after \(O(1)\) expected HashMap lookup | matches dictionary lower bound |
| watch-set scan | \(O(\|\mathrm{watch}\|)\); \(\|\mathrm{watch}\|\le md=64\) | never \(O(N)\) corpus; 4003 already forbade unbounded \(\Lambda\) |
| PEG write | \(O(1)\) amortized (4002 append) | reuse; not a second log |
| chat (forbidden) | \(\Theta(K^2 m)\) | \(K=8\): 22400 vs PEG expected 640 |
| RAM | \(O(\|\mathrm{watch}\|)\) predictors | disk \(O(E)\) ledger; `predict_all` refused |
| vs chat | \(K=8\) chat 22400 tokens/round vs PEG expected 640 | ratio \(35\times\) |

No closed-form proof that \(\tau=0\) is information-theoretically optimal (ADR D4). Substitute: MC vs closed form + Amdahl under stated bandwidth 500 token-units. If bandwidth is wrong by \(10\times\), chat/PEG **ratio** is unchanged; only the W6 pass/fail line moves.

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | K=4: \(\mathbb{E}C_{\mathrm{PEG}}\le 320\) (slack 0 deterministic / \(<8\%\) MC) and ratio \(\le 0.25\); `b4_k4=true` | unit + pytest |
| A2 | K=8: ratio \(\le 0.125\); constructed chat \(C=22400\) not the protocol (`chat_used=false`) | unit + pytest |
| A3 | \(d>\tau\) → `peg_emitted≥1` and 4002 append iff lease-admitted | unit |
| A4 | new \(\varepsilon\) → `peg_emitted≥1` pointer-only (no re-append) | unit |
| A5 | \(d\le\tau\) and no new \(\varepsilon\) → `peg_emitted=0` | unit |
| A6 | out-of-lease / overlapping write → structured refuse; no append; no chat | unit |
| A7 | cross-tenant → refuse; leakage \(=0\) | unit |
| A8 | \(\tau\) frozen; 3511 adaptive \(\tau\) does not change `PEG_TAU` | unit |
| A9 | RAM \(\le O(\|\mathrm{watch}\|)\); `predict_all` refused; no `load_all` | unit |
| A10 | old evolve / WorldCommit without `peg_*` still parses | unit |
| A11 | 4003 never_reland; 4002 dry_run still does not append | unit |
| A12 | `node_id` two sites sharing hash do not collapse | unit |
| A13 | \(p\to 1\): PEG \(K=8\) \(T=17.12>16.67\); still not chat | unit |
| B4 | closed-form 320/4800, 640/22400 | unit + estimator |
| B6 | lease-violation refuse 100%; leakage 0 | unit |

## Live reconfirm (private-plane; same honesty as WORLD-4003)

`world_id` / `session_id` = `world-4004-peg`. Fluency: comprehend known files then Job A locate; land (`budget_tokens≥3600`) → roam a plane-visible source FILE actually changed (`crates/symbotree-daemon/src/world.rs`) → evolve `never_reland`. Do **not** claim a live 8-agent swarm.

New file `peg.rs` would session-cache-miss under `allowlist=[.symbotree/**,artifacts/**]`; roam used already-indexed `world.rs`. Do not invent a mode.

Plane daemon tip = `origin/main` `17bbfea` (WORLD-4003). `lambda_hot_*` present. `peg_*` **absent** on plane_checkout until this PR binary is deployed — same honesty class as 4003 `lambda_hot_*` at `926d652`. Proven on unit `a11_evolve_never_reland_and_dry_run_no_append`. Cross-tenant merge refuse: unit `a7` + lib `e3_merge_cross_tenant_refused_no_leak`. Same-tenant merge ⊔ after a PEG pull not exercised live (optional).

| Field | Value |
|---|---|
| LAND_tokens | 1712 (LAND_base_tokens=1716) |
| clamped | false |
| context_loss | false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/world.rs` (hit; not cache-miss) |
| roam horizon_tokens | 2482 |
| H(S) land → roam | `f87dd49f…0a1b` → `0fa63fec…2e3f` |
| evolve added | 0; H(S) unchanged vs roam |
| lambda_hot_* on plane | present (4003 at 17bbfea) |
| peg_* present on plane | **false** (this PR not on plane_checkout) |
| mcp_tools_new | 0 |
| cal_gate | passed (`57319b31…e2f3`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| sticky e4_fs_stitch | `absent_single_host_poc` |
| live_K_agent_cursor_swarm | **false** |

## Non-goals (honored)

New MCP tool / `pack_context` mode (`peg`, `gossip`, `chat`, `engram`, `replay`, `mission`, …); schema fork; team Fluency / Hess / live swarm / fleet gate; whole-repo pack; L5 auto-merge; maturity overwrite; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; unbounded RAM predictors; fitting \(\tau\) online; coupling PEG \(\tau\) to 3511; claiming biological fidelity.

## Defect escape named

PEG that broadcasts a transcript because “the team needs context”; out-of-lease write allowed “so gossip can flow”; \(\tau\) coupled to 3511 adaptive ladder; chat silently used when \(p\to 1\); clamp treated as success; `live_K_agent_cursor_swarm` claimed from estimator.

## Falsifiers

- New MCP tool or `pack_context` mode
- Schema id forked; old evolve reply cannot parse
- Chat bus / team transcript
- Overlapping write allowed so gossip can flow
- \(\tau\) fitted online or aliased to 3511 adaptive \(\tau\)
- Replay re-lands
- Live swarm wall-clock claimed
- Team Fluency / Hess / fleet gate shipped
- Unbounded RAM predictors
- 4001, 4002, or 4003 tests red

## Stress-test (own design)

1. **\(p\to 1\)** (every site surprising) makes PEG \(\approx K\cdot s\cdot e\) and at \(K=8\) W6 fails (\(T=17.12>16.67\)). A **single** Job A Fluency agent (\(\Gamma=8.64\)) beats the noisy swarm. WORLD-3606 already said this; PEG does not repeal it.
2. **A semantic disagreement is not localized to an \(H_{\mathrm{node}}\)** (product intent, UX copy). PEG has nothing to gossip. Keep a human channel; do not force stigmergy on non-site work.
3. **\(\tau\) is a crude scalar vs analog cortical prediction error.** Hamming on a 3-bit identity triple is not precision-weighted surprise. Do not claim biological fidelity.
4. **Disjoint-lease orchestrator without trails would suffice** if humans just read git commits. Trails earn keep when the *next* agent must know *intent* at a node without reading the diff.
5. **First-observation \(d=0\)** (set prior, don’t emit) is a design choice. Treating unknown as infinite surprise would emit on every cold start and violate the quiet-fixture gate. The cost is a one-round lag before gossip of a brand-new site that never had an \(\varepsilon\).

## Roadmap (do not execute past 4004)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2a:** WORLD-4003 quotient replay (done).
- **Phase 2b (this ticket):** PEG protocol. Gate → 4005 team Fluency (PEG residuals become `focus=` hints).
- **Phase 3:** WORLD-4005 team Fluency.
- **End-state:** WORLD-4008 fleet gate — **not** this PR.

**End-state of 4004 achieved if:** emit only on \(\tau\)-surprise or new \(\varepsilon\); full-state gossip is 0 on the quiet fixture; PEG write is lease-gated; overlapping write refuse 100%; cross-tenant leakage \(=0\); B4 \(\mathbb{E}C_{\mathrm{PEG}}/C_{\mathrm{chat}}\le 1/K\) at \(K=4\) and \(K=8\); `chat_used=false`; working set of predictors is \(O(|\mathrm{watch}|)\); WorldCommit v1 still loads; evolve still `never_reland`; `mcp_tools_new=0`; catalog 4004=`implemented` and `next_open=WORLD-4005`.

**Not achieved if:** any falsifier above fires.

## Next

**WORLD-4005** — Team Fluency compiler (\(K\) `next_calls` from a 3606 plan). PEG `peg_focus_hints` become `focus=` FILE hints. Still `mcp_tools_new=0`.
