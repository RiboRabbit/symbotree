# UNIFY-2400 Phase N — ResidualState unification (freeze-safe; STREAM-302 unwired)

**Status:** implemented (interface identity: ingest \(\pi_{\mathrm{PR}}\); eval-only L1 certificate; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** Phase 0 kernel + Phase 1 roam adapter + Phase 2 homeostasis ladder + Phase 3 IB \(\theta^\star=80\) + Phase 4 FORA/QP negative result (PR #320 on `origin/main`)
**Does not:** call residual push from STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta\); fold Z3 into walk mass; replace Dijkstra travel; change roam graph shape / \(\alpha=0.15\) / \(t=\delta_S\) / empty-focus skip / hub-id membership; park a successor as `pending`; advertise `kernel=fora`; smash WORLD hubs and STREAM symbols into one `ResidualGraph`; implement FORA or a QP

---

## Assumptions (locked before coding)

1. **Two graphs, one type.** WORLD roam hubs and STREAM symbols are separate `ResidualGraph` instances. `ResidualState` / `PackTurnResidual` is the session object. Forcing one graph would break Phase 1 locality **or** STREAM freeze.
2. **Ingest, do not recompute.** STREAM-302 dense pull `pagerank` (\(d=0.85\)) writes \(\pi_{\mathrm{PR}}\). Phase N copies that vector onto `ResidualState.reserve` with \(r=0\) (\(O(n)\)). Residual push is **not** the STREAM-302 implementation. Uniform-teleport global rank with dangling nodes is where inbound CSR wins; Phase 0/4 already forbade claiming otherwise.
3. **Certificate eval is not a keep-set swap.** On each STREAM-304 fixture, `StructuralGraph::to_residual_graph` + `global_rank` / `power_iteration` (uniform \(t=1/n\)) asserts \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\le\|r\|_1+10^{-9}\) and \(\|r\|_1\le 10^{-6}\). That \(\hat\pi\) does **not** feed `rank_symbol_stream_with_asg`.
4. **`budget_keep_set` is not the STREAM percentile encoder.** Rank/evict/\(h_{\mathrm{budget}}\) read ingested \(\pi_{\mathrm{PR}}\). STREAM keep-set at \(\theta=80\) stays anchors + EX05 + percentile on dense PR. Dual-running two STREAM cutoffs is forbidden.
5. **Production homeostasis \(h_{\mathrm{budget}}\)** remains `budget - retained_tokens` (Phase 2). Phase N proves `unify_turn` can be fed \(h_{\mathrm{budget}}\) from `budget_keep_set` without retuning \(\Delta\theta=5\).
6. Wiring residual into `pagerank` requires a passing freeze table (Jaccard \(\ge 0.99\), `context_loss=false` on all 10) **and** CTXPACK-2302 green. Expected from Phase 3+4: that table fails. **Do not ship the wire.** Identity Jaccard \(=1\) by not touching `pagerank`.

---

## Mathematical claim

Let \(\pi_{\mathrm{PR}}\) be STREAM-302 dense pull (\(d=0.85\)). Let \((\pi_{\mathrm{push}}, r)\) be Gauss–Southwell on a graph with teleport \(t\). After any prefix, \(\|\pi^\star-\hat\pi_{\mathrm{push}}\|_1\le\|r\|_1\).

Phase N claims **interface identity**, not a new solver:

- Rank order \(=\) argsort \(\pi_{\mathrm{PR}}\) (STREAM graph, ingested).
- Roam top-\(k\) \(=\) argsort \(\pi_{\mathrm{push}}\) (WORLD clique, \(t=\delta_S\)).
- Evict order \(=\) reverse(rank order) on the STREAM \(\pi\) that `multi_query` sees.
- \(h_{\mathrm{budget}}=B-\sum_{i\in K}c_i\) from `budget_keep_set`.

**Proof sketch of freeze identity.** If `pagerank` is not called from residual and residual is not called from `pagerank`, the keep-set function is the Phase 3 encoder. Jaccard vs freeze \(=1\). \(\square\)

