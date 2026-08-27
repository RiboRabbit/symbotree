# UNIFY-2400 Phase 4 — FORA / QP gate measurement (negative result)

**Status:** implemented (negative result: keep `forward_push`; FORA not shipped; QP not built; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** Phase 0 kernel + Phase 1 roam adapter + Phase 2 homeostasis ladder + Phase 3 IB \(\theta^\star=80\) (PR #319 on `origin/main`)
**Does not:** call residual/FORA from STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta\); fold Z3 into walk mass; replace Dijkstra travel; change roam graph shape / \(\alpha=0.15\) / \(t=\delta_S\) / empty-focus skip / hub-id membership; park Phase N as `pending`; advertise `kernel=fora`

---

## Assumptions (locked before measuring)

1. **Production graph** is the WORLD roam atlas: unique paths in `horizon ∪ hub_bank`, intra-continent bidirectional cliques. **Not** STREAM-304 AST graphs (\(n\sim 10^2\)–\(10^3\) symbols). A synthetic \(10^5\)-node AST will not be invented.
2. **Corpora to measure:** land+roam on `samples/hello` (`hello.rs` focus) and `samples/benchmark` (`r00_payments_ledger/main.cpp` focus). These are the real WORLD graphs this daemon walks in the Phase-1 hub-id test and the STREAM-304 fixture tree.
3. **What “better” means:** median solver wall-clock \(\ge 2\times\) faster than `forward_push` at \(\varepsilon=10^{-6}\), \(\alpha=0.15\), \(t=\delta_S\), **and** some production or explicitly-labeled synthetic atlas with \(n\ge 10^5\). Certificate must not loosen. If either gate fails, keep push-only.
4. **If production \(n<10^5\):** FORA **must not** ship as the roam kernel. The clique inequality below is the proof of “no improvement”; a \(10^5\) synthetic is optional confirmation, not required to close a negative result. No FORA candidate is implemented in this ticket.
5. **QP skip rule:** build a micro-QP only if a soak of \(\ge 50\) turns shows `unify_turn` mode \(\neq\) a discrete projection of the Ames table on the same \((B,L,\mathrm{Cov},\mathrm{SMT})\) inputs. Target for “QP needed” would be \(\ge 1\) mismatch. If 0 mismatches, QP is not Phase 4 work. Ames continuous QP is **not** solved today (`unify_turn` is an \(O(1)\) feasible point). There is no in-repo \(\dot h\) model; a true OSQP/Clarabel QP cannot be instantiated without inventing one.
6. STREAM-302 `pagerank` stays freeze-gated and unwired. `d=0.85` is not retuned. Wall-clock vs STREAM-302 power iteration is **not** a claim.
7. Homeostasis \(\Delta\theta=5\) and IB \(\theta=80\) stay. Phase 4 is the **solver gate**, not the STREAM cutoff.

---

## Mathematical claim

Forward push remains Gauss–Southwell on \(\pi=\alpha t+(1-\alpha)P^\top\pi\). After any prefix, \(\|\pi^\star-\hat\pi\|_1\le\|r\|_1\). Production `ppr` / `pack_context_roam` stay push-only; honesty `kernel=forward_push`.

### Complexity (stated, not felt)

- **Push-only:** \(O(\#\text{edges examined})\). ACL envelope \(O(1/(\alpha\varepsilon))\) on the support. Time \(O(\#\text{edges examined})\), space \(O(n+m)\) CSR plus the residual queue.
- **FORA hybrid (not built):** \(\tilde O(\sqrt{m}/\varepsilon)\) directed SSPPR-A (Wei–Yang), plus walk samples. On \(m\ll 1/\varepsilon^2\) (our atlases), push-only is the tighter bound.

### Closed-form proof that FORA loses on \(n\le 20\)

Intra-continent roam graphs are cliques. For a directed clique, \(m=n(n-1)\). At the wall-clock \(\varepsilon=10^{-6}\):

\[
\frac{\sqrt{m}}{\varepsilon}
=\frac{\sqrt{n(n-1)}}{10^{-6}}
\ge\frac{\sqrt{2}}{10^{-6}}\approx 1.414\times 10^{6}
\quad(n\ge 2).
\]

For the charter’s 16-node line:

\[
\frac{\sqrt{16\cdot 15}}{10^{-6}}
=\frac{\sqrt{240}}{10^{-6}}
\approx 1.549\times 10^{7},
\]

versus a 16-clique scan of \(O(n^2)=O(256)\) edges. \(1.549\times 10^{7}\gg 256\). Test: `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique`.

On the Phase-1 two-continent 8+8 fixture, \(n=16\), directed \(m=8\cdot 7\cdot 2=112\), source-continent scan \(56\) edges, \(\sqrt{112}/10^{-6}\approx 1.058\times 10^{7}\). Test: `unify_2400_phase4_two_continent_clique_n_below_fora_gate`.

Wall-clock is **not** implied by the asymptotic. Because production \(n<10^5\), FORA is not implemented, so the \(2\times\) Instant gate is not run. The inequality **is** the proof of “no improvement.”

Do not claim wall-clock vs STREAM-302 power iteration. Different graphs, different operators.

---

## Measured production atlases

Method: `pack_context` mode=`land` then mode=`roam` (MCP, same daemon the product walks) and the regression test `unify_2400_phase4_atlas_nm_hello_and_benchmark` (`pack_context_land` + `pack_context_roam` with the same foci). \(n=\) residual `graph_n` (nodes in `horizon ∪ hub_bank`). \(m=\sum_c k_c(k_c-1)\) directed intra-continent cliques reconstructed from land hubs plus a new focus (unknown continent). Continent count from land `continents` / reconstructed continent keys. `nodes_touched` from residual honesty.

Live MCP (world_id `unify-2400-phase4-hello` / `unify-2400-phase4-benchmark`, `budget_tokens=8000`, plasticity unset/0):

| Corpus | Focus | Land continents | Land hubs | Roam `graph_n` | Recon \(n\) | Recon \(m\) | Source `continent_size` | `nodes_touched` | `edges_examined` | `kernel` | \(\|r\|_1\) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `samples/hello` | `samples/hello/hello.rs` | 12 | 13 | **14** | 14 | 2 | 1 (unknown) | 1 | 0 | `forward_push` | \(\approx 9.0\times 10^{-9}\) |
| `samples/benchmark` | `samples/benchmark/r00_payments_ledger/main.cpp` | 12 | 13 | **14** | 14 | 2 | 1 (unknown) | 1 | 0 | `forward_push` | \(\approx 9.0\times 10^{-9}\) |

Land atlas (both corpora): 12 Cargo continents; 13 crate-root hubs; daemon continent has 2 hubs (`lib.rs` + `main.rs`) ⇒ \(m=2\) directed edges; focus files land in continent `unknown` with \(k=1\) ⇒ no extra edges. \(\alpha=0.15\), teleport \(t=\delta_S\), certificate `l1_error_le_residual_l1`.

[Algorithmic Master]: \(n=14\ll 10^5\). FORA **must not** ship as the roam kernel.

On these rows, \(\sqrt{m}/\varepsilon=\sqrt{2}/10^{-6}\approx 1.414\times 10^{6}\) versus push examining **0** source-continent edges (isolated focus). The \(2\times\) wall-clock gate is not reachable; a FORA candidate was not written.

Phase-1 8+8 fixture (not production, recorded for the clique line):

| Fixture | \(n\) | \(m\) | continents | `nodes_touched` | \(\sqrt{m}/10^{-6}\) | Source-clique scan |
|---|---|---|---|---|---|---|
| two-continent 8+8 | 16 | 112 | 2 | 8 | \(\approx 1.058\times 10^{7}\) | 56 |

---

## FORA merge decision

| Gate | Result |
|---|---|
| Production \(n\ge 10^5\) | **FAIL** (\(n=14\) on hello and benchmark) |
| Median speedup \(\ge 2\) at \(\varepsilon=10^{-6}\) on \(n\ge 10^5\) | **not run** (no FORA candidate; production gate already failed) |
| L1 certificate | **holds** on push-only (existing residual tests; honesty `residual_l1` reported) |
| Honesty | `kernel=forward_push` (hardcoded in `ResidualRoamHonesty::to_json`; tests assert it) |

**Keep `forward_push`. Do not merge FORA into `ppr` / `pack_context_roam`.** This is a successful negative result (same honesty as Phase 3 keeping \(\theta=80\)).

---

## QP decision

`unify_turn` is the discrete CBF projection: SMT hard refuse; RoamOnly at \(L>2\tau\) or (\(h_{\mathrm{budget}}<0 \land L>1.5\tau\)); Shedding at \(L>1.5\tau\); ThresholdUp at \(L>\tau\) or \(h_{\mathrm{budget}}<0\); else Fast. Soak is a flag when \(\Delta\mathrm{Cov}<0\) and \(L\le\tau\). \(V(r)\) is read, not a rung. Time \(O(1)\), space \(O(1)\).

There is no \(\dot h\) / control-affine model that would make Ames QP \(\min_u\|u-u_{\mathrm{des}}\|^2\) s.t. \(\dot h_i+\alpha(h_i)\ge 0\) well-posed on these four barriers. Inventing \(\dot h\) to feed OSQP would not be a measurement.

Soak: test `unify_2400_phase4_qp_soak_zero_mode_disagreement` enumerates \(5\times 3\times 3\times 2\times 2=180\) turns (\(\ge 50\)) over \(\mathrm{load}\in\{0.5,1.0,1.2,1.6,2.1\}\), \(h_{\mathrm{budget}}\in\{1,0,-1\}\), \(\Delta\mathrm{Cov}\in\{0.1,0,-0.1\}\), SMT \(\in\{T,F\}\), \(V(r)\in\{0,0.42\}\). Independent discrete Ames table (charter order, including the coupled RoamOnly cell) vs `unify_turn`: **mismatches = 0**.

**No disagreement; QP not built.**

[Systems Architect]: a 4-constraint QP per pack turn would add a solver dependency for a control the \(O(1)\) ladder already matches on this soak. [Senior Developer]: that is a 3am failure mode with no recorded benefit.

---

## Metrics / gates

| Claim | Target | How measured | Result |
|---|---|---|---|
| Production atlas \(n,m\) | recorded for hello + benchmark land+roam | MCP land/roam + `unify_2400_phase4_atlas_nm_hello_and_benchmark` | \(n=14\), \(m=2\), 12 continents, `nodes_touched=1` |
| FORA merge allowed | only if \(n\ge 10^5\) **and** median speedup \(\ge 2\) | Instant around solver; \(\ge 5\) runs | gates fail; FORA not built |
| If gates fail | `ppr` / roam still `forward_push`; no `kernel=fora` | residual_roam + world tests | PASS |
| L1 certificate | \(\|r\|_1\) reported; small-graph vs PI | existing residual tests | PASS (unchanged) |
| QP | built only if soak shows mode disagreement | 180-turn soak, 0 mismatches | skipped |
| STREAM-302 freeze | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` green | stream tests | required green |
| Phase 3 IB | `unify_2400_phase3_ib_theta_grid_vs_stream_304`; default 80 | stream tests | required green |
| Phase 1 | locality 8/16 + B \(\pi=0\); hub ids bit-stable on hello | residual_roam / world | required green |
| Phase 2 | ladder / hysteresis / residual ingest honesty | homeostasis + roam residual | required green |
| Allowlist | `AUTONOMY_EDGE_TOOLS` byte-stable; `mcp_tools_new=0` | allowlist tests | no new tool |
| Complexity | no new graph walk on STREAM keep-set | `rank.rs` / `pagerank` untouched | PASS |

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS on rerun (0 failed). First pass: daemon lib 448 passed / 3 failed on pre-existing `multi_host_soak` / `fluency_multi_host_soak` races (`a5_cross_tenant_refuse_leakage_zero`, `unlock_absent_path_still_green_under_ci_gate`, `mission_diverge_documents_lww_when_world_identical`). Isolated `--test-threads=1`: 4/4. Not "fixed". Rerun: daemon lib **451/451**, core lib **51/51**, stream lib **30/30** including `unify_2400_phase3_ib_theta_grid_vs_stream_304` and `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304`. Parser 55/55 even under default `--test-threads` this rerun. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 3 changed Rust files (`residual.rs` tests, `residual_roam.rs` tests, `world.rs` tests) |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Phase 1 / 2 / 3 / STREAM freeze still hold:

| Claim | Measured | Test |
|---|---|---|
| Production atlas \(n,m\) | hello and benchmark: \(n=14\), \(m=2\), 12 land continents, `nodes_touched=1`, `kernel=forward_push` | `unify_2400_phase4_atlas_nm_hello_and_benchmark` |
| Clique inequality | \(n=16\), \(\sqrt{240}/10^{-6}\approx 1.549\times 10^{7}\) vs \(O(256)\) | `unify_2400_phase4_fora_bound_loses_on_n_le_20_clique` |
| Two-continent fixture | \(n=16\), \(m=112\), `nodes_touched=8`, `kernel=forward_push` | `unify_2400_phase4_two_continent_clique_n_below_fora_gate` |
| QP soak | 180 turns, 0 mode mismatches | `unify_2400_phase4_qp_soak_zero_mode_disagreement` |
| STREAM-302 freeze | dense-vs-HashMap equality green; `pagerank` unwired | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| Phase 3 IB | \(\theta^\star=80\); default still 80 | `unify_2400_phase3_ib_theta_grid_vs_stream_304` |
| Phase 1 locality | `nodes_touched=8` on 16-node two-continent graph | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Phase 1 hub ids | bit-stable on `samples/hello` | `roam_hub_ids_bit_stable_on_samples_hello` |
| Phase 2 ladder | after \(K_\star=3\), RoamOnly | `ladder_climbs_to_roam_only_under_sustained_overload` |
| Phase 2 hysteresis | recovers from shedding | `hysteresis_recovers_from_shedding` |

## Change sites

| Piece | Location | Complexity |
|---|---|---|
| Clique inequality + QP soak | `crates/symbotree-core/src/residual.rs` tests | eval \(O(1)\) per cell; production `unify_turn` \(O(1)\) unchanged |
| Two-continent \(n,m\) + kernel honesty | `crates/symbotree-daemon/src/residual_roam.rs` test | same \(O(\sum_c k_c^2)\) edge emit as Phase 1 |
| Production atlas land+roam | `crates/symbotree-daemon/src/world.rs` test | one land+roam per corpus; no caller change |
| Production `ppr` / `roam_forward_push` / `pagerank` / homeostasis / IB \(\theta\) / Dijkstra / SMT / allowlist | **untouched** | — |

---

## Phase N boundary (do not build here)

Phase N achieved iff one `ResidualState` per pack turn sources rank order, roam top-\(k\), eviction, and \(h_{\mathrm{budget}}\) on `samples/benchmark`; L1 certificate on every STREAM-304 row with \(\|r\|_1\le 10^{-6}\); SMT deny still `refuse_decoder`; STREAM-302 freeze still green; `mcp_tools_new=0`. That needs a freeze epic to wire residual into STREAM-302. **Not started.** No `pending` ticket was added (`next_open` unstolen).

**Failed if any of:** residual/FORA in `pagerank` changes a STREAM-304 keep-set without a freeze epic; a “soft” SMT slack admits a decoder intent; roam PPR leaks into a disconnected continent; `next_open` stolen by parking Phase N as `pending`; FORA ships as flavor while push-only still owns roam; IB \(\theta\) churned after Phase 3.

---

## Stress-test

- FORA is for web graphs. On a 16-node clique, \(\sqrt{m}/\varepsilon\) is four orders of magnitude **larger** than a full scan. Shipping FORA on roam would lose. Measured, then stopped.
- Uniform-teleport global rank with dangling nodes: STREAM-302 inbound CSR **wins**. Residual/FORA was not wired into `pagerank`.
- Tiny files / IB \(\theta\): Phase 3 closed at 80. 90 was cheaper on tokens and was **not** reopened.
- Homeostasis \(\Delta\theta=5\) is a session cutoff, not a solver change. Coupling FORA (stochastic walks) into `unify_turn` would mix noise with a discrete CBF. Not done.
- QP on 4 scalar barriers is heavier than the \(O(1)\) ladder. The soak found 0 mode mismatches, so the QP cannot improve the discrete map on this corpus.
- **Simpler approach that outperforms a fancy FORA+QP roam: keep `forward_push`.** The gates cannot beat that. **That simpler approach is the correct merge.**
