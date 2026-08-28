# WORLD-4000 Final | Live envelope so BREF `gate_pass` can be true

**Status:** Achieved (Pass D private-plane envelope, 2026-08-28). Product `gate_pass=true` ⇔ `phase_51_complete=true`. Quiet LOAD=0 evolve still stamps `gate_pass=false`.  
**Epic:** WORLD-4000 / Phase 51 Final (not WORLD-4008, not WORLD-4009)  
**Depends on:** WORLD-4008 aggregator (PR #337 `c08f27c`) + Pass C docs (PR #338 `2b6a095`). Does not rebuild PEG, ledger, replay, team Fluency, Hess, or the 4007/4008 algebras.  
**Evidence:** [`WORLD-4000-final-live-envelope-evidence.json`](./WORLD-4000-final-live-envelope-evidence.json)

Does **not** add an MCP tool named `mission` (`mcp_tools_new=0`). Does **not** invent `pack_context` mode=`eval` / `swarm` / `bench` / `gate` / `bref` / `fleet` / `hess` / `nli` / `meaning` / `engram` / `mission` / `chat` / `gossip`. Does **not** retune B4 constants or `PEG_TAU=0`. Does **not** set `live_K_agent_cursor_swarm=true`. Does **not** set L5 `promote_ready=true`. Does **not** invent WORLD-4009. `next_open(51)` stays `None`. WORLD-4008 stays `implemented`.

## Intent

Produce honest non-fixture (documented live / private-plane) evidence for required B1–B8 so `evaluate_bref_gate` may set `gate_pass=true` under WORLD-3405 — without retuning PEG/W6, without a chat bus, without a new MCP tool, and without claiming a live swarm or neural NLI that did not run.

[Applied Mathematician]: conjunction, not a mean.

\[
\mathrm{gate\_pass}\iff
\begin{aligned}
&\text{required }B_i\text{ pass on non-fixture (or documented live/private-plane) evidence}\\
&\land\ \text{optional }B_i\text{ (B7 neural, B5 live swarm) pass OR honest quarantine}\\
&\land\ \mathrm{mcp\_tools\_new}=0\ \land\ \text{maturity pin ok}\ \land\ \mathrm{false\_promote}=0\ \land\ \lnot\mathrm{promote\_ready}\\
&\land\ \mathrm{measurement\_kind}\neq\mathrm{fixture\_only}\ \text{as the sole basis}
\end{aligned}
\]

`phase_51_complete` \(\iff\) `gate_pass`.

[Cognitive Neuroscientist]: homeostasis / fail-closed promotion — quiet evolve under LOAD=0 must not raise the ready set-point. Working-memory capacity is already \(B=8000\).

[AI/ML]: evaluator, not training. No online fit of \(p\), \(\tau\), W6 \(0.6\), or Hess. Optional B5 live swarm and B7 neural NLI stay quarantined.

[Out-of-the-Box]: constraint is the feature. Quiet evolve without this envelope stays `gate_pass=false`. The only new information is the live apply.

[Algorithmic Master]: reuse `evaluate_bref_gate` \(O(|B|)\), \(|B|=8\). Append \(O(1)\) amortized. PEG decide \(O(1)\). Never \(\Theta(N)\) dump. Never \(\Theta(K^2 m)\) chat.

## Assumptions (still true 2026-08-28)

1. `origin/main` at branch time includes PR #337 (`c08f27c`, library) and PR #338 (`2b6a095`, Pass C docs).
2. Catalog: WORLD-4001..4008 = `implemented`. `next_open(51)=None`. WORLD-4009 absent.
3. LOAD=0 CI / estimator \(T_{\mathrm{PEG}}(K=8,p=0.25)=13.28\) / quiet evolve ⇒ `measurement_kind=fixture_only` ⇒ `gate_pass=false`. Law, not a bug. `load0_gate()` stays false after this ticket.
4. `live_K_agent_cursor_swarm=false`. Neural NLI unshipped. Hess is not a PEG emit predicate.
5. \(p\to 1\) PEG \(K=8\) \(T=17.12\) miss reported; chat \(K=8\) \(T=56.8\) fail; \(\Gamma=8.64\) is a \(J\)-ratio; W6 \(16.67\) is work-unit \(\mathrm{solo}/(0.6K)=10/0.6\). Do not mix.
6. `SUPPORTED_K=[2,4]`. Compiler \(K=8\) is `compiler_k8_not_3606_w6`, not live.
7. No MCP tool named `mission`. Maturity pin sha256 `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` unchanged.
8. Plane checkout for this Pass D: tip `c08f27c` (4008 library). Workspace/`origin/main` also has PR #338 docs (`2b6a095`). Plane `lag_kind=none` vs its `origin/main=c08f27c`. Document as **docs #338 may lag the plane daemon**, not “MCP down.”
9. `promote_ready=false`. Do not auto-merge `main`. `synthetic_live_proven` remains UNIT-ONLY (`eval_kind=live_swarm` without timed clients).

## What flipped `measurement_kind` off `fixture_only`

Traced via `query_ast_node(name=evaluate_bref_gate)` then edit-pack (`hash=a630bec1…`, `node_id=3787`) and `measurement_kind` (`hash=0384952d…`, `node_id=1341`):

- `fixture_only && !live_envelope_present` → `fixture_only`
- `live_envelope_present && !fixture_only` → **`live`**
- both true → `mixed`
- neither → `documented_non_fixture` (still refuses: `fixture_only_refuse = fixture_only || !live_envelope_present`)

`gate_pass` also requires required Bi pass, optional pass-or-quarantine, honesty (`mcp_tools_new=0`, maturity pin, `false_promote=0`, `!promote_ready`, `!chat_used`, `!world_4009_invented`), and `measurement_kind ≠ fixture_only`.

Product constructor: `BrefGateInput::private_plane_live_envelope()` — `fixture_only=false`, `live_envelope_present=true`, `eval_kind=estimator`, `live_K=false`. Quiet `attach_bref_gate_quiet` still `or_insert`s `gate_pass=false` / `measurement_kind=fixture_only`. LOAD=0 CI must not emit the product constructor.

## Frozen KPI targets (not retuned)

| # | Target | Pass D |
|---|--------|--------|
| B1 | \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B=8000\); `dump_calls_at_B\approx 26.76>1`; hub-hot pin \(8320>8000\) visible | land `LAND_tokens=1712`; evolve `lambda_hot_fits_B=true` (5120); `hub_hot_fits_B=false` (`hub_hot_tokens=8960` at 14 loci; pin 8320 still visible) |
| B2 | lease-admitted apply appends one \(\varepsilon\); dry_run appends 0 | apply `engram_appended=true` seq=1; dry_run `engram_reason=dry_run` |
| B3 | live \(\|\varepsilon\|\le 80\); \(\ge 4\times\) smaller than \(m=400\) | `engram_summary_tokens=19` (`approx_cl100k_offline`) |
| B4 | \(320/4800\), \(640/22400\); \(p=0.25,s=4,e=80,m=400,\tau=0\) | estimator unchanged |
| B5 | \(K\le 4\) W6; \(K=8\) \(T=13.28\le 16.67\) estimator. Live only if timed | estimator pass; **optional_quarantine**; `live_K=false` |
| B6 | lease-violation refuse 100%; leakage \(=0\) | empty_lease_set refuse then overlap `no_covering_write_lease`; leakage=0 |
| B7 | schema-valid \(\varepsilon\); neural unshipped | schema `symbotree-world-commit-v1`; **optional_quarantine** neural |
| B8 | `mcp_tools_new=0`; pack_context off autonomy-edge; maturity pin; no 4009 | inventory 0; pin unchanged; `GetDynamicTools ^mission$` empty |

