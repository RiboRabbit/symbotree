# UNIFY-2400 Phase 2 — homeostasis reads \(V(r)\); `unify_turn` is the live ladder

**Status:** implemented (local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** Phase 0 kernel + Phase 1 roam adapter
**Does not:** call the kernel from STREAM-302 `pagerank`; add an MCP tool; change `threshold_delta=5`; retune IB \(\theta\); fold Z3 into walk mass; replace Dijkstra travel; park Phase 3–4 as `pending` tickets; dual-run the old `if L_SOFT` climb alongside `unify_turn`

---

## Assumptions (locked before coding)

1. **Last \(V(r)\)** is stored on `HomeostasisState.residual_energy`. Roam `ingest_residual_energy(guidance.residual.residual_l1)` after a non-skipped push. Land / evolve / quest / merge / rehydrate **reuse** the last value (`0.0` if the session never roamed). Land never runs a second global push.
2. **Streak / hysteresis map into `UnifyInputs.load`** (\(O(1)\)). Session automaton still owns \(L_t\), \(\bar L\), `overload_streak_k`, recover streak, adaptive \(\tau\), hub_cap, replay. Mode select is only `unify_turn`.
   - \(\tau=L_{\mathrm{HARD}}=1.0\) (kernel default).
   - `streak ≥ K_STAR=3` → `load ≥ 2τ+0.1` → RoamOnly (not this-turn \(L>2\tau\)).
   - `still_over` → clamp load into \((\tau, 1.5\tau]\) → ThresholdUp.
   - \(L>L_{\mathrm{SOFT}}\) or eviction, not still_over → load \(=1.5\tau+0.1\) → Shedding.
   - else load \(\le\tau\) → Fast. Fast does **not** force `FatigueLevel::Normal`; `step_down` owns recover.
3. **`smt_allow` default `true` on pack.** There is no SMT gate on pack turns. `refuse_decoder` is honesty only; it is not a second decoder admission path and does not auto-merge intents.
4. **`unify_turn` reads \(V(r)\) and does not climb on it.** No new fatigue rung, no second `threshold_delta` from residual energy. Fast-path reason stays `clf_residual_ok`.
5. **`threshold_delta=5` first-entry / cap-99** stay on `enter_threshold_up` (`DELTA_THETA=THRESHOLD_DELTA=5.0`, `TAU_MAX=99`). `ControlMode::Fast` ≡ `FatigueLevel::Normal`.
6. **Coverage CBF** \(\mathrm{Cov}_t-\mathrm{Cov}_{t-1}\) uses stored previous coverage (first turn \(\Delta=0\)). `soak_unseen` ORs onto roam `soak_force_unseen` the **next** turn, and only when `unify_turn` already required \(L\le\tau\).

---

## Mathematical claim (preserved)

Ames continuous QP is **not** solved. Discrete analogue, \(O(1)\):

| Barrier | \(h\) | Control if \(h<0\) |
|---|---|---|
| SMT (hard) | \(\mathbf{1}[G=\mathrm{Allow}]\) | `refuse_decoder`; **no slack** |
| Budget | \(B-\mathrm{cost}(K)\) | `threshold_delta=+5` (`threshold_up`) |
| Load | \(\tau_L-L_t\) encoded with streak | shedding at \(1.5\tau\), roam-only at \(2\tau\) **after** \(K_\star\) |
| Coverage | \(\mathrm{Cov}_t-\mathrm{Cov}_{t-1}\) | `soak_unseen` only when also \(L\le\tau\) |

Lyapunov \(V(r)=\|r\|_1\) is **read** from the last push and reported. Forward invariance remains proven **inside** `forward_push`, not for the whole daemon. Evict still runs. \(h_{\mathrm{budget}}\) still uses keep-set cost vs \(B\).

Mapping (not a second controller): let \(\tau=1\). After updating streaks,

\[
\mathrm{load}=\begin{cases}
\max(L_t,\,2\tau+0.1) & k\ge K_\star\\
\mathrm{clamp}(L_t;\,\tau^+,\,1.5\tau) & \text{still over}\\
1.5\tau+0.1 & L_t>L_{\mathrm{SOFT}}\lor\mathrm{evicted}>0\\
\min(L_t,\tau) & \text{else.}
\end{cases}
\]

This is \(O(1)\) arithmetic. It is a feasible point of the QP, not \(\arg\min\|u-u_{\mathrm{des}}\|^2\).

---

## Change sites

| Piece | Location | Complexity |
|-------|----------|------------|
| `unify_turn` CLF read | `crates/symbotree-core/src/residual.rs` | \(O(1)\); no new branch |
| `mapped_unify_inputs` / `apply_unify_control` | `crates/symbotree-daemon/src/homeostasis.rs` | \(O(1)\) |
| `on_turn` | same | \(O(1)\) + existing \(O(n\log n)\) hub_cap sort; **no** graph walk |
| Last \(V(r)\) ingest | `pack_context_roam` in `world.rs` | \(O(1)\) store |
| Honesty | `to_json` / `attach_homeostasis` | additive fields |

Honesty (homeostasis JSON): existing COGARCH-3501 fields **plus** `unify_reason`, `residual_energy`, `control_mode`, `refuse_decoder`, `soak_unseen`.

---

## Metrics actually measured

Local CircleCI product parity (cloud GHA/CircleCI billing-blocked; this is the merge gate). Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|------|--------|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib 449/449. Core lib 49/49. Stream lib 29/29 including `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304`. |
| `cargo test -p symbotree-core residual` | PASS 10/10 |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `second_bootstrap_seconds=0` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 3 changed Rust files |
| SMT engine gatekeep | PASS `np_hard_triggers_cascading_fallback_without_decoder_admission`; 5/5 `smt_gatekeeping` |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0` |

Ladder / \(V(r)\) claims:

| Claim | Measured | Test |
|-------|----------|------|
| Single ladder | after \(K_\star=3\) of 1.5×B, `fatigue=RoamOnly` and `control_mode=roam_only` | `ladder_climbs_to_roam_only_under_sustained_overload` |
| Spike ≠ RoamOnly | one 1.5× turn: ThresholdUp, `unify_reason=budget_cbf_threshold_up`, \(\Delta\theta=5\) | `first_1_5x_turn_is_threshold_up_not_roam_only` |
| \(V(r)\) ingested | roam JSON `homeostasis.residual_energy == guidance.residual.residual_l1` within \(10^{-12}\) | `roam_residual_honesty_reports_certificate_and_local_touch` |
| Reuse | evolve after roam keeps last \(V(r)\); brand-new land is `0.0` | `evolve_after_roam_reuses_last_residual_l1`; `brand_new_session_residual_energy_is_zero` |
| Honesty | `unify_reason` ∈ five kernel strings; `control_mode` present | roam honesty + `on_turn_ingests_residual_energy_and_reports_unify_reason` |
| SMT hard CBF | `smt_allow=false`, \(L=0.2\) ⇒ `refuse_decoder`, no +5 | `smt_hard_cbf_bypasses_load_ladder`; `unify_turn_smt_is_hard_cbf` |
| CLF does not climb | \(V=10^3\) vs \(V=0\) same Fast mode | `unify_turn_reads_residual_energy_without_climbing` |
| \(\Delta\theta=5\) identity | `DELTA_THETA == THRESHOLD_DELTA == 5.0` | `delta_theta_equals_kernel_threshold_delta` |
| Phase 1 still holds | locality 8/16 B \(\pi=0\); hub ids bit-stable on `samples/hello` | `locality_two_continents_nodes_touched_half_and_b_zero`; `roam_hub_ids_bit_stable_on_samples_hello` |
| STREAM-304 freeze | dense-vs-HashMap equality green | `ctxpack_2302_dense_vs_hashmap_equality_on_stream_304` |

---

## Phase 3 boundary (do not build here)

- IB grid-search \(\theta\in\{60,70,80,90,95\}\) vs STREAM-304; freeze fail ⇒ revert to 80; Jaccard \(\ge 0.99\); `context_loss=false`. **Done:** `docs/project-files/18-unify/UNIFY-2400-phase3-ib-threshold.md` (\(\theta^\star=80\)).
- FORA / QP stay Phase 4 (parked): only if atlas \(\ge 10^5\) nodes **and** wall-clock \(\ge 2\times\) push-only at \(\varepsilon=10^{-6}\).
- STREAM-302 `pagerank` stays freeze-gated and unwired.
- No `pending` tickets for Phase 3–4 (`next_open` unstolen).

---

## Stress-test (still true)

- Ames CBF is an ODE; pack turns are a hybrid automaton. Forward invariance is proven inside `forward_push`, not for the whole daemon. Evict still runs. `unify_turn` is a feasible point of the QP, not the minimizer.
- Memoryless \(L>2\tau\Rightarrow\) RoamOnly is worse than \(K_\star=3\) on a single 12k-token land. The mapping keeps the streak. Dropping streaks would thrash soak/hub-cap.
- Uniform-teleport global rank with many dangling nodes: STREAM-302 inbound CSR wins. Residual is **not** wired into `pagerank`.
- Dijkstra on 12 continents beats any residual heuristic; travel is untouched.
- Simpler approach that would outperform a fancy CLF branch: keep reporting \(V(r)\) and leave mode select on the old fatigue ifs. That fails the single-ladder gate — the work is the mapping, not a new controller.
