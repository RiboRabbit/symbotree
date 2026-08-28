# WORLD-4008 | BREF fleet KPI gate (B1–B8)

**Status:** Implemented (aggregator + tests + notes). **Phase 51 is not Complete:** `gate_pass=false` under WORLD-3405 (fixture-only / LOAD=0 / estimator \(T=13.28\) is not a live fleet arrival).  
**Epic:** WORLD-4000 / Phase 51 (last child; do not invent WORLD-4009)  
**Depends on:** WORLD-4003, WORLD-4004, WORLD-4005 (required). WORLD-4006 / WORLD-4007 optional with honesty.  
**Soft predecessors (not re-litigated):** WORLD-4002 ledger, WORLD-3605/3606, AGENT-3702, WORLD-3405 fixture-only refuse, WORLD-3608 W1–W8 pattern only  
**Evidence:** [`WORLD-4008-bref-fleet-gate-evidence.json`](./WORLD-4008-bref-fleet-gate-evidence.json)

Does **not** re-implement PEG emit, ledger append, replay, team compile, Hess, or the 4007 eval algebra. Does **not** overwrite `fleet_kpi_gate.rs` (that is WORLD-3608 W1–W8). Does **not** register an MCP tool named `mission` (`mcp_tools_new=0`). Does **not** invent `pack_context` mode=`eval` / `swarm` / `bench` / `gate` / `bref` / `fleet` / `hess` / `nli` / `meaning` / `engram` / `mission` / `chat` / `gossip`. Does **not** retune B4 constants or `PEG_TAU=0`. Does **not** set `live_K_agent_cursor_swarm=true` from estimator/fixture. Does **not** set L5 `promote_ready=true`.

## Intent

Aggregate B1–B8 into one honest `gate_pass` for the BREF epic, fail-closed under WORLD-3405 so LOAD=0 fixtures cannot declare the fleet arrived, with 4006/4007 optional lag labeled rather than silently required or silently skipped.

[Cognitive Neuroscientist]: mechanism = **homeostasis / fail-closed promotion** (do not raise a “ready” set-point from a lab fixture) + **working-memory capacity** already encoded as \(B\). Borrowed property: a gate that cannot be gamed by scoring the training set. We did not implement a brainstem.

[AI/ML]: this is an *evaluator*, not training. No online fit of \(p\), \(\tau\), W6 \(0.6\), or Hess. Optional B7 (neural NLI) and optional B5 live swarm quarantine rather than red-fail the required rows when honesty fields are correct.

[Applied Mathematician]: `gate_pass` is a **conjunction**, not a mean. Averaging Bi scores would let a chat-\(K=8\) fail hide behind B4.

[Out-of-the-Box]: the constraint is the feature. If evidence is fixture-only, `gate_pass=false` is the correct product outcome. Shipping the aggregator + honest Bi rows is DONE even if `gate_pass` stays false.

## Assumptions (true at start)

1. WORLD-4007 shipped on `origin/main` as merge of PR #336 / `580e6cd` (library `k_agent_eval.rs`; commit `b74ca45`). WORLD-4006 on main as merge of PR #334 / `e89ac8a` (docs reconfirm `06cb6b2` / PR #335).
2. WORLD-4004 PEG, 4005 team Fluency, 4003 replay, 4002 ledger are on main.
3. 4007 honesty: `live_K_agent_cursor_swarm=false`; `eval_kind=fixture|estimator`; \(p\to 1\) PEG \(K=8\) \(T=17.12\) miss reported; \(\Gamma=8.64\) is a \(J\)-ratio, W6 \(16.67\) is work-unit \(\mathrm{solo}/(0.6K)=10/0.6\) — do not mix (\(8.64/(0.6\cdot 8)=1.8\) is not the bound).
4. Neural NLI still unshipped. 3606 `SUPPORTED_K=[2,4]`. Compiler \(K=8\) is `compiler_k8_not_3606_w6`, not live.
5. **This ticket may ship `gate_pass=false`.** Claiming `gate_pass=true` from LOAD=0 / estimator \(T=13.28\) / `live_K=false` is NOT DONE.

## Input / output

**Input:** `BrefGateInput` (fixture_only, live envelope, live_K, eval_kind, promote_ready, mcp_tools_new, maturity, neural/hess honesty).

**Output:** additive honesty `{gate_pass, measurement_kind, b1..b8 rows, required_vs_optional, live_K_agent_cursor_swarm, eval_kind, mcp_tools_new=0, chat_used=false, phase_51_complete}` with schema id still `symbotree-world-commit-v1`.

