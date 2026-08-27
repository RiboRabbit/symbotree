# UNIFY-2401 — residual-in-`pagerank` freeze table (negative result)

**Status:** implemented (negative result: freeze table failed; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2400 Phase 0..N (PR #321 on `origin/main`)
**Does not:** wire residual push into STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); fold Z3 into walk mass; replace Dijkstra travel; change roam graph shape / \(\alpha=0.15\) / \(t=\delta_S\) / empty-focus skip / hub-id membership; park a successor as `pending`; implement FORA or a QP; bind `PackTurnResidual` onto live `WorldState` (separate ticket)

---

## Assumptions (locked before coding)

1. **Table before wire.** STREAM-302 inbound CSR still owns keep-set at \(\theta=80\). Residual push on that graph is Gauss–Southwell with uniform \(t=1/n\), \(\alpha=0.15\) (STREAM \(d=0.85\)). After any prefix \(\|\pi^\star-\hat\pi\|_1\le\|r\|_1\). That certificate was already proven eval-only on all 10 STREAM-304 fixtures (Phase N). It does **not** imply keep-set identity.
2. **L1-vs-PI \(\neq\) keep-set Jaccard.** Phase N measured \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\approx\|r\|_1\sim 10^{-9}\) vs power iteration on the residual graph, not vs \(\pi_{\mathrm{PR}}\). Those can agree while argsort vs \(\pi_{\mathrm{PR}}\) still flips keep-ids.
3. **Expected outcome:** the 10-row freeze table **fails** (some \(J<0.99\) or `context_loss=true`). Default merge is the negative result: table published; encoder unchanged; `pagerank` unwired.
4. **Constraint-as-feature:** identity Jaccard \(=1\) by leaving `pagerank` unwired remains the correct merge unless every row has Jaccard \(\ge 0.99\) **and** `context_loss=false`.

Keep-set \(K(\theta=80)\) is: dense pull `pagerank` → STREAM-303 anchors → percentile cutoff → EX05 `force_keep_ex05_control_flow`. Swapping the score source to \(\hat\pi_{\mathrm{push}}\) changes pairwise order on dangling / low-mass nodes and can move the cutoff.

---

## Mathematical claim

Let \(\pi_{\mathrm{PR}}\) be STREAM-302 dense pull (\(d=0.85\)). Let \((\hat\pi_{\mathrm{push}}, r)\) be Gauss–Southwell on the **same** STREAM graph with uniform \(t\), pushed until \(\|r\|_1\le 10^{-6}\). Then \(\|\pi^\star-\hat\pi_{\mathrm{push}}\|_1\le\|r\|_1\).

That bound is on the **PPR vector**, not on the **keep-set**. Keep-set Jaccard is

\[
J\bigl(K(\hat\pi_{\mathrm{push}},80),\,K(\pi_{\mathrm{PR}},80)\bigr)
=\frac{|K_{\mathrm{push}}\cap K_{\mathrm{freeze}}|}{|K_{\mathrm{push}}\cup K_{\mathrm{freeze}}|}.
\]

No closed form: dangling nodes + EX05 re-admit make \(K(\cdot,80)\) a discontinuous function of pairwise order. **Empirical program:** 10 fixtures. Ship wire iff \(\min_f J_f\ge 0.99\) and \(\forall f: \mathrm{context\_loss}(f)=\mathrm{false}\). Else keep Phase N ingest.

### Complexity (stated)

