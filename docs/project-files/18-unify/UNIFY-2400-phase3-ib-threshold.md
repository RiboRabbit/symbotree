# UNIFY-2400 Phase 3 — IB grid-search \(\theta\in\{60,70,80,90,95\}\) vs STREAM-304

**Status:** implemented (negative result: \(\theta^\star=80\); local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** Phase 0 kernel + Phase 1 roam adapter + Phase 2 homeostasis ladder (already on `origin/main`)
**Does not:** call residual push from STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; fold Z3 into walk mass; replace Dijkstra travel; dual-run two STREAM cutoffs; park Phase 4 as a `pending` ticket; retune damping \(d=0.85\); lower `MIN_THRESHOLD_PRE_SYMBOLS`

---

## Assumptions (locked before coding)

1. **Freeze oracle \(K_{\mathrm{freeze}}(f)\)** is the retained `node_id` keep-set of fixture \(f\) at \(\theta=80\) after STREAM-302 dense PageRank, STREAM-303 anchor exemption, and EX05 `force_keep_ex05_control_flow`. This is the production encoder (`serialize_ranked_cached` / `rank_symbol_stream_with_asg`), not the order-oracle `keep_ids` helper in `opt_pagerank_order_oracle_keep_set_jaccard_one_on_stream_304` (that helper skips EX05 and is a STREAM-302 iteration freeze, not this IB freeze).
2. **Score source** \(\pi=\pi_{\mathrm{PR}}\) (STREAM-302 dense pull, \(d=0.85\)). Residual \(\pi_{\mathrm{push}}\) is **out of scope**. Swapping the operator would be a freeze epic; Phase 3 is \(\theta\) only.
3. **IB encoder** is deterministic hard threshold \(\tilde X_i=\mathbf{1}[\pi_i\ge\theta]\) (Tishby–Pereira–Bialek 2000), plus the already-shipped forced keeps (anchors, EX05). There is **no closed form** for \(\theta^\star\) on this corpus.
4. **\(Y\)** for this ticket is STREAM-303 anchors + the EX05 control-flow/func markers `detect_context_loss` requires, **and** freeze keep-set identity. `context_loss` is a hard constraint, not a regularizer. Jaccard \(\ge 0.99\) vs \(K_{\mathrm{freeze}}\) is \(I(\tilde X;Y)\ge I_0\).
5. **What “better” means:** mean `stream_tokens` **strictly** below the mean at \(\theta=80\), with (4) holding on every STREAM-304 row. Equal tokens do not justify a default change. If the feasible set is only \(\{80\}\), \(\theta^\star=80\).
6. **Tiny streams:** CTXPACK-2003 `MIN_THRESHOLD_PRE_SYMBOLS=5` stays. STREAM-304 fixtures all sit far above the floor (`threshold_floor_sits_far_below_every_stream_304_fixture`). The floor is not lowered to chase a 95-win on 4-symbol Kotlin files.
7. **Homeostasis \(\Delta\theta=5\)** is a session STREAM cutoff under load, not this suite default. They stay uncoupled.
8. **One runtime percentile.** Grid-search is eval-only (`unify_2400_phase3_ib_theta_grid_vs_stream_304`). `BenchmarkOptions::default()` remains `threshold_percentile: Some(80.0)`.

---

## Mathematical claim

Deterministic IB encoder. No closed-form \(\theta^\star\). Empirical program, finite:

\[
\theta^\star\in\arg\min_{\theta\in\Theta}\ \frac{1}{10}\sum_{f=1}^{10} T_{\mathrm{stream}}(f,\theta)
\quad\text{s.t.}\quad
\forall f:\ \mathrm{context\_loss}(f,\theta)=\mathrm{false},\
J\bigl(K(f,\theta),K_{\mathrm{freeze}}(f)\bigr)\ge 0.99
\]

\(\Theta=\{60,70,80,90,95\}\). \(J\) is set Jaccard on retained symbol `node_id`s. \(T_{\mathrm{stream}}\) is `ApproxCl100kTokenizer` over `render_compact_stream_body` (same as `TokenReductionReport.ranked_stream_tokens`).

Cutoff complexity (production, unchanged): \(O(n\log n)\) sort of non-anchor scores + \(O(n)\) retain + EX05 walk of retained funcs. Grid cost is eval-only: five percentiles \(\times\) ten fixtures. PageRank is **not** re-derived; each cell reuses the STREAM-302 operator.

If the feasible set is only \(\{80\}\), \(\theta^\star=80\). Proof of “no improvement” is the \(5\times 10\) table, not intuition.

Do not claim wall-clock vs residual push. Do not claim STREAM-302 is slower. Do not retune \(d=0.85\).

---

## Measured \(5\times 10\) grid

Test: `rank::tests::unify_2400_phase3_ib_theta_grid_vs_stream_304`.
Freeze oracle: keep-set at \(\theta=80\). `context_loss` via `detect_context_loss`. STREAM-303 freeze-anchor ids must remain in \(K(\theta)\).

### Per-row (`stream_tokens` / `context_loss` / Jaccard vs 80 / `keep_n`)

| Fixture | \(\theta=60\) | \(\theta=70\) | \(\theta=80\) | \(\theta=90\) | \(\theta=95\) |
|---|---|---|---|---|---|
| `r00_payments_ledger/main.cpp` | 302 / false / 0.469298 / 228 | 204 / false / 0.690323 / 155 | 148 / false / 1.000000 / 107 | 97 / false / 0.607477 / 65 | 65 / false / 0.383178 / 41 |
| `r01_risk_gateway/main.cpp` | 302 / false / 0.469298 / 228 | 204 / false / 0.690323 / 155 | 148 / false / 1.000000 / 107 | 97 / false / 0.607477 / 65 | 65 / false / 0.383178 / 41 |
| `r02_order_router/main.cpp` | 302 / false / 0.469298 / 228 | 204 / false / 0.690323 / 155 | 148 / false / 1.000000 / 107 | 97 / false / 0.607477 / 65 | 65 / false / 0.383178 / 41 |
| `r03_inventory_svc/main.py` | 225 / false / 0.586207 / 174 | 195 / false / 0.708333 / 144 | 153 / false / 1.000000 / 102 | 101 / false / 0.598039 / 61 | 161 / false / 0.354651 / 131 |
| `r04_auth_bff/main.js` | 229 / false / 0.503401 / 147 | 139 / false / 0.755102 / 98 | 115 / false / 1.000000 / 74 | 77 / false / 0.581081 / 43 | 57 / false / 0.445946 / 33 |
| `r05_settlement_core/SettlementCore.java` | 182 / false / 0.535714 / 140 | 150 / false / 0.694444 / 108 | 117 / false / 1.000000 / 75 | 83 / false / 0.666667 / 50 | 131 / false / 0.302158 / 106 |
| `r06_market_data/main.rs` | 214 / false / 0.554878 / 164 | 164 / false / 0.739837 / 123 | 132 / false / 1.000000 / 91 | 88 / false / 0.582418 / 53 | 145 / false / 0.387755 / 113 |
| `r07_compliance_rules/main.kt` | 180 / false / 0.582734 / 139 | 148 / false / 0.757009 / 107 | 121 / false / 1.000000 / 81 | 81 / false / 0.604938 / 49 | 129 / false / 0.282759 / 105 |
| `r08_reporting_etl/main.py` | 225 / false / 0.586207 / 174 | 195 / false / 0.708333 / 144 | 153 / false / 1.000000 / 102 | 101 / false / 0.598039 / 61 | 161 / false / 0.354651 / 131 |
| `r09_shared_memory_bridge/main.cpp` | 302 / false / 0.469298 / 228 | 204 / false / 0.690323 / 155 | 148 / false / 1.000000 / 107 | 97 / false / 0.607477 / 65 | 65 / false / 0.383178 / 41 |

### Means and feasibility

| \(\theta\) | Mean `stream_tokens` | All-10 `context_loss=false` | All-10 Jaccard \(\ge 0.99\) | STREAM-303 freeze anchors kept | Feasible |
|---|---|---|---|---|---|
| 60 | 246.3 | yes | **no** (min \(J=0.469298\)) | yes | **no** |
| 70 | 180.7 | yes | **no** (min \(J=0.690323\)) | yes | **no** |
| **80** | **138.3** | **yes** | **yes** (\(J=1\) identity) | **yes** | **yes** |
| 90 | 91.9 | yes | **no** (min \(J=0.581081\)) | yes | **no** |
| 95 | 104.4 | yes | **no** (min \(J=0.282759\)) | yes | **no** |

\(\theta^\star=80\). Feasible set \(=\{\,80\,\}\).

[Applied Mathematician]: 90 has the lowest mean tokens (\(91.9 < 138.3\)) and `context_loss=false` on all 10, but min Jaccard \(0.581 \ll 0.99\). That is exactly \(I(\tilde X;Y)<I_0\): the encoder dropped freeze-kept symbols. Shipping 90 would fail the freeze epic. 60/70 fail the other way (supersets; more tokens **and** Jaccard \(\ll 0.99\)).

[QA Engineer]: 95 is **not monotone** in keep-set size. On C++/JS, 95 \(\subset\) 80 as expected. On Python / Java / Kotlin / Rust fixtures, `keep_n` at 95 **exceeds** `keep_n` at 80 (e.g. `r07` 105 vs 81) and mean tokens rise vs 90. Mechanism: EX05 re-admits nested control-flow of the few remaining high-\(\pi\) funcs after a high cutoff, so \(\lvert K(95)\rvert\) is not a nested subset of \(K(90)\). Phase 3 does not retune EX05.

---

## Shipped default

**Keep \(\theta=80\).** `BenchmarkOptions::default().rank.threshold_percentile` stays `Some(80.0)`. pack_context schema default stays 80. Honesty fields `threshold_percentile` / `effective_threshold_percentile` / `threshold_floor_applied` already report that value; no second schema, no silent second cutoff.

The regression gate is the new test: if a later change makes some \(\theta\neq 80\) feasible **and** strictly cheaper on mean tokens, the test fails until the shipped default matches \(\theta^\star\). If none does, it asserts the default is still 80.

---

## Metrics actually measured

Local CircleCI product parity (cloud GHA/CircleCI billing-blocked; this is the merge gate). Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|------|--------|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). First workspace pass hit a pre-existing `closed_loop` rename race on `.symbotree/promote-status.json.tmp` (`agent_3710_unlock_absent_refuses_promote_ready_on_demo_apply`); isolated re-run 16/16, full workspace re-run 0 failed. Daemon lib 449/449. Core lib 49/49. Stream lib **30/30** including `unify_2400_phase3_ib_theta_grid_vs_stream_304` and `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304`. Parser 55/55 even under default `--test-threads` this run. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 1 changed Rust file (`rank.rs` test-only add) |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / STREAM freeze still hold:

| Claim | Measured | Test |
|-------|----------|------|
| IB grid | 5×10 table; \(\theta^\star=80\); 60/70/90/95 fail Jaccard | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| STREAM-302 freeze | dense-vs-HashMap equality green; `pagerank` unwired | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| CTXPACK-2003 floor | still far below every STREAM-304 fixture | `threshold_floor_sits_far_below_every_stream_304_fixture` |
| EX05 | `ledger_client.py` at thr=80 still keeps Return | `ex05_keeps_return_under_retained_func_on_ledger_shaped_stream` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Phase 1 hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| Phase 2 ladder | after \(K_\star=3\), RoamOnly | `ladder_climbs_to_roam_only_under_sustained_overload` |
| Phase 2 hysteresis | recovers from shedding | `hysteresis_recovers_from_shedding` |
| \(\Delta\theta=5\) identity | `DELTA_THETA == THRESHOLD_DELTA == 5.0` | `delta_theta_equals_kernel_threshold_delta` |

---

## Change sites

| Piece | Location | Complexity |
|-------|----------|------------|
| IB grid + freeze Jaccard | `crates/symbotree-stream/src/rank.rs` test `unify_2400_phase3_ib_theta_grid_vs_stream_304` | eval \(O(5\sum_f (Im + n_f\log n_f))\); production cutoff unchanged |
| Production default | **unchanged** (`BenchmarkOptions` 80; pack_context 80) | — |
| `pagerank` / residual / homeostasis / roam graph / Dijkstra / SMT | **untouched** | — |

