# AGENT-3722 | Self-evolution runbook

**Status:** Implemented (Phase 4). Scheduled SOP. Not a playbook. Not hot-path SGD.  
**Product:** Agent Affinity — one Fluency mission per self-dev turn.  
**Does not:** add a 21st playbook; refuse fresh `implement` without a prior Council `done`; reopen `next_open(47..51)`; widen public `autonomy-edge`; rewrite the maturity pin; auto-merge `main`.

Charter Claim I: one self-dev turn is one Fluency mission. Escape (durable apply without Verify) \(=0\). L5 false-promote \(=0\). Pin rewrite without Cal \(=0\).

---

## When to run

Use this loop when a **lexicon product-ask** is about changing Fluency / playbooks / pack / heal / surgery / world / allowlist / soak / daemon / closed_loop. Do **not** run it on every chat turn. Do **not** chain soak onto compile. Soak is a scheduled coverage mission (AGENT-3708).

Unbound product-asks (`improve the frobnicator`) still explore. Job A (`edit path::name`) and Mut (exact K_core kind) stay their own rails.

---

## The loop (five compiles)

```text
product-ask ──► council (or Read) ──► STOP on done
                      │
                      ▼  new goal only
                 ponytail implement ──► Job A / Mut if named
                      │
                      ▼
                 verify_on_apply ──► scheduled soak ──► pin iff Cal
```

### 1. Product-ask (lexicon FILE bound)

Compile first.

| Wording | Playbook | Ĵ | First call |
|---------|----------|---|------------|
| `how should we` / `architect` / `design` / `/plan` | `council_design` | 90 | `pack_context` mode=`comprehend` on the bound FILE |
| `improve` / `understand` / `how does` / `review` | `comprehend_known_file` | 80 | same pack, no land |
| unbound improve | `explore_unknown_crate` | 1623 | land → roam a **file** |

Never `execute_ast_surgery` from Design or Read. Never land on a bound FILE.

Live lock (this ticket):

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- \
  compile --goal "how should we design the fluency self-evolution loop"
# → council_design Ĵ=90 land_emitted=false
```

### 2. Same design goal + `--last-reply` → `done`

After the Design pack:

```text
… compile --goal "<same design goal>" --last-reply '<pack json>' --last-call '<pack call>'
# → continuation_kind=done  next_calls=[]  upgrade_path=ponytail_implement
# Face: "Stop. No next tool call."
```

**Stop.** Do not Mut the design goal. Do not auto-implement.

### 3. New implement / yagni goal → Ponytail

A **new** goal that contains `implement` / `yagni` / `shortest diff` / `/simplify`:

```text
… compile --goal "implement the fluency self-evolution runbook"
# → ponytail_implement Ĵ=240
# next_calls: query_ast_node → pack_context mode=comprehend
```

Never land. Never `execute_ast_surgery` first. After the reuse pack, `--last-reply` is `done` again. Then climb YAGNI → in-tree → stdlib → installed dep → one line → minimum code.

Upgrade from the reuse pack only when the **new** goal names it:

- `edit path::name` → Job A (`locate_edit_known_symbol`, Ĵ=220)
- exact K_core kind (`parameterized_query`, `heal_off_by_one`, …) → `mutate_via_template` (Ĵ=270), `dry_run=true`

Passing the Council `--last-call` (note contains `council_design`) on the new implement goal `advance`s to the reuse query. It does **not** emit surgery.

**YAGNI lock:** do **not** add an orchestrator node that refuses a fresh implement without a prior Council `done` on the same FILE. That would steal legal Ponytail (`implement` is sufficient).

### 4. Verify

After Mut / apply-shaped work, compile Verify. Soft-admit is forbidden.

```text
… compile --goal "verify this"
# → verify_on_apply Ĵ=160
# next_calls: query_ast_node → execute_ast_surgery dry_run=true
```

Mut already appends a Verify bundle after `dry_run`. Standalone `verify` / `verify_on_apply` / `verify bundle` selects the same Ver playbook. `applied=0` on Verify fail or timeout. Escape \(=0\).

### 5. Soak (scheduled, not hot-path)

Coverage soak is its own mission. Do not append soak calls onto Design / Ponytail / Verify.

```text
… compile --goal "scheduled e-infinity soak for hub coverage"
# → scheduled_e_infinity_soak Ĵ=2800 land_emitted=true
# land + ≤7 force-unseen roams; stop on meets_floor or soak_aborted_overload
```

Land here is correct: soak is not a known `path::name` and not a lexicon Design/Read. Pin rewrite only if Cal passes **and** `SYMBOTREE_MISSION_Q_LOAD=1`. Default compile stays argmin-Ĵ. L5 stays unlock-gated (`human_unlock_3710_l5`) and never auto-merges `main`.

---

## Cost and honesty

\(J=T+50S+200E\). Follow `next_calls[]` in order. Face is a derived envelope, not a tool.

- `context_loss=true` → re-pack lower threshold.
- `clamped=true` → narrow. Never retry the same payload.
- `same_payload_retry` → stop inventing.
- `not_found=true` → comprehend the file.
- Face `upgrade_path=ponytail_implement` → **new** implement goal.

\(\Gamma\) vs land on a lexicon Design pack: \(1623/90=18.03\). Certified claim: agents can run this loop on this repo with \(\Gamma\ge 6\) vs land on lexicon product-asks.

---

## Refuse

| Temptation | Why not |
|------------|---------|
| Persona playbook / vendor leak body | 3721 D-lock + 3722 Face is first-party |
| 21st playbook for “self-evolve” | loop is five existing selects; \|P\|=20 |
| MCP tool `mission` | `mcp_tools_new=0` |
| Silent Mut after Council `done` | 3721 Phase 4; Face says stop |
| Block implement without prior Council | steals Ponytail |
| Soak on every compile | scheduled; Ĵ=2800 |
| Hot-path SGD / pin rewrite | 3711 fail-closed |
| Phase 5 Face-shape \(Q\) | Phase 3 F15–F18 all 1.0; no residual shape miss |
| Public `SYMBOTREE_ALLOW_TOOLS=all` | edge stays inspection-only |

---

## CI lock

`run_self_evolution_eval` (Rust + Python) compiles the five Fluency goals above plus a fresh implement without a prior Council pack, then the same Design → `done` loop on every non-stealing lexicon FILE (`pack_context`/`platform.rs`, `world`, `allowlist`, `daemon`, `closed_loop`) and Ponytail implement on `pack_context` / `world` / `allowlist`. It asserts playbook / land / surgery-first / `done` / Face fingerprint clean / `lexicon_design_ok` / `lexicon_implement_ok` / `lexicon_file_count=5` / `|P|=20`. Tests: `fluency_3722_self_evolution_runbook_loop`. They do not open a live soak and do not apply. Skip design goals that say `soak` / `heal` / `sast` / `surgery` — those steal other playbooks.

This AGENT-3722 session walked the recipe on Fluency, then on `pack_context` (`platform.rs`): Design → pack → `done` → new implement (named miss on `compile_mission` → comprehend FILE → `done`) → YAGNI generalized the eval so the recipe is not Fluency-only.
