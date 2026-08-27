# UNIFY-2402 — bind `PackTurnResidual` onto live `WorldState`

**Status:** implemented (session plumbing; `pagerank` unwired; 2401 freeze stands; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2401 negative freeze (PR #322 on `origin/main`)
**Does not:** wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM into one CSR; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); switch production `on_turn` \(h_{\mathrm{budget}}\) off Phase 2 `budget - retained_tokens`; park a successor as `pending`; implement FORA or a QP; change roam \(\alpha=0.15\) / \(t=\delta_S\) / empty-focus skip

---

## Assumptions (locked before coding)

1. **2401 freeze stands.** \(\min_f J_f=0.981308<0.99\) on C++ STREAM-304. Do not wire. Do not retry.
2. **Ingest, do not recompute.** STREAM half copies \(\pi_{\mathrm{PR}}\) from the `pagerank` call `rank_symbol_stream_with_asg` already ran (\(O(n)\), \(r=0\)). No second STREAM CSR walk in production.
3. **Two graphs, one type.** `PackTurnResidual { stream, roam, stream_stats, roam_stats }`. Space \(O(n_{\mathrm{stream}}+n_{\mathrm{roam}})\), not \(O(n_{\mathrm{stream}}\cdot n_{\mathrm{roam}})\).
4. **Phase 2 \(h_{\mathrm{budget}}\) in `on_turn`.** `budget - retained_tokens`. Session may store `queries().keep.h_budget` (unit costs, \(B=n/2\)) as honesty only.

---

## What is stored

On `WorldState` (in-memory registry; **not** `WorldCommit`):

| Field | Contents |
|---|---|
| `pack_turn: Option<PackTurnResidual>` | STREAM ingest \(\pi_{\mathrm{PR}}\) (\(r=0\)) + WORLD roam `ResidualState` from `roam_forward_push` |
| `pack_turn_stream_threshold` | Requested STREAM percentile (honesty; default 80) |
| `pack_turn_h_budget_keep` | `queries().keep.h_budget` under unit costs / \(B=n/2\) (honesty / tests) |

**pagerank unwired; 2401 freeze stands.**

Extra RAM: a clone of \(\pi\) that `serialize_ranked_cached` already holds. Bound: \(O(n_{\mathrm{stream}})\) `f64`s (r00: \(n=1951\) ⇒ \(\sim 16\,\mathrm{KiB}\)) plus \(O(n_{\mathrm{roam}})\) (r00: 14). Does not clone the AST.

## When it is filled / cleared

| Event | STREAM half | Roam half |
|---|---|---|
| `land` | cleared (`None` on new `WorldState`) | cleared |
| `roam` (non-skipped push) | kept if present | **filled** from product `ResidualRoamPush.state` |
| `comprehend` with `world_id` + live session | **filled** from last `pagerank` via `take_last_stream_ingest_reserve` | kept if present |
| `evolve` | cleared | cleared (this-turn index; \(\pi_{\mathrm{PR}}\) stale after \(\Delta\)) |
| rehydrate / `install_world_from_commit` | not persisted | not persisted |

**Production read (not a dead `Option`):** roam and comprehend stamp `payload["pack_turn"]` from `peek_pack_turn_honesty` (stream_n / roam_n / kernel / threshold / `pagerank_unwired`). `refresh_pack_turn_h_budget` calls `queries()` on the live object. `on_turn` still uses Phase 2 `budget - retained_tokens`.

## Measured r00 (`samples/benchmark/r00_payments_ledger/main.cpp`)

Product `pack_context_land` + `pack_context_roam` + `pack_context_comprehend` (world_id bound).

| Quantity | Value |
|---|---|
| \(n_{\mathrm{stream}}\) | 1951 |
| \(n_{\mathrm{roam}}\) | 14 |
| STREAM \(r\) | all 0 |
| STREAM `threshold_percentile` | 80 |
| roam `kernel` | `forward_push` |
| query mismatches vs Phase N reconstruction | 0 |

Test: `world::tests::unify_2402_worldstate_holds_pack_turn_residual_after_land_roam_comprehend`.

---

## Mathematical claim

Let \(\pi_{\mathrm{PR}}\) be the STREAM-302 vector already computed on this turn. Let \(\pi_{\mathrm{roam}}\) be the WORLD push already computed on this turn. Define

\[
\texttt{PackTurnResidual}=\bigl(\mathrm{ingest}(\pi_{\mathrm{PR}}),\;\pi_{\mathrm{roam}}\bigr),\qquad r_{\mathrm{stream}}=0.
\]

Then `queries()` is argsort / reverse / `budget_keep_set` / roam top-\(k\) on those two vectors. **Proof of identity:** the live object is a copy of those two states, so `queries()` bit-matches the Phase N reconstruction. No new linear system. No claim that residual is faster than STREAM-302.

**Complexity.** Ingest copy \(O(n_{\mathrm{stream}})\). Store clone of roam state \(O(n_{\mathrm{roam}})\). `queries` stays \(O(n\log n)\) per graph. No new production walk of the STREAM CSR. No second `pagerank`.

---

## Stress-test

- Uniform-teleport + dangling nodes: STREAM-302 inbound CSR **wins**. Ingest; do not push the STREAM graph. 2401 is the proof (\(J=0.981308\)).
- Concatenating hub ids and symbol ids onto one CSR would fail Phase 1 locality **or** STREAM freeze. Two graphs, one type.
- Feeding live `on_turn` from STREAM `budget_keep_set` would couple keep-set size to roam load. Leave Phase 2 \(h_{\mathrm{budget}}\).
- **Simpler approach that would outperform a dead `Option`:** keep reconstructing in tests only (Phase N). This merge ships the bind **because** roam/comprehend honesty and `queries()`-sourced `h_budget_keep` actually read the live field.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **453/453** (Phase N 452 + `unify_2402_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 4 changed Rust files (`platform.rs`, `world.rs`, `lib.rs`, `rank.rs`). MCP `run_sast_scan` on the same four: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / 3 / 4 / N / STREAM freeze / 2401 still hold:

| Claim | Measured | Test |
|---|---|---|
| Live bind | r00 land+roam+comprehend: object present; \(n_{\mathrm{stream}}=1951\); \(n_{\mathrm{roam}}=14\); STREAM \(r=0\); \(\theta=80\); `kernel=forward_push`; 0 query mismatches | `unify_2402_worldstate_holds_pack_turn_residual_after_land_roam_comprehend` |
| Phase N one-state | still green; live roam `reserve` bit-identity vs `roam_forward_push` | `unify_2400_phase_n_one_state_four_queries_on_benchmark` |
| Freeze table | 10 rows; \(\min J=0.981308\); `context_loss=false`; `pagerank` unwired | `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304` |
| STREAM-302 freeze | dense-vs-HashMap equality green | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| Phase N L1 eval | all 10 bound ok | `unify_2400_phase_n_stream_304_l1_certificate_eval` |
| `pagerank` unwired | no `forward_push` / `global_rank` / `ResidualState` in `pagerank` body | `unify_2400_phase_n_pagerank_unwired` |
| Phase 3 IB | \(\theta^\star=80\); default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 4 atlas | hello and benchmark: \(n=14\), `kernel=forward_push` | `unify_2400_phase4_atlas_nm_hello_and_benchmark` |
| Clique inequality | \(n=16\), \(\sqrt{240}/10^{-6}\gg O(256)\) | `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique` |
| Two-continent fixture | \(n=16\), \(m=112\), `nodes_touched=8` | `unify_2400_phase4_two_continent_clique_n_below_fora_gate` |
| QP soak | 180 turns, 0 mode mismatches | `unify_2400_phase4_qp_soak_zero_mode_disagreement` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| SMT | `smt_allow=false` ⇒ `refuse_decoder=true` | `unify_turn_smt_is_hard_cbf` |

---

## End-state (falsifiable)

**Achieved iff** a product land+roam+comprehend leaves `PackTurnResidual` on `WorldState`, `queries()` matches Phase N reconstruction (0 mismatches on r00), local CI is green, and `pagerank` stayed unwired.

**Failed if** residual-in-`pagerank` lands; \(\theta\) churned; graphs smashed; `next_open` stolen; an MCP tool added; production `on_turn` \(h_{\mathrm{budget}}\) left Phase 2.