Library: `crates/symbotree-daemon/src/bref_fleet_gate.rs` (`evaluate_bref_gate`, `load0_gate`, `attach_bref_gate`). Thin bin `symbotree-bref-fleet-gate` (not an MCP tool). Python mirror: `python/symbotree_orchestrator/symbotree_orchestrator/bref_fleet_gate.py`.

Reuses `peg::c_peg_expected` / `c_chat`, `k_agent_eval::evaluate` / `live_swarm_honest`, `engram_replay` \(\Lambda_{\mathrm{hot}}\) pins, `engram_ledger::SUMMARY_TOKEN_CAP`, `engram_meaning::NLI_BACKEND`, `fleet_kpi_gate::pack_context_off_autonomy_edge` (helper only — not the W-vector).

## `gate_pass` law (WORLD-3405)

\[
\mathrm{gate\_pass}\iff
\begin{aligned}
&\text{required } B_i\text{ pass on non-fixture (or documented live/private-plane) evidence}\\
&\land\ \text{optional } B_i\text{ (B7 neural, B5 live swarm) pass OR quarantine with honesty}\\
&\land\ \mathrm{mcp\_tools\_new}=0\ \land\ \text{maturity pin ok}\ \land\ \mathrm{false\_promote\_to\_main}=0\\
&\land\ \mathrm{measurement\_kind}\neq\mathrm{fixture\_only}\ \text{as the sole basis}
\end{aligned}
\]

`phase_51_complete` \(\iff\) `gate_pass`. Catalog `WORLD-4008=implemented` when the aggregator ships; epic Complete only if `gate_pass=true`.

Fixture-only / LOAD=0 closed form / estimator \(T=13.28\) \(\Rightarrow\) `gate_pass=false`. 4007 `live_K=false` is not a B5 live pass; B5 estimator row may still be “expected-under-model” with `eval_kind=estimator`. `promote_ready` remains false for L5.

## Frozen KPI targets (epic §3)

| # | Metric | Today (LOAD=0) |
|---|--------|----------------|
| B1 | \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B=8000\); `dump_calls_at_B\approx 26.76>1` | pass (fixture/estimator pin) |
| B2 | lease-admitted apply appends one engram; 100% on 4002 fixture | pass (fixture) |
| B3 | mean \(\|\varepsilon\|\le 80\); \(\ge 4\times\) smaller than \(m=400\) | pass (cap) |
| B4 | \(\mathbb{E}[C_{\mathrm{PEG}}]/C_{\mathrm{chat}}\le 1/K\) for \(K\in\{4,8\}\); \(320/4800\), \(640/22400\) | pass (estimator) |
| B5 | \(K\le 4\) W6; \(K=8\) PEG \(T=13.28\le 16.67\) estimator. Live only if `live_K=true` | estimator pass; live quarantined |
| B6 | W5 non-regress; lease-violation refuse 100%; leakage \(=0\) | pass (library law; tests reconfirm) |
| B7 | schema valid; Hess/NLI optional lag; neural unshipped not claimed | schema pass; neural quarantined |
| B8 | `mcp_tools_new=0`; pack_context off autonomy-edge; maturity pin | pass (inventory) |

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| Aggregate | \(O(\|B\|)\), \(\|B\|=8\) | fixed checklist |
| Allowlist scan | \(O(\|E\|)\) | B8 |
| PEG decide (reused) | \(O(1)\) | 4004 |
| Team compile (reused, not on LOAD=0 default) | \(O(K\cdot\|P\|)\), \(\|P\|\le 32\) | 4005 |
| Eval closed form (reused) | \(O(1)\) per (arm, \(K\)) | 4007 |
| Chat (forbidden product) | \(\Theta(K^2 m)\), \(m=400\) | not invoked |

No closed-form proof that \(0.6\) or \(\tau=0\) is information-theoretically optimal. Substitute: frozen fixtures + 3405 fail-closed.

