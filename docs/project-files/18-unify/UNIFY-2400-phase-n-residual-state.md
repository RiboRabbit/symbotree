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

Filled after local CI. Placeholder until tests run.

### STREAM-304 L1 certificate eval (uniform \(t\); not a keep-set caller)

| Fixture | \(n\) | \(m\) | \(\|r\|_1\) | \(\|\hat\pi-\pi_{\mathrm{PI}}\|_1\) | bound ok |
|---|---|---|---|---|---|
| *(measured in `unify_2400_phase_n_stream_304_l1_certificate_eval`)* | | | | | |

### One-state integration (`samples/benchmark` r00 land+roam)

| Query | Operator | Result |
|---|---|---|
| Rank order | ingest \(\pi_{\mathrm{PR}}\) | argsort identity vs STREAM-302 |
| Roam top-\(k\) | `forward_push`, \(t=\delta_S\) | matches roam `ResidualState` |
| Eviction | reverse(rank) | identity |
| \(h_{\mathrm{budget}}\) | `budget_keep_set` | \(B-\mathrm{cost}(K)\) |
| Honesty | roam JSON | `kernel=forward_push`; STREAM `threshold_percentile=80` |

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

Filled after running local CircleCI product parity.
