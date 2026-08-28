# WORLD-4007 | K-agent PEG vs chat vs solo eval harness (B5)

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4004 (PEG), WORLD-3606 (K-agent orchestrator / W6)  
**Soft predecessors (not re-litigated):** WORLD-4002 ledger, WORLD-4003 \(\Lambda_{\mathrm{hot}}\) + `never_reland`, WORLD-4005 team Fluency compiler, WORLD-4006 Hess/NLI fail-closed, AGENT-3702 mission compiler  
**Evidence:** [`WORLD-4007-k-agent-eval-evidence.json`](./WORLD-4007-k-agent-eval-evidence.json)

Does **not** implement WORLD-4008 (BREF fleet gate / `gate_pass`). Does **not** re-implement 4002 append, 4003 replay, 4004 PEG emit law, 4005 team compile, or 4006 Hess. Does **not** register an MCP tool named `mission` (`mcp_tools_new=0`). Does **not** invent `pack_context` mode=`eval` / `swarm` / `bench` / `wall_clock` / `hess` / `nli` / `meaning` / `engram` / `mission` / `chat` / `gossip`.

Chat is an **eval arm**, not a product protocol (ADR D4 + D7). Do not put a transcript bus next to Fluency.

## Intent

Eval harness that compares PEG vs forbidden-chat vs solo Job A under the frozen W6 model, and is the *first* ticket allowed to set `live_K_agent_cursor_swarm=true` — **only if** a real multi-client Cursor swarm was timed. Estimator / fixture / `compile_team_missions` follow-rate cannot.

[Cognitive Neuroscientist]: mechanism = **predictive-processing bandwidth** (cortex transmits prediction error, not the full stream) vs **all-to-all broadcast**. Borrowed property: measure whether stigmergy (PEG) beats transcript chat on wall-clock under scarce attention \(B\). We did **not** implement cortex. A single Job A agent (\(\Gamma=8.64\)) already beats a noisy \(p\to 1\) swarm on the closed form; the harness **reports that**.

[AI/ML]: this is an *eval*, not training. No online fit of \(p\), \(\tau\), or W6. Credit assignment stays per-lease (3605). Do not treat fixture follow-rate as a live swarm.

[Out-of-the-Box]: the constraint is the feature. If you cannot run live \(K\) Cursor clients, keep the estimator numbers with `live_K_agent_cursor_swarm=false` and `eval_kind=fixture|estimator`. Do not invent a chat bus “so the eval can coordinate.” Do not fake a swarm wall-clock from `wall_clock_with_comm`.

## Assumptions (true at start)

