# ENGINE-405 — Interpret honesty: no_supported_match is not failure

**Status:** Implemented
**Epic:** ENGINE-400
**Product:** Neuro-symbolic engine
**Depends on:** ENGINE-401 routing report; mock interpret (no invented `secure_node`)

## How this was found

Astra was asked source-free, out-of-band questions (category error, observer
effect, identity across time, soundness vs meaning, loop fixed points,
authority laundering). No repository paths or source were sent.

It said:

- Empty after a completed search is a **third thing** — not safety, not a
  backend crash. Return a successful structured `no_supported_match`.
- A selected Cloud/Local name must not launder authority onto a mock.
  Report `{requested, actual}`.
- Those two ship together as one honesty ticket. Do **not** flip SMT
  defaults or stop the ENGINE-401 VRAM stress loop.
- Profound-but-harmful if shipped now: hash-only ontology, whole-program
  semantic-equivalence before any repair, autonomy-until-absolute-safety.

## Change

1. `MockBackend::interpret` returns `Ok([])` when no insecure / alloc / risk
   pattern matches. `EmptyIntents` stays for true protocol failures.
2. `IntentRoutingReport` stamps:
   - `backend` — requested / selected (unchanged)
   - `actual_backend` — interpreter that produced intents (`Mock` while
     Cloud/Local still delegate)
   - `no_supported_match` — successful empty search
   - `observation_partial` — `pre_threshold_count > symbol_count` (STREAM-302
     dropped nodes; the ranked view is not the whole program)
3. `IntentBackend::actual_kind` defaults to `kind()`; Cloud/Local override to
   `Mock` until a real runtime is linked.

## Out of scope

- SMT `smt_gate` default remains opt-in.
- `run_autonomous_edit_loop` remains a VRAM soak (`smt_gate: false`).
- No apply-boundary rebind of stale hashes (ENGINE-406 candidate).
- No `approval_scope` string on SMT verdicts (ENGINE-407 candidate).