- Eval: ACL \(O(\#\text{edges examined})\) plus one STREAM keep-set \(O(n\log n)\) per fixture, **test-only**.
- Production keep-set stays \(O(I m)\) dense pull. Residual is **not** claimed faster than STREAM-302 on global rank.

---

## pagerank unwired

`pub fn pagerank` in `crates/symbotree-stream/src/rank.rs` is not called from residual and does not call `forward_push` / `global_rank` / `ResidualState`. Test: `unify_2400_phase_n_pagerank_unwired` (still green) plus the ship-rule scan in `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304`.

Keep-set Jaccard vs \(\theta=80\) freeze \(=1\) **on the production encoder** because the encoder is unchanged (Phase 3 test stays green). The eval table below is a **counterfactual** score-source swap, not a production path.

---

## Measured 10-row freeze table

Method: same `StructuralGraph` `pagerank` uses (`from_ast` + ASG, then `to_residual_graph`). `global_rank` with \(\alpha=0.15\), per-node \(\varepsilon=10^{-12}\) (tight enough that \(\|r\|_1\le 10^{-6}\)). Test-only keep-set from \(\hat\pi_{\mathrm{push}}\) still applies STREAM-303 anchors + EX05 + \(\theta=80\). Freeze oracle \(K_{\mathrm{freeze}}(f)\) is production `rank_symbol_stream_with_asg` at \(\theta=80\). `context_loss` via `detect_context_loss`. Eval-only. **`pagerank` unwired.**

Test: `rank::tests::unify_2401_residual_in_pagerank_freeze_table_vs_stream_304`.

| Fixture | \(n\) | \(m\) | \(\|r\|_1\) | \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\) | \(\|\hat\pi-\pi_{\mathrm{PR}}\|_1\) | Jaccard vs 80 | `context_loss` | `keep_n` freeze / push |
|---|---|---|---|---|---|---|---|---|
| `r00_payments_ledger/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | \(7.881\times 10^{-5}\) | **0.981308** | false | 107 / 105 |
| `r01_risk_gateway/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | \(7.881\times 10^{-5}\) | **0.981308** | false | 107 / 105 |
| `r02_order_router/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | \(7.881\times 10^{-5}\) | **0.981308** | false | 107 / 105 |
| `r03_inventory_svc/main.py` | 1771 | 1803 | \(1.017\times 10^{-9}\) | \(1.017\times 10^{-9}\) | \(4.374\times 10^{-5}\) | 1.000000 | false | 102 / 102 |
| `r04_auth_bff/main.js` | 1864 | 1889 | \(1.188\times 10^{-9}\) | \(1.188\times 10^{-9}\) | \(4.883\times 10^{-5}\) | 1.000000 | false | 74 / 74 |
| `r05_settlement_core/SettlementCore.java` | 2117 | 2142 | \(6.654\times 10^{-10}\) | \(6.654\times 10^{-10}\) | \(2.189\times 10^{-4}\) | 1.000000 | false | 75 / 75 |
| `r06_market_data/main.rs` | 1823 | 1848 | \(9.197\times 10^{-10}\) | \(9.197\times 10^{-10}\) | \(3.055\times 10^{-5}\) | 1.000000 | false | 91 / 91 |
| `r07_compliance_rules/main.kt` | 1774 | 1799 | \(1.251\times 10^{-9}\) | \(1.251\times 10^{-9}\) | \(5.494\times 10^{-5}\) | 1.000000 | false | 81 / 81 |
| `r08_reporting_etl/main.py` | 1771 | 1803 | \(1.017\times 10^{-9}\) | \(1.017\times 10^{-9}\) | \(4.374\times 10^{-5}\) | 1.000000 | false | 102 / 102 |
| `r09_shared_memory_bridge/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | \(7.881\times 10^{-5}\) | **0.981308** | false | 107 / 105 |

All 10: \(\|r\|_1\le 1.251\times 10^{-9}\le 10^{-6}\) and \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\le\|r\|_1+10^{-9}\). `context_loss=false` on all 10.

**Wire gate:** \(\min_f J_f=0.981308<0.99\) on the four C++ fixtures (keep-set shrinks 107→105). **Do not wire.**

[Applied Mathematician]: L1 vs power iteration is \(\sim 10^{-9}\) (Phase N certificate still holds) while L1 vs \(\pi_{\mathrm{PR}}\) is \(\sim 10^{-5}\)–\(10^{-4}\). The PPR solvers agree with each other; they do **not** agree with STREAM-302 dense pull on dangling / low-mass nodes. That pairwise-order gap is exactly why Jaccard is not 1.

[QA Engineer]: C++ STREAM-304 rows share the same \(n=1951\), \(m=1976\), \(J=0.981308\) (2 ids dropped). Python / JS / Java / Rust / Kotlin fixtures happen to land at \(J=1\) under this \(\varepsilon\). The merge gate is **all 10**, not the mean.

---

## Metrics / gates