`optional_quarantine; ceiling=timed_K_swarm|neural_nli; upgrade=run_it_or_keep_false`

## Complexity

| Op | Bound |
|----|-------|
| Aggregate (reused) | \(O(\|B\|)\), \(\|B\|=8\) |
| Append (reused) | \(O(1)\) amortized |
| PEG decide (reused, quiet) | \(O(1)\); this evolve `peg_emitted=0` |
| Chat (forbidden) | \(\Theta(K^2 m)\); `chat_used=false` |

No closed-form proof that \(0.6\) or \(\tau=0\) is information-theoretically optimal. Substitute: frozen constants + this live envelope + 3405.

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| Phase 0 | `bref_fleet_gate.rs` `bytes_source=plane_checkout`; `load0_gate().gate_pass==false` | MCP comprehend + unit |
| Phase 1 | admitted=appended=1; \(\|\varepsilon\|\le 80\); dry_run=0; overlap refuse | live MCP surgery |
| Phase 2 | `lambda_hot_fits_B`; `mcp_tools_new=0`; leakage=0; `never_reland`; hub-hot \(>B\) reported | land + evolve |
| Phase 3 | skip live swarm | `live_K=false`; `eval_kind=estimator` |
| Phase 4 | skip neural | `nli_backend=unshipped`; Hess not PEG emit |
| Phase 5 | product `gate_pass` from `private_plane_live_envelope`; quiet evolve stays false | bin + evolve payload |

## Live reconfirm (Cursor private-plane)

