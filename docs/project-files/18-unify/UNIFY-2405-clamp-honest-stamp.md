# UNIFY-2405 — clamp-honest Phase 2 slack on the dispatch path + one-step invariant

**Status:** implemented (one-step invariant + clamp **refusal**; **production `on_turn` stays Phase 2**; keep-set switch remains frozen; comprehend/edit still do not call `on_turn`; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2404 turn-honest stamp (PR #325 on `origin/main`)
**Does not:** assign `queries().keep.h_budget` into production `on_turn`; call `on_turn` from comprehend or edit; rewrite `pack_turn_h_budget_phase2_this` at `apply_response_budget_clamp`; invent a token↔node affine map; wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); persist `pack_turn` on `WorldCommit`; park a successor as `pending`; implement FORA or a QP; reopen 2401/2403/2404

---

## Phase 0 assumptions (locked before coding)

Fluency Read (`locate_known_symbol`, Ĵ=130): `query_ast_node` then `pack_context` comprehend on `homeostasis.rs`+`world.rs`; edit-pack on `platform.rs::{apply_response_budget_clamp,pack_context_comprehend,pack_context_edit,dispatch_tool_with_probes}`. Did not land-first.

1. **2404 freeze stands.** Keep-set \(h^{(k)}\) is log/shadow only. Comprehend is not a WORLD ladder turn. Do not call `on_turn` there. Do not assign \(h^{(k)}\).
2. **Two scalars, one production write, one shadow.** \(h^{(2)}_{\mathrm{production}}=B_{\mathrm{tokens}}-R_{\mathrm{WORLD}}\) on WORLD `on_turn` only. \(h^{(2)}_{\mathrm{stamp}}=B-R_{\mathrm{stream}}\) on the pack API (2404). \(h^{(k)}=\texttt{queries().keep.h\_budget}\) (unit costs, \(B=n/2\); log only).
3. **Clamp is a replacement envelope, not a stamp layer.**

### Clamp-site proof (success condition 1 → refusal)

[Senior Developer / Systems Architect]. `dispatch_tool_with_probes` runs `pack_context_comprehend` (which stamps `payload["pack_turn"]` via `record_pack_turn_phase2_this`), then `apply_response_budget_clamp`. When `original_tokens > effective_budget` (\(B\) plus schema-exempt prefix tokens), clamp **does not mutate** the pack JSON in place. It builds a new object whose keys are:

`ok`, `tool`, `clamped`, `budget_tokens`, `original_tokens`, `preview`, `recovery_hint`, `claim_bound`, `ticket`, `mcp_tools_new`

plus optional `schema_clamp_exempt_tokens` / `effective_budget_tokens` and CLOUD-1607 FS honesty fields. **`pack_turn` is not copied.**

[QA Engineer]. Repro: land+roam then `dispatch_tool("pack_context", {mode: comprehend, budget_tokens: 20, world_id, path: r00})`. Existing `dispatch_tool_applies_the_clamp_end_to_end_for_every_tool` already proved r00 at \(B=20\) sets `clamped=true`. 2405 adds: that reply has **no** `pack_turn` key, and production ladder fields stay post-roam. Synthetic unit: `unify_2405_clamp_replaces_payload_and_drops_pack_turn` feeds a payload that *has* `pack_turn.h_budget_phase2=7852` and asserts the key is gone after clamp.

[Applied Mathematician]. \(R_{\mathrm{delivered}}\) **is** available at the clamp site: `ApproxCl100kTokenizer.count(clamped.to_string())`, \(O(|\mathrm{reply}|)\) on the tokenizer clamp already paid for. It is **not** `stream_tokens_total` and **not** \(\min(R_{\mathrm{pack}},B)\).

Clamp counts `original_tokens=\mathrm{tokenizer}(\texttt{result.to\_string}())` (full JSON, including `files[]`, optional `schema_prefix`, `pack_turn`, …). Schema prefix is exempt: \(\texttt{effective\_budget}=B+\texttt{schema\_exempt}\). After replacement, the client reads the envelope, not the STREAM body.

The naive bound \(R_{\mathrm{eff}}=\min(R_{\mathrm{pack}},B)\) therefore has **no controlled gap** to \(R_{\mathrm{delivered}}\):

\[
R_{\mathrm{original}} \gg R_{\mathrm{stream}}
\]

because JSON wrapping dominates STREAM body tokens (r00: \(R_{\mathrm{stream}}=148\), dispatch-\(B=20\) original JSON is hundreds of tokens). Stamping \(\min(R_{\mathrm{stream}},B)\) would not equal tokens the client can read. Do not stamp the min-bound.

Rewriting `pack_turn_h_budget_phase2_this` after clamp would update a session `Option<f64>` for a key **the client no longer has** on that reply — the same class of lie as 2404’s “last roam slack,” one layer later. Preserving `pack_turn` on the clamp envelope would be a **new honesty surface** (the envelope currently has no STREAM keys) and would mix pack-API slack into a truncation preview.

**Refusal (locked):** leave the 2404 pre-clamp pack-API stamp. Clamp is not a honesty layer. Ship the one-step invariant.

[Algorithmic Master]. One-step invariant is \(O(1)\) field compares. Synthetic clamp drop is \(O(|\mathrm{reply}|)\) on the existing tokenizer, no second STREAM walk, no WORLD `forward_push`.

[Cognitive Neuroscientist]. Homeostasis here is **negative feedback on a scalar budget**, not “the system got smarter.” Predictive-processing analogue (named, then dropped): the stamp is a prediction of slack the client actually got. A pre-clamp \(R\) on a reply that no longer contains `pack_turn` is a **mismatched generative model** of the delivered reply. Prefer no rewrite over a wrong rewrite. Working-memory analogue: the clamp envelope is a truncated buffer; stuffing a slack scalar into session state the client cannot read does not restore the lost keys.

Lyapunov claim we are **not** breaking: one production `on_turn` per WORLD-mutating turn; \(V(r)=\|r\|_1\) still only ingested from WORLD `forward_push`. Clamp is not a ladder turn. `pack_context_edit` never stamps `pack_turn` and never calls `on_turn` (Phase 0 edit-pack).

---

## What shipped

| Path | Change |
|---|---|
| `peek_overload_streak_k` | `cfg(test)` \(O(1)\) readout of `homeostasis.overload_streak_k`. |
| `unify_2405_comprehend_does_not_step_ladder` | Land+roam+comprehend r00 and r03: `control_mode` / `overload_streak_k` / `last_unify_inputs.h_budget` bit-identical to post-roam. Unclamped stamp still \(B-R_{\mathrm{stream}}\). Cheap edit on `risk_check_0`: no `pack_turn`, no `on_turn`. |
| `unify_2405_dispatch_clamp_drops_pack_turn_and_does_not_step` | Product `dispatch_tool` comprehend at \(B=20\) after land+roam: `clamped=true`, `pack_turn` absent, ladder unchanged. Follow-up unclamped `pack_context()` still 2404 \(h^{(2)}=8000-R_{\mathrm{stream}}\) (r00: \(7852\) when \(R=148\)). |
| `unify_2405_clamp_replaces_payload_and_drops_pack_turn` | Direct `apply_response_budget_clamp` on a payload that contains `pack_turn`. Key is dropped. |
| 2402/2403/2404 tests | Kept. Overload-band \(M\) table not replaced. |

No production assignment of `pack_turn_h_budget_keep`. No comprehend/edit `on_turn`. `mcp_tools_new=0`.

---

## Honesty table

| Path | `clamped` | Client `pack_turn` | \(h^{(2)}\) the client can read | Production ladder |
|---|---|---|---|---|
| Unclamped r00 `pack_context()` | no | present | \(8000-148=7852\) (2404) | unchanged (this ticket) |
| Unclamped r03 `pack_context()` | no | present | \(8000-153=7847\) (2404) | unchanged |
| Dispatch comprehend \(B=20\) (r00) | **true** | **absent** | **none** (refusal) | unchanged |
| Edit `risk_check_0` | no | **absent** (never stamped) | n/a | unchanged |

`units_commensurate` stays `false` on every payload that still carries `pack_turn`.

---

## Mathematical claim

**Identity of production.** `mapped_unify_inputs` still sets `h_budget: (budget as f64) - (self.retained_tokens as f64)`. Comprehend and edit do not call `on_turn`. Clamp does not call `on_turn`. Proof: `unify_2405_*` asserts `control_mode`, `overload_streak_k`, and `last_unify_inputs.h_budget` equal the post-roam snapshot; 2403/2404 tests still green; grep: no assignment of `pack_turn_h_budget_keep` into `on_turn`.

**Clamp honesty (refused).** Let \(R_{\mathrm{pack}}=\texttt{stream\_tokens\_total}\) and \(R_{\mathrm{delivered}}=\mathrm{tokenizer}(\texttt{clamped\_json})\). When clamp fires,

\[
\texttt{client.pack\_turn} = \bot
\]

so the predicate `pack_turn.h_budget_phase2 == B - R_delivered` is **not evaluable** on the reply. Rewriting the session sibling would not make the key appear. Leave

\[
h^{(2)}_{\mathrm{stamp}}=B-R_{\mathrm{pack}}
\]

as 2404 pack-API slack (visible only when `clamped` is absent).

**Shadow.** Overload-band \(M\) is unchanged (2404 test). This ticket does not re-measure Fast-only \(M\) and call it new.

---

## Stress-test

- **Where the analogy breaks:** recomputing \(R_{\mathrm{delivered}}\) by re-packing the file would couple clamp honesty to STREAM rank and blow the 2404 \(O(1)\) budget. The tokenizer count clamp already paid for *is* available — but the client has no `pack_turn` to put it on.
- **Where it scales badly:** `budget_tokens=20` on **land** is `land_budget_floor` (LIVE-0004), not a comprehend clamp. The 2405 dispatch test uses comprehend after land. Packing `platform.rs` (~73k raw) at default \(B=8000\) is the same replacement map; the r00+\(B=20\) dispatch is a cheaper repro of the same object-construction code path.
- **Simpler approach that outperforms a clamp restamp:** **do not rewrite the stamp at clamp.** Keep 2404’s pack-API \(B-R_{\mathrm{stream}}\) and ship only the one-step invariant. That is the path taken. A “preserve `pack_turn` on the clamp envelope” design would mix STREAM slack into a truncation preview and is **worse**.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **465/465** (2404 462 + 3 `unify_2405_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 lib + 3 polyglot (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `BOOTSTRAP2_SECONDS=0.006` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `failed=0` `--fail-on-findings` exit 0 on 2 changed Rust files (`platform.rs`, `world.rs`). MCP `run_sast_scan` on the same two: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`; `mcp_tools_new=0`; `tickets.yaml` untouched |

2401 / 2402 / 2403 / 2404 / Phase 1–4 / STREAM freeze / SMT still hold via existing tests (not deleted). Measured 2405 rows: r00 \(R=148\), \(h^{(2)}=7852\), \(k=0\), mode `fast`; r03 \(R=153\), \(h^{(2)}=7847\); clamp synthetic original=4064 delivered=215 `pack_turn=absent`; dispatch \(B=20\) `clamped=true` `pack_turn=absent`, unclamped follow-up \(h^{(2)}=7852\).

---

## End-state (falsifiable)

**Achieved iff** all of:

- production `on_turn` never received `queries().keep.h_budget`
- comprehend/edit did not call `on_turn` (`unify_2405_comprehend_does_not_step_ladder` green)
- clamp honesty is the refusal in this note, reproduced by `unify_2405_dispatch_clamp_drops_pack_turn_and_does_not_step` and `unify_2405_clamp_replaces_payload_and_drops_pack_turn`
- unclamped r00/r03 stamp still \(B-R_{\mathrm{stream}}\) (`unify_2404_comprehend_stamp_is_this_pack_token_slack` green; r00 \(7852\) when \(R=148\))
- 2404 overload-band test still green (\(M\) still a number per band)
- `units_commensurate=false`
- local CI green under the 2404 gate list
- `mcp_tools_new=0`, no `tickets.yaml` pending, no 2401/FORA/IB reopen

**Not achieved if:**

- production mode flips because of keep-set \(h\) or a comprehend `on_turn`
- `h_budget_phase2` is rewritten to roam leftover “to be safe”
- a token↔node map was added
- residual was wired into `pagerank`
- clamp rewrite uses a second STREAM `pagerank` / WORLD `forward_push`
- clamp rewrite stamps a key the client no longer has