| Claim | Target | How measured |
|---|---|---|
| Freeze table exists | 10 rows, flakiness 0 | `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304` |
| Wire allowed | Jaccard \(\ge 0.99\) **and** `context_loss=false` on **all 10** | same oracle as Phase 3; **failed** (\(\min J=0.981308\)) |
| Else (this merge) | `pagerank` unwired; production Jaccard vs freeze \(=1\) because encoder unchanged | `unify_2400_phase_n_pagerank_unwired` + Phase 3 |
| Phase N | one-state + L1 eval green | existing tests |
| Phase 1–4 / SMT / allowlist | unchanged | existing tests |
| Complexity | no new production graph walk on STREAM keep-set | code review of `rank.rs` / `pagerank` |

---

## Stress-test

- Uniform-teleport + dangling nodes: STREAM-302 inbound CSR **wins** on wall-clock and on isolated-symbol mass. Making push the STREAM-302 implementation fails the freeze (this table). Ingest stays the production path.
- Tiny files / IB \(\theta\): Phase 3 closed. Not reopened because 90 looked cheaper, and EX05 at 95 is not retuned here.
- FORA on a 16-node clique still loses \(\sqrt{m}/\varepsilon\) vs \(O(n^2)\). Phase 4 closed this.
- QP on 4 scalar barriers is heavier than the \(O(1)\) ladder. Phase 4 soak: 0 mismatches.
- **Simpler approach that outperforms a fancy residual-as-PageRank unify:** keep STREAM-302 for keep-set and `forward_push` for roam, and only share `ResidualState` / `multi_query` (Phase N). **That simpler approach remains the correct merge.** This table is the proof.

---

## Change sites

| Piece | Location | Complexity |
|---|---|---|
| Freeze table (eval-only) | `crates/symbotree-stream/src/rank.rs` test `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304` | ACL + \(O(n\log n)\) keep-set per fixture; production cutoff unchanged |
| Production `pagerank` / keep-set | **untouched** | — |
| residual / homeostasis / roam graph / Dijkstra / SMT / FORA / QP | **untouched** | — |

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **452/452**. Core lib **53/53**. Stream lib **33/33** (Phase N 32 + `unify_2401_*`). Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 1 changed Rust file (`rank.rs` test-only add) |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / 3 / 4 / N / STREAM freeze still hold:

| Claim | Measured | Test |
|---|---|---|
| Freeze table | 10 rows; \(\min J=0.981308\); `context_loss=false`; `pagerank` unwired | `unify_2401_residual_in_pagerank_freeze_table_vs_stream_304` |
| STREAM-302 freeze | dense-vs-HashMap equality green | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| Phase N L1 eval | all 10 bound ok | `unify_2400_phase_n_stream_304_l1_certificate_eval` |
| `pagerank` unwired | no `forward_push` / `global_rank` / `ResidualState` in `pagerank` body | `unify_2400_phase_n_pagerank_unwired` |
| One-state four queries | r00 land+roam green | `unify_2400_phase_n_one_state_four_queries_on_benchmark` |
| Phase 3 IB | \(\theta^\star=80\); default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 4 atlas | hello and benchmark: \(n=14\), `kernel=forward_push` | `unify_2400_phase4_atlas_nm_hello_and_benchmark` |
| Clique inequality | \(n=16\), \(\sqrt{240}/10^{-6}\gg O(256)\) | `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique` |
| Two-continent fixture | \(n=16\), \(m=112\), `nodes_touched=8` | `unify_2400_phase4_two_continent_clique_n_below_fora_gate` |
| QP soak | 180 turns, 0 mode mismatches | `unify_2400_phase4_qp_soak_zero_mode_disagreement` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| Phase 2 | ladder / hysteresis | `ladder_climbs_to_roam_only_under_sustained_overload` / `hysteresis_recovers_from_shedding` |
| SMT | `smt_allow=false` ⇒ `refuse_decoder=true` | `unify_turn_smt_is_hard_cbf` |
| EX05 | `ledger_client.py` at thr=80 still keeps Return | `ex05_keeps_return_under_retained_func_on_ledger_shaped_stream` |

---

## End-state (falsifiable)

**Achieved iff** the 10-row table exists, local CI is green, and `pagerank` stayed unwired after a failed table (\(\min J<0.99\)).

**Failed if** residual-in-`pagerank` changes a STREAM-304 keep-set without a passing table; \(\theta\) churned; FORA/QP revived; `next_open` stolen; an MCP tool added.
