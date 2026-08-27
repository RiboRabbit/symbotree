# UNIFY-2400 Phase 1 — residual roam adapter (measured)

**Status:** implemented (local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** Phase 0 kernel (`crates/symbotree-core/src/residual.rs`)
**Does not:** call the kernel from STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5`; retune IB \(\theta\); fold Z3 into walk mass; replace Dijkstra travel; park Phase 2–4 as `pending` tickets

---

## Assumptions (locked before coding)

1. **Roam function** is `pack_context_roam` in `crates/symbotree-daemon/src/world.rs` (WORLD-3302). The previous “Approx-PPR” was a scalar mix \(v \leftarrow (1-\alpha)v + \alpha\cdot(\cdots)\) on hub `value`, not a graph walk.
2. **Graph shape:** nodes = unique paths in `horizon ∪ hub_bank`. Edges = bidirectional **intra-continent clique**. Cargo / documented-bridge edges are **omitted** (Dijkstra keeps continent travel; \(n\le 20\)).
3. **\(\alpha=0.15\)** = `ROAM_TELEPORT_ALPHA` = kernel `DEFAULT_ALPHA`. STREAM damping \(d=1-\alpha=0.85\) is not a roam caller.
4. **Teleport** \(t=\delta_S\) on focus hubs present in the graph. Empty focus ⇒ skip (never uniform \(t\), which would leak into a disconnected continent).
5. **Docs `approx_ppr_neighborhood`** is in Phase 1: same kernel call (`ResidualGraph::from_edges` + `ppr`). Claim relatedness stays the edge rule; that is not a second solver.
6. **Hub membership** is unchanged: bank nodes participate in the graph for locality but are not promoted into the horizon. Source-continent `value` becomes \(\pi\cdot\max(1,c)\); other continents keep land density so eviction cannot drop them solely because local \(t\) put \(\pi=0\) on the far side.

---

## Mathematical claim (preserved)

Forward push is Gauss–Southwell on \(\pi=\alpha t+(1-\alpha)P^\top\pi\). After any prefix of pushes, \(\|\pi^\star-\hat\pi\|_1\le\|r\|_1\). Locality: PPR from a source in a disconnected component does not mark the other side in `nodes_touched`. \(\alpha=0.15\).

Wall-clock vs STREAM-302 is **not** a Phase 1 claim. Residual is claimed better only on **local** teleport, measured as `nodes_touched` (not ns).

---

## Adapter

| Piece | Location | Complexity |
|-------|----------|------------|
| `intra_continent_edges` | `crates/symbotree-daemon/src/residual_roam.rs` | \(O(\sum_c k_c^2)\) edge emit + kernel CSR \(O(n+m)\) |
| `roam_forward_push` | same | ACL \(O(\#\text{edges examined})\), not \(O(Im)\) PI |
| Production caller | `pack_context_roam` | one push per roam turn |
| Docs caller | `personalized_pagerank` | same kernel; claim-graph edges |

Honesty (roam `guidance.residual`): `nodes_touched`, `residual_l1` (\(\|r\|_1\)), `source_hubs`, `continent_size`, `graph_n`, `edges_examined`, `epsilon`, `alpha`, `skipped`, `certificate=l1_error_le_residual_l1`.

---

## Metrics actually measured

Local CircleCI product parity (cloud GHA/CircleCI billing-blocked; this is the merge gate):

| Gate | Result |
|------|--------|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (parser `from_env_overrides` vs `from_env_ignores` env-race under default parallelism; `--test-threads=1` → 55/55). Daemon lib 442/442. |
| `cargo test -p symbotree-core residual` | PASS 9/9 |
| `cargo test -p symbotree-stream --lib` | PASS 29/29 including `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` on 4 changed Rust files |

Adapter claims:

| Claim | Measured | Test |
|-------|----------|------|
| Locality | `nodes_touched=8`, `graph_n=16`, ratio \(=0.5\), B-side \(\pi=0\) | `locality_two_continents_nodes_touched_half_and_b_zero` |
| Certificate | \(\|r\|_1\) reported, \(\ge 0\), \(\le n\cdot\varepsilon\cdot 7\) on an 8-clique | `certificate_residual_l1_reported_and_at_most_epsilon_envelope` |
| Uniform-teleport refuse | empty focus ⇒ `skipped`, \(\pi\) map empty | `empty_focus_does_not_uniform_teleport_into_other_continent` |
| Bit-stable hub ids | landed-hub roam: path set unchanged; `samples/hello/hello.rs`: path set = land \(\cup\) that file | `roam_hub_ids_bit_stable_on_samples_hello` |
| Honesty | roam JSON `guidance.residual` has `residual_l1`, `nodes_touched`, source hub | `roam_residual_honesty_reports_certificate_and_local_touch` |
| STREAM-304 freeze | keep-set Jaccard / dense-vs-HashMap green; `rank.rs` not a caller | stream lib tests |
| Allowlist | `AUTONOMY_EDGE_TOOLS` byte-stable; `mcp_tools_new=0` | `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged` |

---

## Phase 2 boundary (do not build here)

- `HomeostasisState.on_turn` reads \(V(r)=\|r\|_1\) from last pack honesty.
- `unify_turn` becomes the single ladder; `threshold_delta=5` semantics unchanged.
- SMT refuse still bypasses the ladder (`refuse_decoder`).
- IB percentile retune, FORA, STREAM-302 replacement stay Phase 3 / 4 / parked.

**Phase 2 is not started.** No `pending` tickets were added for Phase 2–4 (`next_open` unstolen).

---

## Stress-test (still true)

- Ames CBF is an ODE; pack turns are a hybrid automaton. Forward invariance is proven inside `forward_push`, not for the whole daemon. Evict still runs.
- Uniform-teleport global rank with many dangling nodes: STREAM-302 inbound CSR wins. Residual is **not** wired into `pagerank`.
- Dijkstra on 12 continents beats any residual heuristic; travel is untouched.
