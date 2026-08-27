# UNIFY-2403 — shadow soak: live `queries().keep.h_budget` vs Phase 2 token slack

**Status:** implemented (shadow measurement; **production `on_turn` stays Phase 2**; `pagerank` unwired; 2401 freeze stands; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2402 live `WorldState` bind (PR #323 on `origin/main`)
**Does not:** switch production `on_turn` \(h_{\mathrm{budget}}\) off Phase 2 `budget - retained_tokens`; wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM into one CSR; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); persist `pack_turn` on `WorldCommit`; park a successor as `pending`; implement FORA or a QP; invent a token↔node affine map

---

## Assumptions (locked before coding)

1. **2401 freeze stands.** \(\min_f J_f=0.981308<0.99\) on C++ STREAM-304. Do not wire. Do not retry.
2. **2402 bind stands.** Product land+roam+comprehend owns `PackTurnResidual`. Ingest \(\pi_{\mathrm{PR}}\), do not push the STREAM graph.
3. **Two graphs, one type.** WORLD roam and STREAM symbols stay separate `ResidualState` halves.
4. **Phase 2 \(h_{\mathrm{budget}}\) in `on_turn`.** `budget - retained_tokens`. This ticket does **not** switch.
5. **Shadow ≠ switch.** \(u^{(k)}=\texttt{unify\_turn}(\ldots,h^{(k)})\) is a readout. A negative (\(M=0\) or incommensurate units) is a valid merge.
6. **Units may not match.** \(h^{(k)}\) is a node knapsack residual at \(B=n/2\) (unit costs). \(h^{(2)}\) is pack-token slack. Subtracting them without a unit map is a type error.

---

## What is measured

Per pack turn \(t\) with a live `PackTurnResidual` and \(n_{\mathrm{stream}}>0\):

\[
h^{(k)}_t \;=\; \texttt{queries().keep.h\_budget}
\quad\text{(unit costs, \(B=n/2\), stored as `pack_turn_h_budget_keep`)}
\]

\[
h^{(2)}_t \;=\; B_{\mathrm{tokens},t} - R_t
\quad\text{(Phase 2; what `on_turn` already uses)}
\]

Hold \((L_t, \Delta\mathrm{Cov}_t, \mathrm{SMT}_t, V(r)_t)\) at the last production `UnifyInputs`. Let \(u^{(2)}=\texttt{unify\_turn}(\ldots,h^{(2)})\) and \(u^{(k)}=\texttt{unify\_turn}(\ldots,h^{(k)})\) (shadow only).

**production on_turn stays Phase 2**

**pagerank unwired; 2401 freeze stands**

Complexity: one extra \(O(1)\) `unify_turn` plus the \(O(n\log n)\) `queries()` 2402 already runs in `refresh_pack_turn_h_budget`. No second STREAM walk. No AST clone. No production \(h\) swap.

Homeostasis / predictive-processing borrow (named): the shadow is a **prediction-error readout** on the budget barrier (corollary-discharge vs reafference analogue: two already-computed scalars). It is **not** a motor command. Using \(h^{(k)}-h^{(2)}\) as \(\Delta\theta\) would couple IB keep-set size to roam load.

---

## Honesty JSON (existing `payload["pack_turn"]`; no new MCP tool)

Sibling keys (in addition to 2402 `stream_n` / `roam_n` / `h_budget_keep` / `pagerank_unwired`):

| Key | Meaning |
|---|---|
| `h_budget_phase2` | \(h^{(2)}=B_{\mathrm{tokens}}-R\) from last production `UnifyInputs` |
| `unify_mode_phase2` | \(u^{(2)}\) mode (`fast` / `threshold_up` / `shedding` / `roam_only`) |
| `unify_mode_shadow_keep` | \(u^{(k)}\) mode; `null` when `h_budget_keep` is `None` (\(n_{\mathrm{stream}}=0\)) |
| `h_budget_units` | `incommensurate_nodes_vs_tokens` |
| `units_commensurate` | always `false` |

Lifetime (product paths, not a reconstructed helper):

| Event | Object | Notes |
|---|---|---|
| land-only | `None` | no `pack_turn` stamp |
| land+roam (no comprehend) | present | `stream_n=0`, `roam_n=14`, `h_budget_keep=null`, `kernel=forward_push` |
| land+comprehend (no roam) | present | `stream_n=1951`, STREAM \(r=0\), `roam_n=0`, \(\theta=80\) |
| evolve | `None` | cleared; \(\pi_{\mathrm{PR}}\) stale after \(\Delta\) |

---

## Measured r00 soak (`samples/benchmark/r00_payments_ledger/main.cpp`)

Product `pack_context_land` + `pack_context_roam` + `pack_context_comprehend`. STREAM-304 subset: one extra comprehend of `r03_inventory_svc/main.py` on the same world (cheap; no second land).

| Fixture | \(n_{\mathrm{stream}}\) | \(n_{\mathrm{roam}}\) | \(h^{(2)}\) (tokens) | \(h^{(k)}\) (nodes) | \(u^{(2)}\) | \(u^{(k)}\) | mismatch | units commensurate |
|---|---|---|---|---|---|---|---|---|
| r00 `main.cpp` | 1951 | 14 | 4576 | 0.5 | `fast` | `fast` | 0 | **no** |
| r03 `main.py` | 1771 | 14 | 4576 | 0.5 | `fast` | `fast` | 0 | **no** |

**Mismatch count \(M=0\).**

**Units are incommensurate.** \(B_{\mathrm{keep}}=n/2\) (r00: \(1951/2=975.5\) nodes, unit costs; greedy keep leaves remainder \(0.5\)). Phase 2 \(B\) is the pack token budget; measured \(h^{(2)}=4576=B_{\mathrm{tokens}}-R\) from the last roam `on_turn` (comprehend does not re-run the ladder). A closed-form that \(M=0\) always is **not** tractable without a unit map. On this soak both barriers are \(\ge 0\) and load \(\le \tau_L\), so the \(h<0\) branch of `unify_turn` is not taken — \(M=0\) is **not** evidence that the scalars are interchangeable.

**Freeze: keep Phase 2.** Do not switch. (Phase 4 QP precedent.)

Test: `world::tests::unify_2403_h_budget_shadow_vs_phase2_on_r00`.

---

## Mathematical claim

Let \(u^{(2)}\) be production `unify_turn` under Phase 2 \(h^{(2)}\). Let \(u^{(k)}\) be the same call with only the budget barrier replaced by \(h^{(k)}\) (shadow). Then:

- **Identity of production:** this ticket does not change \(u^{(2)}\). Proof: `mapped_unify_inputs` still sets `h_budget: (budget as f64) - (self.retained_tokens as f64)`; `on_turn` still calls `unify_turn(&inputs)` with that value; 2402 + Phase 2 tests remain green; soak \(u^{(2)}\) column bit-matches session `control_mode`.
- **Shadow comparison:** \(M=\sum_t \mathbf{1}[u^{(2)}_t \neq u^{(k)}_t]=0\) on r00+r03. No claim that \(h^{(k)}\) is a better CBF.
- **Incommensurability:** \(h^{(k)}\in\mathbb{R}_{\mathrm{nodes}}\), \(h^{(2)}\in\mathbb{R}_{\mathrm{tokens}}\). Measured pair on r00: \(0.5\) vs \(4576\). Not a drop-in.

---

## Stress-test

- Uniform-teleport + dangling nodes: STREAM-302 inbound CSR **wins**. Ingest stays 2402. 2401 is the proof (\(J=0.981308\)).
- Feeding live `on_turn` from STREAM `budget_keep_set` looks like unification and will couple keep-set size to roam load. **Leave Phase 2 \(h_{\mathrm{budget}}\).**
- Inventing a token↔node affine map to force \(M=0\) is overfitting (2-parameter fit on one fixture). Not shipped.
- Persisting `pack_turn` across evolve serves a stale \(\pi_{\mathrm{PR}}\). Clear on evolve stays.
- **Simpler approach that outperforms a fancy switch:** keep Phase 2 `budget - retained_tokens` forever and only log \(h^{(k)}\). \(M=0\) **and** units do not match, so that simpler approach **is** the correct production design.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **459/459** (Phase N/2402 453 + 6 `unify_2403_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0.005` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 2 changed Rust files (`homeostasis.rs`, `world.rs`). MCP `run_sast_scan` on the same two: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / 3 / 4 / N / STREAM freeze / 2401 / 2402 still hold:

| Claim | Measured | Test |
|---|---|---|
| Lifetime bind | land-only `None`; roam-only `stream_n=0` / keep `None` / `roam_n=14`; comprehend-only `stream_n=1951` / `roam_n=0`; evolve clears | `unify_2403_*` lifetime tests |
| Shadow table | r00 \(h^{(2)}=4576\), \(h^{(k)}=0.5\), both `fast`, \(M=0\), units incommensurate | `unify_2403_h_budget_shadow_vs_phase2_on_r00` |
| Production identity | `on_turn` still Phase 2; shadow does not write `control_mode` | ladder tests + `unify_2403_shadow_unify_keep_does_not_mutate_control_mode` |
| Live bind | r00 land+roam+comprehend still green | `unify_2402_worldstate_holds_pack_turn_residual_after_land_roam_comprehend` |
| Freeze table | 10 rows; \(\min J=0.981308\); `pagerank` unwired | `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304` |
| STREAM-302 freeze | dense-vs-HashMap equality green | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| `pagerank` unwired | no `forward_push` / `global_rank` / `ResidualState` in `pagerank` body | `unify_2400_phase_n_pagerank_unwired` |
| Phase 3 IB | \(\theta^\star=80\); default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 4 atlas | hello and benchmark: \(n=14\), `kernel=forward_push` | `unify_2400_phase4_atlas_nm_hello_and_benchmark` |
| Clique inequality | \(n=16\) | `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique` |
| Two-continent fixture | `nodes_touched=8` | `unify_2400_phase4_two_continent_clique_n_below_fora_gate` |
| QP soak | 180 turns, 0 mode mismatches | `unify_2400_phase4_qp_soak_zero_mode_disagreement` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| SMT | `smt_allow=false` ⇒ `refuse_decoder=true` | `unify_turn_smt_is_hard_cbf` |

---

## End-state (falsifiable)

**Achieved iff** the soak table exists, lifetime tests exist, production `on_turn` is still Phase 2, and `pagerank` is unwired. \(M=0\) **or** documented unit-incommensurability both count (negative freeze of the switch).

**Failed if** residual-in-`pagerank` lands; \(\theta\) churned; production \(h\) swapped; graphs smashed; `next_open` stolen; an MCP tool added; `pack_turn` persisted on `WorldCommit`; FORA/QP shipped.
