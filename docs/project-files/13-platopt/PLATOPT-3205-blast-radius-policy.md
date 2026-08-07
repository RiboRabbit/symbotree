# PLATOPT-3205 | Blast-radius & heal policy governor

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
**Depends on:** PLATOPT-3201

## Intent

Encode what the autonomous loop may touch: classifications, max files/intents,
component allow/deny, and hard forbids (edge widen, force-push, STREAM reopen).
Caps PLATOPT-3204-style campaigns so PLATOPT-3206 can close the epic at L4
without inventing policy later. **L5 auto-merge stays out of scope.**

## Policy artifact

Canonical machine-readable policy (committed):

`.symbotree/platopt-policy.json`

Loader / refuse path (Python, no new MCP tool):

`python/symbotree_orchestrator/symbotree_orchestrator/platopt_policy.py`

| Cap / rule | Value |
|------------|-------|
| `max_files_per_apply` | 8 |
| `max_intents_per_apply` | 5 |
| `max_components_per_apply` | 4 |
| Allowed components | §2.4 inventory: core, parser, cache, stream, engine, decoder, daemon, cli, instrument, sast, bootstrap, quant, orchestrator |
| `bug_fix` | route `heal` → closed-loop apply allowed |
| `performance_optimize` | route `optimize` → closed-loop apply allowed |
| `architectural_debt` | route `track_only` → apply refused |
| Hard denies | public edge widen; `ALLOW_TOOLS=all` on public edge; force-push main; STREAM-302 / pack_context schema reopen; cinf/CIOPS reopen; L5 unattended merge; **CLOUD-1610** `fs_identity_plane_split_apply` / `fs_identity_missing_apply` |
| Path denies | `allowlist.rs`, `stream/rank.rs`, `docs/.../10-ciops/` |
| `fs_identity` (CLOUD-1610) | Apply needing local/session bytes allowed only for `local` \| `session`; refuse `plane_split` or missing |

## Operator tie-in (`run_closed_loop`)

1. Load policy via `load_platopt_policy(root)` (or `run_closed_loop_preflight`).
2. Before apply-sandbox, call `evaluate_apply` / `assert_apply_in_policy` with the
   intended files, intents, components, classification, and **`fs_identity`**
   from the MCP tool reply (or pass `mcp_reply=`).
3. Refuse when `allowed` is false — do not call `run_closed_loop` apply.
4. Always assert `main_untouched=true` and `force_push_main=false` via
   `list_promote_status`.
5. Prefer closed-loop over raw `execute_ast_surgery`; surgery still must stay
   inside caps under private-plane `all` only.
6. Closed-loop gate surface also checks `platopt_policy` presence
   (`closed_loop.check_gate_surface`).
7. **CLOUD-1610:** record `fs_identity` + `plane_root_redacted` in campaign /
   heal evidence via `record_fs_identity_evidence`. Remote plane + committed
   fixtures may set `requires_local_or_session_bytes=false`.

Validate: `bash scripts/validate_platopt_policy.sh`

## Deliverables

- [x] Machine-readable policy under `.symbotree/platopt-policy.json`
- [x] Docs + tests refusing out-of-policy apply
- [x] Tie-in notes for `run_closed_loop` operators
- [x] Loader/check used by docs + tests (+ closed-loop gate surface)
- [x] CLOUD-1610 `fs_identity` refuse-on-split + evidence recording helpers

## DoD

- [x] Policy artifact committed
- [x] Tests cover deny cases (file/intent caps; denied component; edge-widen /
      force-push / STREAM reopen / allow-tools-all / L5 / **fs_identity split+missing**)
- [x] No MCP allowlist widening
- [x] L5 still out of scope (`l5_auto_merge: false`)
- [x] Epic cadence/gate closed by PLATOPT-3206 (policy consumed, not redesigned)