**Certificate on STREAM-304 (eval).** Same linear system \(\pi=\alpha t+(1-\alpha)P^\top\pi\) with uniform \(t\). Push until \(\|r\|_1\le 10^{-6}\). Compare to `power_iteration` on that fixture. Complexity: ACL \(O(\#\text{edges examined})\) on the STREAM graph (\(n\sim 10^2\)–\(10^3\)), **not** claimed faster than STREAM-302. Extra work is test-only; production `serialize_ranked_cached` is unchanged.

### Complexity (stated)

- Ingest: \(O(n)\) copy. `multi_query` stays \(O(n\log n)\) sort.
- `unify_turn` stays \(O(1)\).
- No new graph walk on the STREAM keep-set.

---

## pagerank unwired

`pub fn pagerank` in `crates/symbotree-stream/src/rank.rs` is not called from residual and does not call `forward_push` / `global_rank` / `ResidualState`. Test: `unify_2400_phase_n_pagerank_unwired`. Keep-set Jaccard vs \(\theta=80\) freeze \(=1\) because the encoder is unchanged (Phase 3 test stays green).

---

## Measured tables

Method: `global_rank` with \(\alpha=0.15\), per-node \(\varepsilon=10^{-12}\) (tight enough that \(\|r\|_1\le 10^{-6}\) on \(n\sim 2\times 10^3\)), vs `power_iteration` on the same `StructuralGraph` CSR. Eval-only. `pagerank` unwired.

### STREAM-304 L1 certificate eval (uniform \(t\); not a keep-set caller)

Test: `rank::tests::unify_2400_phase_n_stream_304_l1_certificate_eval`.

| Fixture | \(n\) | \(m\) | \(\|r\|_1\) | \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\) | bound ok |
|---|---|---|---|---|---|
| `r00_payments_ledger/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | yes |
| `r01_risk_gateway/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | yes |
| `r02_order_router/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | yes |
| `r03_inventory_svc/main.py` | 1771 | 1803 | \(1.017\times 10^{-9}\) | \(1.017\times 10^{-9}\) | yes |
| `r04_auth_bff/main.js` | 1864 | 1889 | \(1.188\times 10^{-9}\) | \(1.188\times 10^{-9}\) | yes |
| `r05_settlement_core/SettlementCore.java` | 2117 | 2142 | \(6.654\times 10^{-10}\) | \(6.654\times 10^{-10}\) | yes |
| `r06_market_data/main.rs` | 1823 | 1848 | \(9.197\times 10^{-10}\) | \(9.197\times 10^{-10}\) | yes |
| `r07_compliance_rules/main.kt` | 1774 | 1799 | \(1.251\times 10^{-9}\) | \(1.251\times 10^{-9}\) | yes |
| `r08_reporting_etl/main.py` | 1771 | 1803 | \(1.017\times 10^{-9}\) | \(1.017\times 10^{-9}\) | yes |
| `r09_shared_memory_bridge/main.cpp` | 1951 | 1976 | \(6.646\times 10^{-10}\) | \(6.646\times 10^{-10}\) | yes |

All 10: \(\|r\|_1\le 1.251\times 10^{-9}\le 10^{-6}\) and \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\le\|r\|_1+10^{-9}\). Max \(n=2117\ll 10^5\). Do not claim this is faster than STREAM-302 inbound CSR.

### One-state integration (`samples/benchmark` r00 land+roam)

Test: `world::tests::unify_2400_phase_n_one_state_four_queries_on_benchmark`. Product `pack_context_land` + `pack_context_roam` (focus `samples/benchmark/r00_payments_ledger/main.cpp`).

| Query | Operator | Result |
|---|---|---|
| Rank order | ingest \(\pi_{\mathrm{PR}}\) (\(n=1951\)) | argsort identity vs STREAM-302 |
| Roam top-\(k\) | `forward_push`, \(t=\delta_S\), `roam_n=14` | matches roam `ResidualState`; `roam_top0=13` |
| Eviction | reverse(rank) | identity |
| \(h_{\mathrm{budget}}\) | `budget_keep_set`, \(B=n/2\), unit costs | \(0.5=B-\mathrm{cost}(K)\) |
| Honesty | roam JSON | `kernel=forward_push`; STREAM `threshold_percentile=80` |
| SMT | `unify_turn` | `smt_allow=false` ⇒ `refuse_decoder=true` |

---

## Metrics / gates

| Claim | Target | How measured |
|---|---|---|
| One `ResidualState` type owns four queries | integration test on `samples/benchmark` r00 | `unify_2400_phase_n_one_state_four_queries_on_benchmark` |
| Freeze identity | Jaccard \(=1\) vs \(\theta=80\); `pagerank` unwired | Phase 3 + `unify_2400_phase_n_pagerank_unwired` |
| STREAM-304 L1 eval | \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\le\|r\|_1+10^{-9}\) and \(\|r\|_1\le 10^{-6}\) on all 10 | `unify_2400_phase_n_stream_304_l1_certificate_eval` |
| Roam honesty | `kernel=forward_push`; Phase 1 locality 8/16; hub ids bit-stable | existing tests |
| Phase 2 | ladder / hysteresis / \(V(r)\) ingest | `cargo test -p symbotree-daemon homeostasis` |
| Phase 3 IB | default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 4 | atlas \(n=14\); clique inequality; QP 0 mismatches | four `unify_2400_phase4_*` tests |
| SMT | `smt_allow=false` ⇒ `refuse_decoder=true` | `unify_turn_smt_is_hard_cbf` + Phase N one-state |
| Allowlist | `AUTONOMY_EDGE_TOOLS` byte-stable; `mcp_tools_new=0` | existing allowlist tests |

---

## Stress-test

- Uniform-teleport global rank with dangling nodes: STREAM-302 inbound CSR **wins**. Ingest \(\pi_{\mathrm{PR}}\); do not recompute it.
- Tiny files / IB \(\theta\): Phase 3 closed. Do not reopen 90.
- FORA on a 16-node clique: \(\sqrt{m}/\varepsilon\) is orders of magnitude larger than a full scan. Phase 4 closed this.
- QP on 4 scalar barriers is heavier than the \(O(1)\) ladder. Phase 4 soak: 0 mismatches.
- **Simpler approach that outperforms a fancy residual-as-PageRank unify:** keep STREAM-302 for keep-set and `forward_push` for roam, and only share the `ResidualState` / `multi_query` API. **That is this merge.**

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **452/452** (Phase 4 was 451 + one-state). Core lib **53/53**. Stream lib **32/32** including Phase 3 IB, CTXPACK-2302, Phase N L1, and `pagerank_unwired`. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 5 changed Rust files (`residual.rs`, `residual_roam.rs`, `world.rs`, `rank.rs`, `lib.rs`) |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / 3 / 4 / STREAM freeze still hold:

| Claim | Measured | Test |
|---|---|---|
| One-state four queries | r00 land+roam: `stream_n=1951`, `roam_n=14`, evict=reverse(rank), \(h_{\mathrm{budget}}=0.5\) | `unify_2400_phase_n_one_state_four_queries_on_benchmark` |
| STREAM-304 L1 eval | all 10 bound ok; max \(\|r\|_1=1.251\times 10^{-9}\) | `unify_2400_phase_n_stream_304_l1_certificate_eval` |
| `pagerank` unwired | no `forward_push` / `global_rank` / `ResidualState` in `pagerank` body | `unify_2400_phase_n_pagerank_unwired` |
| STREAM-302 freeze | dense-vs-HashMap equality green | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| Phase 3 IB | \(\theta^\star=80\); default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 4 atlas | hello and benchmark: \(n=14\), `kernel=forward_push` | `unify_2400_phase4_atlas_nm_hello_and_benchmark` |
| Clique inequality | \(n=16\), \(\sqrt{240}/10^{-6}\gg O(256)\) | `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique` |
| Two-continent fixture | \(n=16\), \(m=112\), `nodes_touched=8` | `unify_2400_phase4_two_continent_clique_n_below_fora_gate` |
| QP soak | 180 turns, 0 mode mismatches | `unify_2400_phase4_qp_soak_zero_mode_disagreement` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| Phase 2 | ladder / hysteresis | `ladder_climbs_to_roam_only_under_sustained_overload` / `hysteresis_recovers_from_shedding` |
| SMT | `smt_allow=false` ⇒ `refuse_decoder=true` | `unify_turn_smt_is_hard_cbf` |