B4: \(640/22400\approx 1/35\le 1/8\). B5 estimator: \(T_{\mathrm{PEG}}(K=8,p=0.25)=13.28\le 16.67\); \(T_{\mathrm{chat}}=56.8\) fail; \(T_{p=1}=17.12\) miss — not hidden.

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | Fixture-only / LOAD=0 \(\Rightarrow\) `gate_pass=false` (3405) | unit |
| A2 | Each required Bi has metric, target, actual, pass, measurement_kind | unit |
| A3 | B5 live false unless `live_K=true`; estimator \(T=13.28\) labeled estimator | unit |
| A4 | B7 optional: exact-hash schema; neural NLI quarantined; Hess not required for PEG | unit |
| A5 | B4/B5 \(p\to 1\) miss visible; `chat_used=false`; no switch to chat | unit |
| A6 | Additive parse: WorldCommit / evolve / `compile_mission` / team / eval without `gate_pass` still parse | unit |
| A7 | 4007 regression: PEG vs chat vs solo; live_K false; \(\Gamma\) vs \(T\) not mixed | unit |
| A8 | 4004 Hamming \(\tau=0\); `predict_all` refused; dry_run no append; quiet `peg_emitted=0` | unit |
| A9 | 4002 dry_run no append; \(\|\varepsilon\|\le 80\); 4003 `never_reland` | unit |
| A10 | 4005 \(K=2\) team compile; Job A \(\hat J=220\) `land_emitted=false`; `mcp_tools_new=0` | unit |
| A11 | 4006 gold admits; hallucinated refuse; Hess not emit predicate | unit |
| A12 | 3606 overlap refuse; `SUPPORTED_K=[2,4]`; 3702 mission MCP unregistered | unit |
| A13 | 3608 W1–W8 still compiles; BREF is a different type/ticket | unit |
| A14 | `promote_ready` false; maturity pin unchanged | unit |

## Catalog honesty

- `WORLD-4008=implemented` (aggregator shipped).
- `phase_51_complete` / epic Complete \(\iff\) `gate_pass=true`.
- Today: `gate_pass=false` \(\Rightarrow\) do **not** claim BREF arrived; Phase 51 is **not** Complete.
- `next_open(51)=None` means no further child ticket (not “Complete”). SUCCESSOR prefix `WORLD-400` already exists. No WORLD-4009.

## Live reconfirm (Cursor private-plane; same honesty as 4007)

`world_id` / `session_id` = `world-4008-bref-gate`. Fluency: compile locally. After each MCP reply, `--last-reply`. Land (`budget_tokens\ge 3600`) → roam a plane-visible source FILE → travel/probe optional → evolve `never_reland`. `mcp_tools_new=0`; no `mission` tool. Local CI only. No GitHub Actions.

`live_K_agent_cursor_swarm=true` **ONLY** if \(K\) Cursor clients were actually timed. This ticket did **not** time them → `false` with `eval_kind=fixture|estimator`.

**Pass D (WORLD-4000 Final, `world-4000-final-live`):** lease-admitted apply + dry_run control + overlap refuse on the same plane. Quiet evolve still stamps `gate_pass=false` / `measurement_kind=fixture_only` (LOAD=0 law). Product `gate_pass=true` is `evaluate_bref_gate(private_plane_live_envelope())` after that envelope — see [`WORLD-4000-final-live-envelope-notes.md`](./WORLD-4000-final-live-envelope-notes.md). Additive `live_mcp.pass_d_*` on this evidence JSON.