`world_id` / `session_id` = `world-4000-final-live`. Fluency: compile locally. Job A locate used `query_ast_node`→edit-pack (no land on known `path::name`). Pass D land/roam/evolve used the frozen world id (compiler `resume_null_delta` offered `mission-3702`; refused).

| Field | Value |
|---|---|
| Cursor MCP `symbotree-private-plane` | **ready** |
| bytes_source | `plane_checkout` |
| plane tip | `c08f27c` (PR #337 library) |
| workspace / fetched `origin/main` | `2b6a095` (PR #338 docs) |
| lag_kind (plane compare) | **none** vs plane `origin/main=c08f27c`; docs #338 may lag daemon |
| daemon file_count | 87 |
| LAND_tokens | 1712 (`LAND_base=1718`) |
| clamped / context_loss | false / false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/bref_fleet_gate.rs` (PPR patch hit, 99 stream tokens) |
| H(S) land | `5f56941b…8af5` |
| H(S) roam → evolve | `359b2bed…8551` null-delta |
| evolve added | 0 |
| peg_emitted / peg_tau | 0 / 0 (quiet) |
| dry_run append | 0 (`engram_reason=dry_run`) |
| lease-admitted apply | `applied=1` `persisted=true` `engram_appended=true` seq=1 `\|\varepsilon\|=19` source_bytes=0 |
| empty_lease_set refuse | before lease JSON add; leakage=0 |
| overlap refuse | `agent-B-overlap` `no_covering_write_lease`; leakage=0 |
| mcp_tools_new | 0 |
| mission in MCP list | false |
| pack_context modes invented | false |
| cal_gate | passed (`57319b31…e740`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| promote_ready | **false** |
| live_K_agent_cursor_swarm | **false** |
| eval_kind (product) | estimator |
| eval_kind (quiet evolve) | fixture |
| gate_pass (quiet evolve) | **false** |
| gate_pass (product envelope) | **true** |
| phase_51_complete (product) | **true** |
| measurement_kind (product) | `live` |

Quiet evolve `gate_pass=false` is the 3405 fail-closed stamp (`attach_bref_gate_quiet`). Product `gate_pass=true` is `evaluate_bref_gate(private_plane_live_envelope())` after the live apply — bit-identical with this evidence JSON’s top-level `gate_pass`. Do not treat quiet evolve as the product row.

## Non-goals (honored)

New MCP tool / `pack_context` mode; schema fork; chat bus; PEG \(\tau\) retuned; Hess required for emit; neural ECE; `SUPPORTED_K` silently widened; WORLD-4009; 3608 overwritten; L5 auto-merge; `SYMBOTREE_ALLOW_TOOLS=all` on public; `gate_pass=true` from estimator/`synthetic_live_proven`/LOAD=0 alone.

## Defect escape named

`gate_pass` from fixture-only; live swarm claimed from estimator; averaging B1–B8; aliasing B to W; inventing `mission` / mode=`gate`; WORLD-4009; silent maturity overwrite; `phase_51_complete=true` while product `gate_pass=false`; quiet evolve `gate_pass=false` papered over as Complete without the live apply.

## Falsifiers

- New MCP tool or `pack_context` mode (including `mission`)
- Schema fork
- Chat bus
- PEG \(\tau\) retuned or Hess required for emit
- `gate_pass=true` from fixtures / estimator \(T=13.28\) / `synthetic_live_proven` as the product row
- Live swarm claimed from fixture
- 3608 overwritten
- WORLD-4009 invented
- `phase_51_complete=true` while product `gate_pass=false`
- 4008 A1–A14 red
- L5 `promote_ready=true`

## Stress-test (own design)

1. Fixture-only green Bi + quiet `gate_pass=false` remains honest for LOAD=0 CI. This ticket does not change `load0_gate()`.
2. Averaging B1–B8 would hide chat-\(K=8\) / \(p\to 1\) miss — conjunction only.
3. Live apply is the only new information; no second aggregator.
4. `gate_pass` must not imply “every repo should run \(K=8\) PEG.”
5. Optional neural / live swarm: quarantine, do not block required rows, do not claim ECE or `live_K`.
6. Scales badly: \(p\to 1\) ⇒ \(T=17.12>16.67\); a single Job A (\(\Gamma=8.64\)) beats a noisy swarm. Live miss stays reported.
7. Simpler wins: if lease-apply had failed, this notes file would keep `gate_pass=false`. It did not fail.

## Roadmap (Final; no WORLD-4009)

- **Phase 0–5 of 4001–4008:** done (aggregator fail-closed).
- **Final (this ticket):** live envelope. End-state of WORLD-4000 achieved **iff** product `gate_pass=true` under the conjunction — now true on this envelope.
- **No Phase 6 child. Do not invent WORLD-4009.**
