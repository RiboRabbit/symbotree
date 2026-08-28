# WORLD-4005 | Team Fluency compiler (K `next_calls` from a 3606 plan)

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4004 (`peg_focus_hints`), WORLD-3606 (`plan_disjoint_assignments`), AGENT-3702 (`compile_mission` / `next_calls[]`)  
**Soft predecessors (not re-litigated):** WORLD-4002 ledger, WORLD-4003 \(\Lambda_{\mathrm{hot}}\) + `never_reland`, AGENT-3715 Job A non-steal / Mut rail, AGENT-3716 `comprehend_known_file`, AGENT-3717/3718 continuation (`--last-reply`)  
**Evidence:** [`WORLD-4005-team-fluency-evidence.json`](./WORLD-4005-team-fluency-evidence.json)

Does **not** implement WORLD-4006 (Hess/NLI), 4007 (live \(K\)-agent swarm wall-clock), 4008 (fleet gate). Does **not** re-implement 4004 PEG emit law, 3606 W6, or 3702 single-agent compiler. Does **not** register an MCP tool named `mission` (`mcp_tools_new=0`).

## Intent

From a WORLD-3606 disjoint-lease plan, compile \(K\) Fluency playbooks so each agent’s `next_calls[]` stay on its own lease (3525 rails), bind PEG `peg_focus_hints` as roam `focus=` FILE hints rather than messages, keep Job A non-steal (3715), and still never register a `mission` MCP tool.

[AI/ML / ADR D7]: mechanism = **playbook compiler** (\(\mathrm{argmin}\,\hat J\) over \(|P|\le 32\)) + **credit assignment** (one lease per agent). Borrowed property: each agent consumes a local instruction tape, not a shared transcript. Engineering: emit \(K\) `MissionReply`s. **We did not implement a multi-agent brain.**

[Out-of-the-Box / ADR D4]: the constraint is the feature. Chat \(C=K(K-1)m\) is quadratic. PEG is linear. Team Fluency must not reintroduce chat as “coordination.” Agents do not message; they follow `next_calls` and roam surprising files.

## Assumptions (true at start)

1. WORLD-4004 shipped on `cursor/world-4004-peg-protocol-3ab4` / PR #332 commit `2e88997`. It was **not** on `origin/main` (`17bbfea` WORLD-4003). This ticket branched from that work so `peg.rs` + `peg_focus_hints` exist.
2. Plane daemon may lag 4004 (`peg_*` absent on plane_checkout vs this PR). Hint-binding is proven on unit tests; live MCP roams a plane-visible source FILE (`mission_compiler.rs`).
3. WORLD-3606 `SUPPORTED_K=[2,4]` is unchanged. A compiler-only \(K=8\) emission exists as a fixture and does **not** call live swarm, does **not** claim `live_K_agent_cursor_swarm`, and does **not** expand 3606 W6.

## Input / output

**Input:** 3606 `PlanResult` (disjoint `AgentAssignment`s) + optional PEG honesty (`peg_focus_hints` FILE paths) + per-agent `MissionGoal`s (or mixed-fixture defaults).

**Output:** \(K\) `MissionReply`-shaped playbooks \(\{agent_id, playbook_id, next_calls[], J\_estimate, stop\_when, focus?, lease_scope, lease_target, \ldots\}\).

Reuse `compile_mission` per agent. Frozen \(J=T+50S+200E\). No second cost model.

First roam/evolve `focus` on a surprising locus is a source FILE from `peg_focus_hints` ∩ that agent’s lease neighborhood when such a hint exists; otherwise 3525 default (land→roam FILE on own continent, or Job A query→edit when `path::name` is known).

## Isolation (B6 / W5 non-regress)

Agent \(i\)’s MUT/edit/surgery targets must lie inside assignment \(i\)’s lease (`locus_covered`). Cross-lease next_calls → structured refuse of **that agent’s tape** (`out_of_lease_next_calls`); do not chat the overlap out.

Overlapping plan still refuse at plan time (3606 + 3605). Empty plan / unsupported \(K\) → structured refuse, `next_calls=[]`.

Cross-tenant: reuse 3605/`tenant_partition`; leakage \(=0\). PEG writes remain lease-gated (4004 law unchanged).

## Job A non-steal (3715 / 3711 — gate of this ticket)

If agent \(i\)’s goal is known `path::name` (e.g. `edit allowlist.rs::from_names`) THEN that agent’s playbook is `locate_edit_known_symbol`, \(\hat J=220\), `land_emitted=false`, `q_tiebreak_applied=false` under default pins.

Teammates landing/roaming their own continents MUST NOT cause agent \(i\) to land-first.

Mut kinds (`parameterized_query`, …) still select `mutate_via_template` \(\hat J=270\); substring “parameterize” must not steal Mut; `heal_off_by_one` must not steal `heal_queue_drain`.

Understand/explain/how-does/use-case/review/compare remain Read (3716 `comprehend_known_file` \(\hat J=80\) when the goal is a source FILE without `::name`).

