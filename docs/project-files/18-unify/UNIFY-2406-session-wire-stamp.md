# UNIFY-2406 — session/wire identity of the this-pack stamp after clamp drop

**Status:** implemented (session/wire identity by **clear**; **production `on_turn` stays Phase 2**; keep-set switch remains frozen; comprehend/edit/clamp still do not call `on_turn`; 2405 clamp-envelope / \(B-R_{\mathrm{delivered}}\) restamp refusal stands; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2405 clamp-honest stamp (PR #326 on `origin/main`)
**Does not:** assign `queries().keep.h_budget` into production `on_turn`; call `on_turn` from comprehend, edit, or clamp; rewrite `pack_turn_h_budget_phase2_this` to \(B-R_{\mathrm{delivered}}\); copy `pack_turn` onto the clamp envelope; invent a token↔node affine map; wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); persist `pack_turn` on `WorldCommit`; park a successor as `pending`; implement FORA or a QP; reopen 2401/2403/2404/2405

---

## Phase 0 assumptions (locked before coding)

Fluency Read (`locate_known_symbol` / `locate_edit_known_symbol`): `query_ast_node` then `pack_context` comprehend/edit-pack on `dispatch_tool_with_probes`, `apply_response_budget_clamp`, `record_pack_turn_phase2_this`, `pack_turn_honesty`, `peek_pack_turn_honesty`, `pack_context_comprehend`. Did not land-first.

1. **2403/2404/2405 freezes stand.** Keep-set \(h^{(k)}\) is log/shadow only. Comprehend is not a WORLD ladder turn. Clamp is a **replacement envelope**: `clamped=true` \(\implies\) `wire.pack_turn=\bot`. Do not restamp \(B-R_{\mathrm{delivered}}\). Do not put `pack_turn` on the clamp JSON.
2. **Two scalars, one production write, one shadow.** \(h^{(2)}_{\mathrm{production}}=B_{\mathrm{tokens}}-R_{\mathrm{WORLD}}\) on WORLD `on_turn` only. \(h^{(2)}_{\mathrm{stamp}}=B-R_{\mathrm{stream}}\) on the pack API (2404), **visible iff `pack_turn` is on the wire**. \(h^{(k)}=\texttt{queries().keep.h\_budget}\) (unit costs, \(B=n/2\); log only).
3. **Hole is real.** `pack_context_comprehend` calls `record_pack_turn_phase2_this(wid, budget, stream_tokens_total)` **before** clamp. `dispatch_tool_with_probes` then `apply_response_budget_clamp`. When `original_tokens > effective_budget`, clamp builds a new object **without** `pack_turn`. Session `pack_turn_h_budget_phase2_this` stayed `Some(B_{\mathrm{req}}-R_{\mathrm{stream}})` (illustrative: \(B=20\), \(R=148\) \(\Rightarrow\) \(-128\)).
4. **`world_id` is honestly at dispatch.** Same \(O(1)\) extract as `budget_tokens`: `arguments.get("world_id")` **before** `arguments` is moved into `dispatch_tool_inner`. Existing JSON field on the request. Not a new MCP tool. Not stuffed onto the clamp envelope.

### Clamp-drop is a session-clear layer

[Senior Developer / Systems Architect]. The 2405 hole left one layer later: **session vs wire**. Clamp maps the **wire**. `record_pack_turn_phase2_this` maps the **session**. Measuring only the follow-up unclamped `pack_context()` hides the split by overwriting the scalar with \(8000-R_{\mathrm{stream}}\).

[Applied Mathematician]. 2405 Fast \(M=0\) and clamp-drop of `pack_turn` do **not** imply session/wire identity. Let \(h^{(2)}_{\mathrm{session}}=B_{\mathrm{req}}-R_{\mathrm{stream}}\) after comprehend and before any clear. At dispatch \(B=20\), r00 \(R=148\):

\[
h^{(2)}_{\mathrm{session}}=-128 \neq h^{(2)}_{\mathrm{production}}\quad\text{(roam leftover)}
\neq 8000-148=7852 \neq B-R_{\mathrm{delivered}}.
\]

Clear is not a rewrite of the scalar to a new \(h\). After clear:

\[
h^{(2)}_{\mathrm{honesty}} =
\begin{cases}
B-R_{\mathrm{stream}} & \text{unclamped pack-API, this-pack }\texttt{Some} \\
h^{(2)}_{\mathrm{production}} & \text{this-pack }\texttt{None}\text{ (2404 fallback)}
\end{cases}
\]

[Algorithmic Master]. Clear of one `Option<f64>` is \(O(1)\). Extracting `world_id` from the existing request JSON is \(O(1)\). No second tokenize, no STREAM walk, no WORLD `forward_push`. One-step invariant remains \(O(1)\) field compares.

[Cognitive Neuroscientist]. Homeostasis here is **negative feedback on a scalar budget**, not “the system got smarter.” Predictive-processing analogue (named, then dropped): the session this-pack scalar is a prediction of slack the client got. After clamp drop it is a **mismatched generative model** of a key that is not on the wire. Clearing `None` restores “no this-pack override \(\Rightarrow\) honesty falls back to last production `UnifyInputs.h_budget`.” That is not a ladder turn.

Lyapunov claim we are **not** breaking: one production `on_turn` per WORLD-mutating turn; \(V(r)=\|r\|_1\) still only ingested from WORLD `forward_push`. Clear of a sibling `Option<f64>` is not a ladder turn. Writing `control_mode` is.

**Gate:** “this reply dropped `pack_turn`” (`inner_had_pack_turn` \(\land\) `clamped=true` \(\land\) `wire.pack_turn=\bot`) plus live `world_id`. Not `clamped` alone.

---

## What shipped

| Path | Change |
|---|---|
| `clear_pack_turn_phase2_this` | \(O(1)\) `None` of the this-pack override. Never calls `on_turn`. Never writes `control_mode`. Never restamps \(B-R_{\mathrm{delivered}}\). |
| `dispatch_tool_with_probes` | Read `world_id` before the `arguments` move. After clamp, if this reply dropped `pack_turn`, clear. |
| `peek_pack_turn_h_budget_phase2_this` | `cfg(test)` raw `Option<Option<f64>>` so tests snapshot session **before** an unclamped follow-up pack. |
| `unify_2406_dispatch_clamp_clears_this_pack_session_wire` | Land+roam+`dispatch_tool` comprehend \(B=20\): wire `pack_turn` absent, session this-pack `None`, honesty fallback = roam \(h^{(2)}\), ladder = post-roam. Then unclamped r00 still \(7852\) when \(R=148\). |
| `unify_2406_clamped_edit_does_not_clear_this_pack` | Prior unclamped comprehend stamp survives a subsequent `dispatch_tool` edit (edit never had `pack_turn`). |
| 2402/2403/2404/2405 tests | Kept. Overload-band \(M\) table not replaced. |

No production assignment of `pack_turn_h_budget_keep`. No comprehend/edit/clamp `on_turn`. `mcp_tools_new=0`. `tickets.yaml` untouched.

---

## Honesty table

| Path | `clamped` | Client `pack_turn` | Session this-pack | \(h^{(2)}\) honesty / client | Production ladder |
|---|---|---|---|---|---|
| Unclamped r00 `pack_context()` | no | present | `Some(8000-148=7852)` | \(7852\) (2404) | unchanged |
| Unclamped r03 `pack_context()` | no | present | `Some(8000-153=7847)` | \(7847\) (2404) | unchanged |
| Dispatch comprehend \(B=20\) (r00) | **true** | **absent** | **`None` (2406 clear)** | fallback = last production roam slack | unchanged (2405 invariant) |
| Dispatch edit \(B=20\) after unclamped comprehend | may be true | **absent** (never stamped) | **still `Some(B-R_{\mathrm{stream}})`** | n/a on wire | unchanged |

`units_commensurate` stays `false` on every payload that still carries `pack_turn`.

---

## Mathematical claim

**Identity of production.** `mapped_unify_inputs` still sets `h_budget: (budget as f64) - (self.retained_tokens as f64)`. Comprehend, edit, and clamp do not call `on_turn`. Clear does not write `control_mode`. Proof: `unify_2405_*` and `unify_2406_*` assert `control_mode`, `overload_streak_k`, and `last_unify_inputs.h_budget` equal the post-roam snapshot; 2403/2404 tests still green; grep: no assignment of `pack_turn_h_budget_keep` into `on_turn`.

**Session/wire identity (this ticket).** When clamp fires on a reply that carried `pack_turn`:

\[
\texttt{clamped}=\texttt{true} \land \texttt{wire.pack\_turn}=\bot
\implies
\texttt{pack\_turn\_h\_budget\_phase2\_this} := \texttt{None}.
\]

This is **not** \(h^{(2)}_{\mathrm{session}} := B - R_{\mathrm{delivered}}\) and **not** \(\min(R_{\mathrm{stream}},B)\).

**Shadow.** Overload-band \(M\) is unchanged (2404 test). This ticket does not re-measure Fast-only \(M\) and call it new.

---

## Stress-test

- **Where the analogy breaks:** if you clear this-pack on **every** `clamped=true` reply, you will also clear after a clamped **query_ast_node** / SAST / land / **edit** that never stamped this-pack. Gate the clear on “this reply dropped `pack_turn`”, not on `clamped` alone. Test: `unify_2406_clamped_edit_does_not_clear_this_pack`.
- **Where it scales badly:** forcing `clamped=true` with `budget_tokens=20` on **land** is `land_budget_floor`, not a comprehend clamp (2405). Use comprehend dispatch after land. Do not pack `platform.rs` unless a default-\(B=8000\) clamp is required; r00+\(B=20\) is the same replacement map.
- **Simpler approach that can outperform:** **do not clear.** Keep 2404’s pack-API \(B-R_{\mathrm{stream}}\) as session state, keep 2405’s wire drop, and document that `peek_pack_turn_honesty` is pack-API layer, not wire layer. That is a valid Phase 0→N path **if** `world_id` is not honestly at the clamp site. Here `world_id` **is** at dispatch, so clear is the cheaper identity. Do not defend “every layer restamps or clears slack” past a site that cannot see `world_id` without a second pack or a new MCP field.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **467/467** (2405 465 + 2 `unify_2406_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 lib + 3 polyglot (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 623 passed, 3 skipped, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `BOOTSTRAP2_SECONDS=0.005` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `failed=0` `--fail-on-findings` exit 0 on 2 changed Rust files (`platform.rs`, `world.rs`). MCP `run_sast_scan` on the same two: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `mcp_tools_new=0`; `tickets.yaml` untouched |

2401 / 2402 / 2403 / 2404 / 2405 / Phase 1–4 / STREAM freeze / SMT still hold via existing tests (not deleted). Measured 2406 rows: dispatch \(B=20\) r00 `clamped=true` `wire.pack_turn=absent` session this-pack `None` honesty fallback `roam_h=4576` mode `fast` \(k=0\); unclamped follow-up \(h^{(2)}=7852\) when \(R=148\); clamped edit `edit_clamped=true` this-pack still `7852`.

---

## End-state (falsifiable)

**Achieved iff** all of:

- production `on_turn` never received `queries().keep.h_budget`
- comprehend/edit/clamp did not call `on_turn` (`unify_2405_*` + `unify_2406_*` green)
- session/wire identity is this-pack `None` after clamp-drop, reproduced **before** a follow-up unclamped pack (`unify_2406_dispatch_clamp_clears_this_pack_session_wire`)
- 2404 overload-band test still green (\(M\) still a number per band)
- 2405 clamp-drop tests still green (wire still has no `pack_turn` when `clamped=true`)
- unclamped r00 stamp still \(7852\) when \(R=148\)
- local CI green under the 2405 gate list
- `mcp_tools_new=0`, no `tickets.yaml` pending, no 2401/FORA/IB/2405-refusal reopen

**Not achieved if:**

- production mode flips because of keep-set \(h\) or a comprehend/clamp `on_turn`
- `h_budget_phase2` is rewritten to \(B-R_{\mathrm{delivered}}\) or to roam leftover “to be safe”
- `pack_turn` is copied onto the clamp envelope
- a token↔node map was added
- residual was wired into `pagerank`
- clear/restamp uses a second STREAM `pagerank` / WORLD `forward_push`
- the 2406 test only looks at session *after* an unclamped `pack_context()` (that hides the split)
