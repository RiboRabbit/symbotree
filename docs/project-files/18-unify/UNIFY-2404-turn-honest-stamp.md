# UNIFY-2404 — turn-honest Phase 2 stamp on comprehend + overload-band shadow

**Status:** implemented (honesty stamp + overload-band table; **production `on_turn` stays Phase 2**; keep-set switch remains frozen; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2403 negative freeze of the keep-set switch (PR #324 on `origin/main`)
**Does not:** assign `queries().keep.h_budget` into production `on_turn`; call `on_turn` from comprehend; invent a token↔node affine map; wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); persist `pack_turn` on `WorldCommit`; park a successor as `pending`; implement FORA or a QP; reopen 2401/2403

---

## Phase 0 assumptions (locked before coding)

1. **2403 freeze stands.** Keep-set \(h^{(k)}\) is log/shadow only. \(M=0\) in the Fast band is \(\{h^{(2)}\ge 0\}\cap\{h^{(k)}\ge 0\}\cap\{L\le\tau_L\}\), not \(h^{(2)}\equiv h^{(k)}\).
2. **Two scalars, one production write.** \(h^{(2)}=B_{\mathrm{tokens}}-R\). \(h^{(k)}=\texttt{queries().keep.h\_budget}\) (unit costs, \(B=n/2\)). No affine map.
3. **Comprehend is not a ladder turn.** Fluency Read (`query_ast_node` then `pack_context` comprehend/edit-pack) on `pack_context_comprehend` / `on_turn` / `pack_turn_honesty` / `mapped_unify_inputs`:
   - Comprehend **has** this-pack \((B,R)\) in hand: `req.budget_tokens.unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS)` and `stream_tokens_total`.
   - Comprehend does **not** mutate the WORLD horizon, does not run Evict_B, and does not attach a `homeostasis` object (2403 contract).
   - `on_turn` is not a readout: it writes \(L_t\), \(\bar L_t\) EMA, `overload_streak_k`, `fatigue`, `control_mode` via `apply_unify_control`, and `last_unify_inputs`.
   - **Refusal:** do not call `on_turn` from comprehend.

### Refusal proof sketch (success condition 3)

[Senior Developer / Systems Architect]. A second `on_turn` on the same session after land/roam is a **double-step of the fatigue automaton**, not a second residual push.

Let a user-visible WORLD-mutating turn be one of `{land, roam, evolve, merge}`. Those paths already call `on_turn` once with WORLD \((B,R,L)\). Comprehend is a distinct MCP call, but its \((B,R)\) are STREAM pack tokens, not WORLD working-set tokens.

[Applied Mathematician]. Load on a WORLD turn is \(L_t=\mathrm{offered}/B\) with `offered` = horizon stream mass. If comprehend passed `offered=raw_tokens_total` (source size) and \(B=8000\), then a large file (e.g. `platform.rs` \(\approx 73\,\mathrm{k}\) tokens) yields \(L_t\gg L_{\mathrm{HARD}}=1\) and `unify_turn` returns ThresholdUp **on a read-only pack**. That changes production `control_mode` without a WORLD residual step.

[Cognitive Neuroscientist]. Homeostasis here is **negative feedback on a scalar budget**, not “the system got smarter.” Predictive-processing analogue (named, then dropped): the stamp is a prediction of this turn’s slack. Calling `on_turn` with roam’s leftover \((B,R)\) would make that **mismatched generative model authoritative**. Prefer no call over a wrong call.

[Algorithmic Master]. Lyapunov claim we are **not** breaking: one production `on_turn` per WORLD-mutating turn; \(V(r)=\|r\|_1\) is still only ingested from WORLD `forward_push` (Phase 1). Comprehend ingest sets STREAM \(r=0\) and does not push. A second `on_turn` does not decrease \(V(r)\); it increments the load streak. Treat that as a defect.

**Token accounting is available but the wrong module for the ladder.** Stamp \(h^{(2)}_{\mathrm{this}}=B-R\) as honesty. Do not feed it (or \(h^{(k)}\)) into production `on_turn`.

Clamp is `apply_response_budget_clamp` **after** `pack_context_comprehend` returns. Stamping pre-clamp `stream_tokens_total` as production `retained_tokens` would also lie about the bytes the client received. Honesty uses the pack API’s \(R=\texttt{stream\_tokens\_total}\) (same layer as `payload["stream_tokens"]`); dispatch clamp stays a separate layer.

---

## What shipped

| Path | Change |
|---|---|
| `WorldState.pack_turn_h_budget_phase2_this` | Optional \(B-R\) for **this comprehend**. `None` ⇒ honesty falls back to last production `UnifyInputs.h_budget` (roam/land). |
| `record_pack_turn_phase2_this` | \(O(1)\) write of that scalar. Never calls `on_turn`. Never writes `pack_turn_h_budget_keep`. |
| `pack_context_comprehend` | After STREAM ingest bind: record this pack’s slack, then stamp existing `payload["pack_turn"]` keys. |
| roam `on_turn` / `bind_roam_push` / evolve | Clear the this-pack override so a subsequent WORLD turn’s honesty is that turn’s production slack. |
| `pack_turn_honesty` | `h_budget_phase2` prefers this-pack slack when present. `unify_mode_phase2` stays last production `control_mode` (bit-identity). Shadow keep unchanged. |

Complexity: one extra `f64` on the session and one \(O(1)\) subtract. No STREAM `pagerank`, no WORLD `forward_push`, no second cutoff. `unify_turn` replay for the overload table is \(O(1)\) per band once `UnifyInputs` exist (2403 `shadow_unify_keep` complexity class).

---

## Honesty JSON (existing `payload["pack_turn"]`; no new MCP tool; no `homeostasis` object on comprehend)

| Key | Meaning after 2404 |
|---|---|
| `h_budget_phase2` | This comprehend’s \(B_{\mathrm{tokens}}-R_{\mathrm{stream}}\) when `pack_turn_h_budget_phase2_this` is set; otherwise last production `UnifyInputs.h_budget` (roam-only / land+roam). |
| `unify_mode_phase2` | Last production `control_mode` (comprehend did not step the ladder). |
| `unify_mode_shadow_keep` | \(u^{(k)}\) from `shadow_unify_keep`; `null` when \(n_{\mathrm{stream}}=0\). |
| `h_budget_units` | `incommensurate_nodes_vs_tokens` |
| `units_commensurate` | always `false` |

---

## Measured honesty (r00 + r03)

Product `pack_context_land` + `pack_context_roam` + `pack_context_comprehend`. \(B=8000=\texttt{DEFAULT\_RESPONSE\_BUDGET\_TOKENS}\). \(R=\texttt{stream\_tokens}\) of **this** pack.

| Fixture | \(n_{\mathrm{stream}}\) | \(n_{\mathrm{roam}}\) | roam \(h^{(2)}\) (tokens, last production) | this pack \(R\) | this pack \(h^{(2)}=B-R\) | \(h^{(k)}\) (nodes) | production mode | units |
|---|---|---|---|---|---|---|---|---|
| r00 `main.cpp` | 1951 | 14 | 4576 | 148 | **7852** | 0.5 | `fast` (unchanged) | **no** |
| r03 `main.py` | 1771 | 14 | 4576 | 153 | **7847** | 0.5 | `fast` (unchanged) | **no** |

Test: `world::tests::unify_2404_comprehend_stamp_is_this_pack_token_slack`.

---

## Overload-band shadow table

Hold \((L,\Delta\mathrm{Cov},\mathrm{SMT},V(r))\) at last production `UnifyInputs` after live land+roam+comprehend (`PackTurnResidual` present). Substitute only \(h\) and/or `load`. **Do not** `on_turn`. **Do not** assign \(h^{(k)}\) into production.

Mismatch \(M=\mathbf{1}[u^{(2)}\ne u^{(k)}]\) per band. \(u^{(2)}=\texttt{unify\_turn}(\ldots,h^{(2)})\), \(u^{(k)}=\texttt{unify\_turn}(\ldots,h^{(k)})\).

| Band | How forced | \(h^{(2)}\) | \(h^{(k)}\) | \(L\) | \(u^{(2)}\) | \(u^{(k)}\) | \(M\) |
|---|---|---|---|---|---|---|---|
| Fast (live) | none | 7852 (this pack) | 0.5 | last prod \(\le\tau\) | `fast` | `fast` | **0** |
| ThresholdUp via \(h<0\) | \(h^{(2)}:=-1\) | \(-1\) | 0.5 | last prod | `threshold_up` | `fast` | **1** |
| ThresholdUp via \(L>\tau\) | `load:=\tau+\varepsilon` | 7852 | 0.5 | \(\tau+\varepsilon\) | `threshold_up` | `threshold_up` | **0** |
| Shedding | `load:=1.5\tau+\varepsilon` | 7852 | 0.5 | \(1.5\tau+\varepsilon\) | `shedding` | `shedding` | **0** |
| RoamOnly via \(L>2\tau\) | `load:=2\tau+\varepsilon` | 7852 | 0.5 | \(2\tau+\varepsilon\) | `roam_only` | `roam_only` | **0** |
| RoamOnly via \(h<0\land L>1.5\tau\) | \(h^{(2)}:=-1\), `load:=1.6\tau` | \(-1\) | 0.5 | \(1.6\tau\) | `roam_only` | `shedding` | **1** |

**Freeze: keep Phase 2.** Any \(M\) ⇒ do not switch. \(M=0\) in overload still does not switch (`units_commensurate=false`).

Closed-form that \(M=0\) always is **not** tractable without a unit map. On r00, greedy keep leftover is \(0.5\) nodes so \(h^{(k)}\ge 0\) while a forced \(h^{(2)}<0\) takes ThresholdUp / RoamOnly — that band’s \(M\) is a **different random variable** from Fast-band \(M\).

Test: `world::tests::unify_2404_overload_band_shadow_with_live_pack_turn`. Production `control_mode` asserted unchanged.

---

## Mathematical claim

**Identity of production.** `mapped_unify_inputs` still sets `h_budget: (budget as f64) - (self.retained_tokens as f64)`. Comprehend does not call `on_turn`. `record_pack_turn_phase2_this` writes a sibling `Option<f64>` only. Proof: unit tests assert `peek_last_unify_inputs.h_budget` and `control_mode` bit-match the pre-comprehend roam step; `unify_2403_shadow_unify_keep_does_not_mutate_control_mode` still green; grep: no assignment of `pack_turn_h_budget_keep` into `on_turn`.

**Honesty.** After land+roam+comprehend,

\[
\texttt{h\_budget\_phase2} \;=\; B_{\mathrm{tokens}} - R_{\mathrm{this pack}}
\]

with \(B=\texttt{budget\_tokens}\lor 8000\) and \(R=\texttt{stream\_tokens\_total}\). This is **not** last roam’s slack unless those two subtractions coincide (not assumed; test checks the formula, not accidental equality).

**Shadow.** Overload-band \(M\) is measured by \(O(1)\) `unify_turn` on cloned `UnifyInputs`. No second STREAM walk.

---

## Stress-test

- **Where the analogy breaks:** if we had called `on_turn` with roam’s leftover \((B,R)\), the lie becomes the session’s `control_mode`. Refused.
- **Where it scales badly:** mutating live load in a shared-daemon soak flakes like `closed_loop` / `multi_host_soak`. This ticket uses a unit/session test that feeds `UnifyInputs` + live residual, not sleep-and-hope.
- **Simpler approach that can outperform:** do not call `on_turn` on comprehend at all (this is the path taken). Renaming keys to `h_budget_last_production_turn` would also be honest but would fail success condition 1 (stamp would still be last roam). Stamping this pack’s slack **without** stepping the ladder is the minimal honesty fix. A fancy “every pack steps the ladder” design would mix STREAM source size into WORLD fatigue and is **worse**.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **462/462** (2403 459 + 3 `unify_2404_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 lib + 3 polyglot (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `BOOTSTRAP_B_SECONDS=0.003` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `blocking=0` on 3 changed Rust files (`homeostasis.rs`, `platform.rs`, `world.rs`). MCP `run_sast_scan` on the same three: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0`; `tickets.yaml` untouched |

2401 / 2402 / 2403 / Phase 1–4 / STREAM freeze / SMT still hold via existing tests (not deleted).

---

## End-state (falsifiable)

**Achieved iff** all of:

- production `on_turn` never received `queries().keep.h_budget`
- after land+roam+comprehend, `h_budget_phase2` equals this comprehend’s \(B-R\) (formula in the honesty test), **or** this note’s refusal is reproduced
- overload-band \(M\) is a number (0 or 1) per fixture/band in the table above
- `units_commensurate=false`, `h_budget_units=incommensurate_nodes_vs_tokens`
- local CI green under the 2403 gate list
- `mcp_tools_new=0`, no `tickets.yaml` pending, no 2401/FORA/IB reopen

**Not achieved if:**

- production mode flips because of keep-set \(h\)
- `h_budget_phase2` is still last roam **and** this note claims it is this comprehend
- a token↔node map was added to force \(M=0\)
- residual was wired into `pagerank`
- comprehend called `on_turn` (double-step)