Job A non-steal (3711 sketch, not reopened): \(p_A=\) `locate_edit_known_symbol`, \(\hat J_A=220\), \(\varepsilon=25\). Band \([220,245]\) is a singleton among Full playbooks \(\Rightarrow \sigma\) cannot displace \(p_A\). Independent hard rule: known \((path,name)\) restores locate_edit even if initiation also matches a cheaper promote/status playbook.

## PEG residuals are focus hints, not messages

Map `peg_focus_hints` → roam/evolve `focus` FILE paths on the surprising agent’s tape. Do not serialize a team transcript into `next_calls`. `chat_used=false`. `mcp_tools_new=0`. Pointer-only PEG (4004) is enough to hint; do not re-append \(\varepsilon\).

## Follow-rate (epic metric)

\[
\mathrm{mean}_i\bigl(\mathrm{issued\_in\_order}_i / |next\_calls_i|\bigr) \ge 0.95
\]

on the fixture team goals, `LOAD=0`. No closed-form proof that \(0.95\) is information-theoretically optimal. Substitute: scripted eval on frozen fixtures (same pattern as 3702 land-skip \(=1.0\) / first-call \(\ge 0.95\)). Mixed fixture is **not** all-Job-A: Job A + `explore_unknown_crate` on disjoint continents + one PEG focus hint (K=4 also adds comprehend-known-file + Mut).

Do **not** claim live Cursor \(K\)-agent follow-rate. Fixture only.

## Honesty fields (additive)

Team-compile reply: `team_k`, `team_agent_id`, `peg_focus_bound`, `chat_used=false`, `mcp_tools_new=0`, `job_a_non_steal`, `land_emitted`, `follow_rate`, `never_reland`, `b5_live_swarm_claimed=false`.

Old single-agent `compile_mission` replies without `team_*` still parse. WorldCommit v1 without `team_*` still loads (no `deny_unknown_fields`; extra keys ignored). Schema id stays `symbotree-world-commit-v1`.

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| Plan (reuse 3606) | \(O(C\log C)\) sort + \(O(K^2)\) overlap; \(K\le 4\) on the 3606 fixture | unchanged |
| Compile \(K\) missions | \(O(K\cdot\|P\|)\) with \(\|P\|\le 32\) | not \(O(N)\) corpus |
| Bind PEG hints | \(O(\|\mathrm{hints}\|\cdot K)\); \(\|\mathrm{hints}\|\le 64\) | 4004 watch cap |
| Chat (forbidden) | \(\Theta(K^2 m)\), \(m=400\) | \(K=8\): 22400 vs PEG expected 640 |
| Space | \(O(K)\) playbook replies in RAM | disk remains 4002 ledger \(O(E)\) |

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | \(K\in\{2,4\}\): plan → exactly \(K\) playbooks; non-empty `next_calls` on ok plans; follow-rate \(\ge 0.95\); `b5_live_swarm_claimed=false` | unit |
| A2 | PEG hint in agent-2 lease → that agent roam `focus=` FILE; agent-1 Job A not a chat blob; `chat_used=false` | unit |
| A3 | No hint / quiet PEG: compile succeeds; 3525 defaults on own lease | unit |
| A4 | Job A non-steal: `locate_edit` \(\hat J=220\), `land_emitted=false`, `q_tiebreak_applied=false` while teammate lands | unit |
| A5 | Mut: `parameterized_query` → `mutate_via_template` 270; substring “parameterize” does not; `heal_off_by_one` \(\ne\) drain | unit |
| A6 | Comprehend-known-file: source FILE without `::name` → Ĵ=80, no land | unit |
| A7 | Overlapping plan → refuse; `next_calls=[]`; no chat | unit |
| A8 | Cross-tenant assignment / PEG pull → refuse; leakage \(=0\) | unit |
| A9 | Out-of-lease edit/surgery → refuse that tape; do not emit the steal | unit |
| A10 | Continuation per-agent: bind hash+node_id; `same_payload_retry`; `named_miss` comprehends the file | unit |
| A11 | Old `compile_mission` / WorldCommit v1 without `team_*` still parse | unit |
| A12 | 4004 PEG emit law unchanged; `chat_used=false`; `predict_all` refused | unit |
| A13 | 3606 `SUPPORTED_K=[2,4]`; compiler-only K=8 is not W6 | unit |
| A14 | 3702 land-skip; `mission` still unregistered | unit |
| A15 | \(p\to 1\): PEG \(K=8\) \(T=17.12>16.67\); team Fluency does not switch to chat | unit |

## Live reconfirm (private-plane; same honesty as WORLD-4004)

`world_id` / `session_id` = `world-4005-team`. Fluency: explore playbook land (`budget_tokens\ge 3600`) → roam a plane-visible source FILE actually changed (`crates/symbotree-daemon/src/mission_compiler.rs`) → evolve `never_reland`. Job A live smoke: compile `edit allowlist.rs::from_names` as one agent in a K=2 team → `query_ast_node` then `pack_context` edit, no land.