**Pass B (pre-deploy, PR #337 not on plane):** tip `580e6cd` (WORLD-4007). Session-staged `bref_fleet_gate.rs` was AGENT-3705 `empty_module` (`greenfield_anchor` only). Evolve lacked `gate_pass` / `phase_51_complete` keys (additive parse). Lag `workspace_ahead_of_plane_on_4008_sources` — not “MCP down.”

**Pass C (this reconfirm, MCP deployed):** plane tip = `origin/main` = `c08f27c` (merge PR #337). `lag_kind=none`. Daemon `file_count=87`. Comprehend `crates/symbotree-daemon/src/bref_fleet_gate.rs` is `bytes_source=plane_checkout`, 6718 raw tokens, **not** the stub. `query_ast_node(name=evaluate_bref_gate)` match_count=1, `node_id=3787`. Quiet evolve stamps `gate_pass=false`, `phase_51_complete=false`, `measurement_kind=fixture_only`. Session write of docs/ is outside plane allowlist (`.symbotree/**`, `artifacts/**`); evidence JSON was surgery-verified then written in the git workspace.

| Field | Value |
|---|---|
| Cursor MCP `symbotree-private-plane` | **ready** |
| bytes_source | `plane_checkout` |
| plane tip | `c08f27c` (PR #337 on `origin/main`) |
| lag_kind | **none** |
| WORLD-4008 on plane | **true** |
| daemon file_count | 87 |
| LAND_tokens | 592 |
| clamped / context_loss | false / false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/bref_fleet_gate.rs` (PPR patch empty; comprehend hit) |
| travel / probe | bootstrap→daemon; `k=1`; `full_dest_dump=false` |
| H(S) land | `68ebdf19…bc55` |
| H(S) travel → evolve | `cef16d76…b2c0` null-delta |
| evolve added | 0 |
| peg_emitted / peg_tau | 0 / 0 (quiet) |
| mcp_tools_new | 0 |
| mission in MCP list | false |
| pack_context modes invented | false |
| cal_gate | passed (`57319b31…e740`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| promote_ready | **false** |
| live_K_agent_cursor_swarm | **false** |
| eval_kind | fixture / estimator (no live swarm timed) |
| gate_pass (product, stamped) | **false** |
| phase_51_complete (stamped) | **false** |
| measurement_kind | `fixture_only` |

## Non-goals (honored)

New MCP tool / `pack_context` mode; schema fork; chat bus; PEG \(\tau\) retuned; Hess required for emit; neural NLI FPR/FNR/ECE claimed; `SUPPORTED_K` silently widened; WORLD-4009 invented; 3608 overwritten; L5 auto-merge; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; `gate_pass=true` from estimator.

## Defect escape named

`gate_pass` from fixture-only; live swarm claimed from estimator; averaging B1–B8; aliasing B to W; inventing `mission` / mode=`gate`; WORLD-4009; silent maturity overwrite; Phase 51 marked Complete while `gate_pass=false`.

## Falsifiers

- New MCP tool or `pack_context` mode (including `mission`)
- Schema fork
- Chat bus / transcript next to Fluency
- PEG \(\tau\) retuned or Hess required for emit
- `gate_pass=true` from fixtures / estimator \(T=13.28\)
- Live swarm claimed from fixture
- 3608 overwritten / W-vector aliased
- WORLD-4009 invented
- `phase_51_complete=true` while `gate_pass=false`
- 4001–4007 tests red
- L5 `promote_ready=true`

## Stress-test (own design)

1. **Fixture-only green Bi rows + `gate_pass=false` is the honest outcome today** (no live swarm). Do not lower the bar so the last ticket can show green.
2. **Averaging B1–B8 would hide chat-\(K=8\) / \(p\to 1\) miss** — conjunction only.
3. **A spreadsheet in the epic already lists B1–B8**; the aggregator earns keep as a regression lock + 3405 refuse, not as new math. A hand checklist is cheaper for one review.
4. **One-file homework still does not need BREF**; `gate_pass` must not imply “every repo should run \(K=8\) PEG.”
5. **Optional B7 neural NLI still unshipped** — quarantine, do not block required B1–B6/B8, do not claim ECE.
6. **Where it scales badly:** if every quiet evolve scored a full tape compile, cost would leave \(O(|B|)\) and pick up \(O(K\cdot|P|)\). Default LOAD=0 path does not compile tapes.
7. **Simpler approach wins:** a markdown table in the epic already enumerates B1–B8. Keep the aggregator for fail-closed CI, not for ceremony.

## Roadmap (this is Phase 5; no Phase 6 child)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2:** WORLD-4003 replay + WORLD-4004 PEG (done).
- **Phase 3:** WORLD-4005 Team Fluency (done).
- **Phase 4:** WORLD-4006 meaning + WORLD-4007 eval (done; optional lag honest).
- **Phase 5 (this ticket):** BREF fleet gate. End-state of WORLD-4000 is achieved **iff** `gate_pass=true` under the conjunction above.
- **No Phase 6 child. Do not invent WORLD-4009.**

**End-state of 4008 (aggregator) achieved if:** B1–B8 aggregator exists; fixture-only cannot set `gate_pass`; 4006/4007 optional lag honest; \(p\to 1\) miss still visible; live_K honest; 3608 W-vector not aliased; Hamming/PEG/4005/4006/4007/3702 non-regress; additive parse; `mcp_tools_new=0`; catalog 4008=`implemented`; `phase_51_complete` matches `gate_pass`; notes+evidence; local CI only.

**End-state of epic WORLD-4000 achieved iff:** `gate_pass=true` under the conjunction. **Not achieved** if `gate_pass=true` from fixtures, or if `gate_pass=false` is papered over as “Complete.”

**Not achieved if:** any falsifier above fires.
