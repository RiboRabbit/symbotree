# UNIFY-2407 — session residual ingest of a pack the wire did not deliver

**Status:** implemented (ingest identity by **rollback** at the 2406 clamp-drop gate; **production `on_turn` stays Phase 2**; keep-set switch remains frozen; comprehend/edit/clamp still do not call `on_turn`; 2405 clamp-envelope / \(B-R_{\mathrm{delivered}}\) restamp refusal stands; 2406 this-pack clear stands; `pagerank` unwired; local CircleCI product parity; cloud GHA/CircleCI billing may be blocked)
**Depends on:** UNIFY-2406 session/wire stamp by clear (PR #327 on `origin/main`)
**Does not:** assign `queries().keep.h_budget` into production `on_turn`; call `on_turn` from comprehend, edit, or clamp; rewrite `pack_turn_h_budget_phase2_this` to \(B-R_{\mathrm{delivered}}\); copy `pack_turn` onto the clamp envelope; undo `clear_pack_turn_phase2_this`; invent a token↔node affine map; wire residual into STREAM-302 `pagerank`; call `global_rank` / `forward_push` on the STREAM graph; smash WORLD + STREAM; add an MCP tool; change `threshold_delta=5` / `DELTA_THETA=5` / cap-99; retune IB \(\theta=80\); persist `pack_turn` on `WorldCommit`; park a successor as `pending`; implement FORA or a QP; tokenize the reply a second time to predict clamp; alias `session_id` as `world_id`; put `world_id` on the clamp envelope

---

## Phase 0 assumptions (locked before coding)

Fluency Read (`locate_known_symbol` / `locate_edit_known_symbol`): `query_ast_node` then `pack_context` comprehend/edit-pack on `pack_context_comprehend`, `bind_stream_ingest_for_world`, `bind_stream_ingest`, `take_last_stream_ingest_reserve` (via comprehend body), `dispatch_tool_with_probes`, `clear_pack_turn_phase2_this`, `pack_turn_honesty`, `record_pack_turn_phase2_this`, `refresh_pack_turn_h_budget`, `peek_pack_turn`. Did not land-first. Did not same-payload-retry `platform.rs` / `world.rs` whole-file comprehend after the first pass.

1. **2403–2406 freezes stand.** Keep-set \(h^{(k)}\) is log/shadow only. Comprehend is not a WORLD ladder turn. Clamp is a **replacement envelope**: \(\texttt{clamped}=\texttt{true}\implies\texttt{wire.pack\_turn}=\bot\). This-pack after clamp-drop is `None` (2406). Do not restamp \(B-R_{\mathrm{delivered}}\). Do not put `pack_turn` on the clamp JSON. Do not undo the 2406 clear.
2. **Two scalars, one production write, one shadow.** \(h^{(2)}_{\mathrm{production}}=B_{\mathrm{tokens}}-R_{\mathrm{WORLD}}\) on WORLD `on_turn` only. \(h^{(2)}_{\mathrm{stamp}}=B-R_{\mathrm{stream}}\) on the pack API (2404), **visible iff `pack_turn` is on the wire**. \(h^{(k)}=\texttt{queries().keep.h\_budget}\) (unit costs, \(B=n/2\); log only).
3. **Hole is real — pack-API ingest vs wire envelope.** `pack_context_comprehend` still, **before** clamp: `take_last_stream_ingest_reserve()` → `bind_stream_ingest_for_world` (mutates `PackTurnResidual.stream`) → `record_pack_turn_phase2_this` → `payload["pack_turn"]=peek_pack_turn_honesty`. 2406 Nones **one** `Option<f64>`. It does not unbind STREAM ingest. After the same r00 dispatch \(B=20\) that 2406 measured: this-pack `None`, honesty \(h^{(2)}\) falls back to roam slack, **but** `stream_n` / `h_budget_keep` still come from the clamped-away pack (unclamped r00: \(n_{\mathrm{stream}}=1951\), \(h^{(k)}=0.5\)). The client cannot read those keys (`pack_turn` absent on the wire).
4. **Defer bind is not honest at the clamp site.** Clamp token-counts the inner payload **including** `pack_turn`. Honesty stamp requires bind first (`peek_pack_turn_honesty` reads `stream.reserve.len()`). Omitting `pack_turn` from the inner payload changes the clamp decision at the margin. Stamping roam-era honesty before bind would lie on the **unclamped** wire. Predicting clamp with a second `ApproxCl100kTokenizer.count` is \(O(|\mathrm{reply}|)\) **on top of** the clamp already paid — refused. Direct library `pack_context()` never hits dispatch clamp and must still bind (2402/2404).
5. **Rollback is available without the forbidden maps.** Same 2406 gate (“this reply dropped `pack_turn`” + live `world_id`). Dispatch-scoped snapshot of the **prior** `PackTurnResidual` + threshold + keep, then bind as today so clamp sees the same payload. On drop: restore prior; 2406 still Nones this-pack. No second STREAM walk, no second tokenize, no `on_turn`, no `WorldCommit`, no new MCP field, no `pack_turn` on the clamp envelope.

**Gate:** “clamp-drop is also an ingest-identity layer; rollback is a dispatch-scoped clone of the prior `PackTurnResidual` at bind, restored at the 2406 gate.”

---

## What shipped

| Path | Change |
|---|---|
| `DispatchStreamIngestGuard` | Thread-local flag + one-turn snapshot. Armed only in `dispatch_tool_with_probes`. Library `pack_context()` unarmed. Drop discards on inner `Err`. |
| `bind_stream_ingest_for_world` | When the flag is armed, clone prior `pack_turn` / threshold / keep **before** overwrite. \(O(n_{\mathrm{stream,prior}}+n_{\mathrm{roam}})\). After land+roam, \(n_{\mathrm{stream,prior}}=0\). |
| `rollback_stream_ingest_for_world` | \(O(1)\) pointer swap of the already-cloned prior object. Never calls `on_turn`. Never writes `control_mode`. Never restamps \(B-R_{\mathrm{delivered}}\). Does not restore this-pack (2406 `None` stands). |
| `dispatch_tool_with_probes` | Arm guard before inner. After clamp, same 2406 gate: clear this-pack **and** rollback ingest. Else discard snapshot. |
| `unify_2407_dispatch_clamp_rollbacks_stream_ingest_to_post_roam` | Land+roam+`dispatch_tool` comprehend \(B=20\): wire `pack_turn` absent, this-pack `None`, session `stream_n` / `h_budget_keep` equal post-roam (`0` / `None`), ladder = post-roam. Then unclamped r00 still \(7852\) when \(R=148\) and **does** bind (`stream_n=1951`, keep \(0.5\)). Snapshot is **before** the follow-up pack. |
| `unify_2407_clamped_edit_does_not_rollback_stream_ingest` | Prior unclamped comprehend ingest survives a subsequent `dispatch_tool` edit (edit never had `pack_turn`). |
| 2402/2403/2404/2405/2406 tests | Kept. Overload-band \(M\) table not replaced. |

No production assignment of `pack_turn_h_budget_keep`. No comprehend/edit/clamp `on_turn`. `mcp_tools_new=0`. `tickets.yaml` untouched.

---

## Honesty table

| Path | `clamped` | Client `pack_turn` | Session this-pack | Session `stream_n` / \(h^{(k)}\) | \(h^{(2)}\) honesty | Production ladder |
|---|---|---|---|---|---|---|
| Unclamped r00 `pack_context()` | no | present | `Some(8000-148=7852)` | \(1951\) / \(0.5\) | \(7852\) (2404) | unchanged |
| Unclamped r03 `pack_context()` | no | present | `Some(8000-153=7847)` | \(1771\) / keep | \(7847\) (2404) | unchanged |
| Dispatch comprehend \(B=20\) (r00) | **true** | **absent** | **`None` (2406)** | **post-roam \(0\) / `None` (2407 rollback)** | fallback = last production roam slack | unchanged (2405 invariant) |
| Dispatch edit \(B=20\) after unclamped comprehend | may be true | **absent** (never stamped) | **still `Some(B-R_{\mathrm{stream}})`** | **still this pack \(1951\) / \(0.5\)** | n/a on wire | unchanged |

`units_commensurate` stays `false` on every payload that still carries `pack_turn`.

Do **not** claim \(n_{\mathrm{stream,session}}=n_{\mathrm{stream,wire}}\) when `wire.pack_turn=\bot`; the wire has no such key. The claim is session-vs-**last-delivered-pack**.

---

## Mathematical claim

**Identity of production.** `mapped_unify_inputs` still sets `h_budget: (budget as f64) - (self.retained_tokens as f64)`. Comprehend, edit, and clamp do not call `on_turn`. Rollback does not write `control_mode`. Lyapunov we are **not** breaking: one production `on_turn` per WORLD-mutating turn; \(V(r)=\|r\|_1\) still only ingested from WORLD push. STREAM ingest sets \(r=0\) and does not push. Rolling that ingest back is not a ladder turn. Writing `control_mode` is. 2406’s clear of a sibling `Option<f64>` stays.

**Session/wire identity (2406, stands).**

\[
\texttt{clamped}=\texttt{true} \land \texttt{wire.pack\_turn}=\bot
\implies
\texttt{pack\_turn\_h\_budget\_phase2\_this} := \texttt{None}.
\]

**Session ingest identity (this ticket).**

\[
\texttt{session.stream after clamp-drop}
=
\texttt{session.stream after roam}
\]

and the next **unclamped** comprehend still binds \(\pi_{\mathrm{PR}}\) (2402).

**Why not defer.** Let \(R_{\mathrm{inner}}\) be the token count clamp sees. Today \(R_{\mathrm{inner}}\) includes `pack_turn`. A defer that omits `pack_turn` until after the clamp decision yields \(R'_{\mathrm{inner}}<R_{\mathrm{inner}}\) and can flip \(\mathbf{1}[R>B]\) at the margin. A second `count` to predict that flip is refused. Therefore bind-before-clamp stays; identity is restored by rollback.

**Shadow.** Overload-band \(M\) is unchanged (2404 test). This ticket does not re-measure Fast-only \(M\) and call it new.

**Complexity.** 2406 clear is \(O(1)\). Dispatch-scoped clone of the prior object is \(O(n_{\mathrm{stream,prior}}+n_{\mathrm{roam}})\); restore is \(O(1)\) take+assign. No STREAM walk, no WORLD `forward_push`, no second tokenize. One-step invariant remains \(O(1)\) field compares.

---

## Stress-test

- **Where the analogy breaks:** if you skip `bind_stream_ingest` / roll back on **every** `clamped=true` reply, you will also skip after a clamped **query_ast_node** / SAST / land / **edit** that never ingested. Gate skip/rollback the same way 2406 gated clear: “this reply dropped `pack_turn`” and live `world_id`, not `clamped` alone. Test: `unify_2407_clamped_edit_does_not_rollback_stream_ingest`. Direct library `pack_context()` never hits dispatch clamp — it must still bind (2402). Dual path is a feature of the layer split, not a bug to smash.
- **Where it scales badly:** cloning `PackTurnResidual.stream` (length \(n_{\mathrm{stream}}\sim 2\times 10^3\) on r00, much larger on `platform.rs`) on every comprehend “just in case clamp fires” is \(O(n)\) extra memory per call for a path that is rare at default \(B=8000\). This ticket clones **only** on the product `dispatch_tool` path, and after land+roam the prior stream is empty (\(n_{\mathrm{stream,prior}}=0\)), so the extra clone is \(O(n_{\mathrm{roam}})\). Defer would be cheaper but is not honest at the clamp site (Phase 0). Forcing `budget_tokens=20` on **land** is `land_budget_floor`, not this path.
- **Simpler approach that can outperform:** **do not unbind.** Keep 2404’s pack-API ingest, 2405’s wire drop, 2406’s this-pack `None`, and document that `stream_n` / `h_budget_keep` are pack-API layer, not wire layer. That remains a valid freeze if rollback had required a second tokenize, a new MCP field, `on_turn`, or `WorldCommit`. Here rollback is honest at the clamp site, so identity is the cheaper map than leaving a mismatched generative model of a body that is not on the wire. Do not defend “every session object must match the truncated preview” past a site that cannot see clamp without a second pack.
- **`session_id` alias:** not opened. Stamp and clear already share dispatch `world_id` from the request JSON. A client that sent `world_id` to comprehend-inner and omitted it at dispatch is a different hole.

[Cognitive Neuroscientist]: Homeostasis here is **negative feedback on a scalar budget**, not “the system got smarter.” Predictive-processing analogue (named, then dropped): `PackTurnResidual.stream` is a generative model of the STREAM the client was just packed. After clamp drop it is a **mismatched generative model** of a body that is not on the wire. Rolling the object back restores identity of \(n_{\mathrm{stream}}\) and \(h^{(k)}\) the same way 2406’s `None` restored identity of \(h^{(2)}\). Assigning \(h^{(k)}\) into production `on_turn` is still forbidden.

---

## Local CI (product parity; cloud GHA/CircleCI billing-blocked; this is the merge gate)

Plasticity unset/0. `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (thread-local inits `const { Cell::new(false) }` / `const { RefCell::new(None) }`) |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 cargo test --workspace` | PASS (0 failed). Daemon lib **469/469** (2406 467 + 2 `unify_2407_*`). Core lib **53/53**. Stream lib **33/33**. Parser 55/55 under workspace parallelism. |
| `cargo test -p symbotree-parser -- --test-threads=1` | PASS 55/55 lib + 3 polyglot (env-race flake not "fixed") |
| ruff + `SYMBOTREE_SKIP_LIVE=1 pytest -m 'not integration'` | PASS 626 passed, 18 deselected |
| `bootstrap.sh` ×2 | PASS, `BOOTSTRAP2_SECONDS≈0.005` |
| differential SAST vs `origin/main` | PASS `finding_count=0` `failed=0` `--fail-on-findings` exit 0 on 2 changed Rust files (`platform.rs`, `world.rs`). MCP `run_sast_scan` on the same two: `failures=0`, `mcp_tools_new=0`. |
| Allowlist | PASS `mcp_tools_new=0`; `tickets.yaml` untouched |

2401 / 2402 / 2403 / 2404 / 2405 / 2406 / Phase 1–4 / STREAM freeze / SMT still hold via existing tests (not deleted). Measured 2407 rows (snapshot **before** follow-up unclamped `pack_context()`): dispatch \(B=20\) r00 `clamped=true` `wire.pack_turn=absent` this-pack `None` `roam_stream_n=0` `after_clamp_stream_n=0` honesty \(h^{(2)}=4576=\) roam slack mode `fast` \(k=0\); unclamped follow-up \(h^{(2)}=7852\) `stream_n=1951`; clamped edit `edit_clamped=true` `stream_n=1951` keep \(0.5\).

---

## End-state (falsifiable)

**Achieved iff** all of:

- production `on_turn` never received `queries().keep.h_budget`
- comprehend/edit/clamp did not call `on_turn` (`unify_2405_*` + `unify_2406_*` + `unify_2407_*` green)
- 2406 this-pack `None` after clamp-drop still holds
- ingest/wire identity: session `stream_n` / `h_budget_keep` restored to post-roam after clamp-drop, reproduced **before** a follow-up unclamped pack (`unify_2407_dispatch_clamp_rollbacks_stream_ingest_to_post_roam`)
- 2404 overload-band test still green (\(M\) still a number per band)
- 2405 clamp-drop tests still green (wire still has no `pack_turn` when `clamped=true`)
- unclamped r00 stamp still \(7852\) when \(R=148\), and that pack **does** bind (`stream_n=1951`)
- local CI green under the 2406 gate list
- `mcp_tools_new=0`, no `tickets.yaml` pending, no 2401/FORA/IB/2405/2406-refusal reopen

**Not achieved if:**

- production mode flips because of keep-set \(h\) or a comprehend/clamp `on_turn`
- `h_budget_phase2` is rewritten to \(B-R_{\mathrm{delivered}}\) or the 2406 clear is removed “to keep ingest”
- `pack_turn` is copied onto the clamp envelope
- a token↔node map was added
- residual was wired into `pagerank`
- ingest skip/rollback uses a second STREAM `pagerank` / WORLD `forward_push` / second tokenize
- the 2407 test only looks at session *after* an unclamped `pack_context()` (that hides the split)