New file `team_fluency.rs` would session-cache-miss under `allowlist=[.symbotree/**,artifacts/**]`; roam used already-indexed `mission_compiler.rs`. Do not invent a mode.

Plane `origin/main` on this run = `9c839313` with `peg_*` present (4004 on plane_checkout). Workspace started from 4004 `2e88997` because local `origin/main` at start was still `17bbfea` (4003). Quiet evolve: `peg_emitted=0`. Do **not** claim a live 8-agent swarm.

| Field | Value |
|---|---|
| LAND_tokens | 592 |
| clamped | false |
| context_loss | false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/mission_compiler.rs` (hit; new `team_fluency.rs` not roamed) |
| roam horizon_tokens | 3 |
| H(S) land → roam → evolve | `68ebdf19…bc55` unchanged |
| evolve added | 0 |
| lambda_hot_* on plane | present |
| peg_* present on plane | **true** (plane tip `9c839313`; `peg_emitted=0` quiet) |
| team compile K=2 | agent-1 `locate_edit` Ĵ=220 `land_emitted=false`; agent-2 explore PEG `focus=crates/symbotree-decoder/src/lib.rs`; follow-rate 1.0 |
| Job A live | `query_ast_node` `from_names` node_id=599 then `pack_context` edit; no land |
| mcp_tools_new | 0 |
| mission in MCP list | false |
| cal_gate | passed (`57319b31…e740`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| sticky e4_fs_stitch | `absent_single_host_poc` |
| live_K_agent_cursor_swarm | **false** |

## Non-goals (honored)

New MCP tool / `pack_context` mode (`team`, `fluency`, `peg`, `gossip`, `chat`, `engram`, `replay`, `mission`, …); schema fork; Hess/NLI; live swarm wall-clock; L5 auto-merge; maturity overwrite; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; chat/transcript bus; stealing Job A; registering `mission` on public Cloud Run; claiming biological fidelity; fixture-only live swarm claim.

## Defect escape named

Team compiler that broadcasts a transcript because “the team needs context”; Job A stolen by a teammate’s land; out-of-lease next_calls allowed “so the swarm can help”; mission MCP registered “just for the team”; `live_K_agent_cursor_swarm` claimed from fixture follow-rate; clamp treated as success; 3606 overlap refuse weakened.

## Falsifiers

- New MCP tool or `pack_context` mode (including `mission`)
- Schema fork
- Chat bus / team transcript
- Job A stolen
- Overlapping write / out-of-lease next_calls allowed so “the swarm can help”
- PEG emit law retuned or \(\tau\) aliased to 3511
- Replay re-lands
- Live swarm wall-clock claimed
- Hess / fleet gate / 4007 eval shipped “while we’re here”
- 4001, 4002, 4003, 4004, 3606, or 3702 tests red

## Stress-test (own design)

1. **\(K\) grows but work is one continent:** 3606 `insufficient_continents` / a single Job A Fluency agent (\(\Gamma=8.64\)) beats the team — WORLD-3606 already said this; 4005 does not repeal it.
2. **\(p\to 1\)** (every site surprising) makes PEG miss W6 at \(K=8\) (\(T=17.12>16.67\)). Compiling 8 playbooks does not fix bandwidth.
3. **A semantic disagreement is not localized to an \(H_{\mathrm{node}}\)** (product intent, UX copy) — PEG has no hint; Fluency has no site; keep a human channel; do not force stigmergy.
4. **3606 `SUPPORTED_K=[2,4]` but someone wants \(K=8\) live** — that is WORLD-4007; do not fake it. Compiler-only K=8 is labeled `compiler_k8_not_3606_w6`.
5. **Where a simpler approach wins:** \(K\) independent `compile_mission` invocations by a human who already split the work in the prompt — 4005 earns keep when the split is the 3606 plan plus PEG focus, not when the user typed two disjoint Job A goals.

## Roadmap (do not execute past 4005)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2a:** WORLD-4003 quotient replay (done).
- **Phase 2b:** WORLD-4004 PEG (done).
- **Phase 3 (this ticket):** Team Fluency compiler. Gate → 4006 Hess/NLI (optional lag) and 4007 eval (first allowed live-swarm claim).
- **End-state:** WORLD-4008 fleet gate — **not** this PR.

**End-state of 4005 achieved if:** \(K\in\{2,4\}\) team compile emits \(K\) tapes from a 3606 disjoint plan; PEG hints become `focus=` FILE; `chat_used=false`; Job A non-steal \(\hat J=220\) `land_emitted=false`; fixture follow-rate \(\ge 0.95\); out-of-lease / overlapping / cross-tenant refuse; leakage \(=0\); WorldCommit v1 and old `compile_mission` still parse; evolve still `never_reland`; 4004 PEG emit law unchanged; `mcp_tools_new=0`; mission MCP unregistered; catalog 4005=`implemented` and `next_open=WORLD-4006`.

**Not achieved if:** any falsifier above fires.