---

## Phase 4 boundary (do not build here)

FORA / optional QP stay **parked**. Merge only if atlas \(\ge 10^5\) nodes **and** wall-clock \(\ge 2\times\) push-only at \(\varepsilon=10^{-6}\); else do not merge. Not filed as `pending` in `agents/tickets.yaml` (`next_open` unstolen). STREAM-302 `pagerank` stays freeze-gated and unwired.

---

## Stress-test

- IB with a deterministic encoder cannot increase \(I(\tilde X;Y)\) once anchors are already forced through. Raising \(\theta\) only drops non-anchors. The freeze keep-set **is** mostly those forced names plus high-\(\pi\) symbols; 90/95 fail Jaccard as predicted. Revert to 80.
- Uniform-teleport global rank with dangling nodes: STREAM-302 inbound CSR **wins**. Residual was not wired into `pagerank`.
- Tiny files: CTXPACK-2003 floor already does the right thing. Not lowered.
- Homeostasis \(\Delta\theta=5\) is a session cutoff, not this suite default. Not coupled.
- 95 keep-set inversion on some languages shows EX05 + percentile is not a nested family of keep-sets. Treating “higher \(\theta\) ⇒ strictly smaller \(K\)” as an invariant would be false.
- **Simpler approach that outperforms a fancy residual-scored IB:** keep \(\theta=80\) and STREAM-302 PR. The grid cannot beat that under the freeze constraint. **That simpler approach is the correct merge.**