1. WORLD-4006 shipped on `origin/main` as merge of PR #334 / `e89ac8a` (library + tests + notes; Pass C live MCP). Subsequent docs reconfirm is PR #335 / `06cb6b2`.
2. WORLD-4005 is on main (PR #333). WORLD-4004 is on main as merge of PR #332 / `2e88997`.
3. Branched from merged `origin/main` so `peg.rs`, `team_fluency.rs`, `engram_meaning.rs`, and 3606 orchestrator exist.
4. WORLD-3606 `SUPPORTED_K=[2,4]` is unchanged. Compiler-only \(K=8\) is labeled `compiler_k8_not_3606_w6` and is **not** a live swarm.
5. Neural NLI remains unshipped (4006). Do not claim 3805 FPR/FNR/ECE. Do not require Hess for PEG emit.
6. **This ticket is fixture/estimator-only for live swarm.** Shipping the harness + honest labels is DONE even if live swarm is skipped. Claiming `live_K_agent_cursor_swarm` without a timed multi-client run is NOT DONE.

## Input / output

**Input:** `(arm, K, p, eval_kind, optional LiveSwarmTiming, compile_tapes)`.

Arms (frozen model, `LOAD=0` by default):

- **PEG:** \(\mathbb{E}[C]=Kpse\); default \(p=0.25,s=4,e=80\); \(K\in\{2,4\}\) on the 3606 fixture; \(K=8\) estimator arm labeled separately.
- **Chat (eval-only, refuse as protocol):** \(C=K(K-1)m\), \(m=400\); `chat_used=false` on product paths.
- **Solo Job A:** \(\Gamma=8.64\) (3606 / 4001 pin); `locate_edit` \(\hat J=220\); `land_emitted=false`.

**Output:** additive honesty `{arm, k, wall_clock, w6_bound, w6_pass, live_K_agent_cursor_swarm, eval_kind, mcp_tools_new=0, chat_used}`.

Library: `crates/symbotree-daemon/src/k_agent_eval.rs` (`evaluate`, `load0_suite`, `live_swarm_honest`, `attach_eval`). Thin bin `symbotree-k-agent-eval` (not an MCP tool). Python mirror: `python/symbotree_orchestrator/symbotree_orchestrator/k_agent_eval.py`.

Reuses `peg::wall_clock_with_comm` / `c_peg_expected` / `c_chat` and 3606 `plan_disjoint_assignments`. Does **not** fork a second W6 algebra.

## Honesty law for `live_K_agent_cursor_swarm`

\[
\mathrm{live}\iff
\begin{aligned}
&\mathrm{eval\_kind}=\mathrm{live\_swarm}\\
&\land\ \mathrm{documented\ world\_id,session\_id}\\
&\land\ K\ge 2\ \mathrm{agents}\\
&\land\ \mathrm{host\_count}\ge 2\\
&\land\ \lnot\mathrm{single\_process\_loop}\\
&\land\ \mathrm{measured\ wall\_clock}>0
\end{aligned}
\]

`true` ⇔ a real multi-client Cursor swarm was timed.  
`false` ⇔ estimator, unit fixture, `compile_team_missions`, or any `LOAD=0` closed form.

Estimator numbers stay: PEG \(K=8\) \(p=0.25\) \(T=13.28\le 16.67\); chat \(K=8\) \(T=56.8\) fails; \(p=1\) PEG \(T=17.12>16.67\) miss. **Do not hide the \(p\to 1\) miss.**

## Units honesty (do not mix \(\Gamma\) into Amdahl \(T\))

[Applied Mathematician]: W6 bound \(\mathrm{solo}/(0.6K)\) uses work-units \(\mathrm{solo}=K\cdot 10\), so the bound is \(10/0.6\approx 16.67\) for every \(K\). Job A \(\Gamma=1900/220\approx 8.64\) is a **\(J\)-ratio**, not Amdahl \(T\). The parent prompt’s “\(8.64/(0.6\cdot 8)=16.67\)” is an arithmetic mix-up (\(8.64/4.8=1.8\)). The harness compares \(\Gamma=8.64\) to \(T_{p=1}=17.12\) as required and states the unit difference. No closed-form proof that \(0.6\) is information-theoretically optimal (inherited from 3606). Substitute: frozen fixtures + optional live timing. Hamming \(d\) and Hess are **not** the same metric. Estimator \(T\) is **not** live swarm \(T\).

## Non-regress PEG + ledger + team Fluency + meaning

- Hamming emit law unchanged (\(\tau=0\)). Quiet fixture `peg_emitted=0`. `dry_run` no append. `never_reland`. \(\|\varepsilon\|\le 80\).
- `compile_team_missions` still emits \(K\) tapes; Job A \(\hat J=220\) `land_emitted=false`; `chat_used=false`; `mcp_tools_new=0`.
- 4006 meaning: fail-closed Hess still optional lag; PEG emit does not depend on `hess_ok`.
- 3606 overlap refuse + W5 isolation 100%; cross-tenant leakage \(=0\). `SUPPORTED_K=[2,4]`.

## Honesty fields (additive JSON; no schema fork)

Schema id still `symbotree-world-commit-v1`. Additive: `eval_kind`, `w6_pass`, `live_K_agent_cursor_swarm`, `mcp_tools_new=0`, `chat_used=false`. Old WorldCommit / evolve / `compile_mission` / team replies without these fields still parse (`serde` default; no `deny_unknown_fields`). Quiet evolve stamps `eval_kind=fixture` and `live_K_agent_cursor_swarm=false` via `attach_peg` (same pattern as 4006 `meaning_refused=false`).

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| Closed form per (arm, \(K\)) | \(O(1)\) | reuses 4004 `wall_clock_with_comm` |
| Optional tape compile | \(O(K\cdot\|P\|)\), \(\|P\|\le 32\) | 4005; K=8 is compiler-only, not 3606 W6 |
| PEG emit | \(O(1)\) after HashMap lookup; \(\|\mathrm{watch}\|\le 64\) | unchanged 4004 |
| Chat (forbidden product) | \(\Theta(K^2 m)\), \(m=400\) | \(K=8\): 22400 vs PEG expected 640 |
| Live swarm measurement | wall-clock of the timed run | not an asymptotic claim |

Eval harness is **not** \(\Theta(N)\) corpus and **not** \(\Theta(K^2 m)\) product chat.

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | PEG \(K=4\) fixture and \(K=8\) \(p=0.25\): `w6_pass` matches 4004 closed form (\(K=8\) \(T=13.28\le 16.67\)); `chat_used=false`; `live_K_agent_cursor_swarm=false` | unit |
| A2 | Chat arm \(K=8\): `w6_pass=false` (\(T=56.8\)); product path `chat_used=false`; `refuse_chat_protocol` unchanged | unit |
| A3 | Solo Job A \(\Gamma=8.64\); `locate_edit` \(\hat J=220\) `land_emitted=false`; beats \(p=1\) PEG \(K=8\) on the closed form | unit |
| A4 | \(p\to 1\) PEG \(K=8\): \(T=17.12>16.67\) `w6_pass=false`; harness does not switch to chat | unit |
| A5 | `eval_kind` honesty: estimator/fixture/single-process loop cannot set `live_K_agent_cursor_swarm=true` | unit |
| A6 | Additive parse: WorldCommit / evolve / `compile_mission` / team reply without `eval_*` still parse | unit |
| A7 | 4004: PEG \(\tau=0\) Hamming; `predict_all` refused; `dry_run` no append; quiet `peg_emitted=0` | unit |
| A8 | 4002: `dry_run` does not append; \(\|\varepsilon\|\le 80\) | unit |
| A9 | 4003 `never_reland` | unit |
| A10 | 4005: \(K=2\) team compile; Job A \(\hat J=220\) `land_emitted=false`; `chat_used=false`; `mcp_tools_new=0` | unit |
| A11 | 4006: gold \(\varepsilon\) admits; hallucinated refuse; Hess not required for PEG emit | unit |
| A12 | 3606 overlap refuse; `SUPPORTED_K=[2,4]`; 3702 mission MCP still unregistered | unit |
| A13 | Suite labels `live_K_agent_cursor_swarm=false`; p→1 team honesty unchanged | unit |

## Live reconfirm (Cursor private-plane; same honesty as 4006 Pass C)

`world_id` / `session_id` = `world-4007-eval`. Fluency: compile locally (`explore_unknown_crate` land → roam FILE). After each MCP reply, `--last-reply`. Land (`budget_tokens\ge 3600`) → roam `crates/symbotree-daemon/src/peg.rs` (plane-visible hub; new `k_agent_eval.rs` is not on `plane_checkout` yet) → evolve `never_reland`. `mcp_tools_new=0`; no `mission` tool. Local CI only. No GitHub Actions.

`live_K_agent_cursor_swarm=true` **ONLY** if \(K\) Cursor clients were actually timed. This ticket did **not** time them → `false` with `eval_kind=fixture|estimator`.

Plane tip at land was `e89ac8a` (WORLD-4006 merge PR #334). Workspace branched from `06cb6b2` (docs reconfirm PR #335). WORLD-4007 sources are **not** on `plane_checkout` until this PR deploys. Document that lag separately from “MCP down.” Bare `pack_context path=peg.rs` session-cache-missed (`allowlist=[.symbotree/**,artifacts/**]`); roam of the already-indexed hub `crates/symbotree-daemon/src/peg.rs` hit. Do not invent a mode.

Live evolve: `ok=true`, `never_reland=true`, `added=0`, `peg_emitted=0`, `peg_tau=0`, `chat_used=false`, `mcp_tools_new=0`, `meaning_refused=false`, H(S) unchanged `68ebdf19…bc55`. Plane tip is still 4006 so `eval_kind` / `live_K_agent_cursor_swarm` keys are **absent** (additive parse). This PR stamps them on quiet evolve after deploy.

| Field | Value |
|---|---|
| Cursor MCP `symbotree-private-plane` | **ready** |
| bytes_source | `plane_checkout` |
| plane tip | `e89ac8a` (4006); workspace `06cb6b2`+this PR |
| lag_kind | workspace_ahead_of_plane_on_4007_sources |
| WORLD-4007 on plane | **false** (until this PR deploys) |
| daemon file_count | 81 |
| LAND_tokens | 592 |
| clamped / context_loss | false / false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/peg.rs` (hit; bare `peg.rs` session-cache-miss) |
| roam horizon_tokens | 3 |
| H(S) land → roam → evolve | `68ebdf19…bc55` unchanged |
| evolve added | 0 |
| peg_emitted / peg_tau | 0 / 0 (quiet) |
| mcp_tools_new | 0 |
| mission in MCP list | false |
| pack_context modes invented | false |
| cal_gate | passed (`57319b31…e740`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| live_K_agent_cursor_swarm | **false** |
| eval_kind | fixture / estimator (no live swarm timed) |

## Non-goals (honored)

New MCP tool / `pack_context` mode (`eval`, `swarm`, `bench`, `hess`, `nli`, `chat`, `gossip`, `mission`, …); schema fork; chat bus as Fluency transport; WORLD-4008 `gate_pass`; L5 auto-merge; force-push `main`; silent maturity overwrite (pin `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2`); retuning B4 constants or `PEG_TAU`; requiring Hess for PEG emit; claiming neural NLI FPR/FNR; silently expanding 3606 `SUPPORTED_K` to `[2,4,8]`; `live_K_agent_cursor_swarm=true` from estimator \(T=13.28\) or follow-rate \(1.0\) or a single-process for-loop; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint.

## Defect escape named

`live_K_agent_cursor_swarm` from estimator; chat bus shipped as Fluency transport; inventing `pack_context` mode=`eval`; registering `mission`; PEG \(\tau\) retuned; Hess required for emit; `SUPPORTED_K` silently widened; 4008 shipped “while we’re here”; clamp treated as success; 4001–4006 tests red.

## Falsifiers

- New MCP tool or `pack_context` mode (including `mission`)
- Schema fork
- Chat bus / transcript next to Fluency
- PEG \(\tau\) retuned or Hess required for emit
- Live swarm claimed from estimator / fixture / for-loop
- 4008 shipped “while we’re here”
- `SUPPORTED_K` silently expanded
- 4001–4006 tests red

## Stress-test (own design)

1. **Live swarm not available** → fixture/estimator + `live_K_agent_cursor_swarm=false`; do not fake \(K\) clients.
2. **\(p\to 1\)** → PEG misses W6 at \(K=8\); a single Job A agent (\(\Gamma=8.64\)) outperforms the noisy swarm — say so.
3. **Semantic disagreement not at \(H_{\mathrm{node}}\)** (UX copy) — PEG has nothing to gossip; keep a human channel.
4. **A stopwatch on two humans splitting work in a prompt will outperform this harness on a one-file repo** — 4007 earns keep at \(K\ge 2\) restart/monorepo, not homework.
5. **Scoring every quiet evolve / chatting every turn would add \(\Theta(K^2 m)\)**; bound PEG to emitted \(\varepsilon\) (\(\|\mathrm{watch}\|\le 64\), \(p=0.25\)).

## Roadmap (do not execute past 4007)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2a:** WORLD-4003 quotient replay (done).
- **Phase 2b:** WORLD-4004 PEG (done).
- **Phase 3:** WORLD-4005 Team Fluency (done).
- **Phase 3b:** WORLD-4006 optional meaning (done).
- **Phase 4 (this ticket):** eval harness. Gate → 4008 fleet KPI (B1–B8 aggregate; fixture-only cannot `gate_pass`).
- **End-state of the epic:** WORLD-4008 — **not** this PR.

**End-state of 4007 achieved if:** harness compares PEG vs chat vs solo under frozen W6; \(p\to 1\) miss reported; `live_K_agent_cursor_swarm` honest (false unless a timed multi-client run exists); Hamming/PEG/4005/4006/3702 non-regress; additive parse; `mcp_tools_new=0`; catalog 4007=`implemented` and `next_open=WORLD-4008`; notes+evidence; local CI only.

**Not achieved if:** any falsifier above fires.
