# AGENT-3710 — L5 promote path (human / PoA unlock-gated)

## Assumptions (locked before coding)

1. **Unlock semantics:** env `SYMBOTREE_HUMAN_UNLOCK_3710_L5` **or** `.symbotree/human_unlock_3710_l5.json` with stable schema (`granted` / `status:granted`, `authority`, `granted_at`, optional `grant_text_sha256`). Product verbal grant in this session authorizes implementation; runtime still requires artifact/env for `promote_ready=true`.
2. **What L5 may do when unlocked + gates green:** set `promote_ready=true`, emit `HUMAN_MERGE.json` / PR status for **human** merge; never push or merge `main` from the daemon.
3. **What L5 must refuse:** unlock absent; Verify fail; CI regression; fixture-only corpus; lease/OVERSEER deny; `force_regression` path (rollback, not promote).
4. **Complexity class:** gate check \(O(1)\) unlock + \(O(|G|)\) CI gate list already discovered; no full-repo pack.
5. **Playbook / \(\hat J\):** `l5_promote_human` with \(\hat J=175\) — does not displace Job A known-symbol (\(\hat J=220\)); bare “promote” still selects `closed_loop_status` (\(\hat J=180\)).
6. **Not substitutes:** `human_unlock_3523_multi_host_soak` and maturity-retrain unlocks do **not** admit L5.

## Formal claim

\[
\mathbf{1}\{\mathrm{L5\_promote}\}
=
\mathbf{1}\{\mathrm{unlock\_present}\}
\cdot
\mathbf{1}\{\mathrm{verify\_bundle\_ok}\}
\cdot
\mathbf{1}\{\mathrm{CI\_green}\}
\cdot
\mathbf{1}\{\mathrm{lease+OVERSEER\_ok}\}
\cdot
\mathbf{1}\{\neg\mathrm{fixture\_only}\}
\]

plus apply ∧ ¬rollback ∧ ¬force_regression ∧ main_untouched ∧ `false_promote_to_main=0`.

Always: \(\mathrm{false\_promote\_to\_main}=0\); \(\mathrm{unlock\_absent}\Rightarrow\mathrm{L5\_refused}\).

## Design answers (twelve lenses, fused)

### [Systems Architect]
L5 is a **promote-stage admission gate** on existing rails (`run_closed_loop` → `list_promote_status`), not a new MCP tool. Interface: unlock resolve → conjunction → optional `HUMAN_MERGE.json`. Failure isolation: sandbox-only materialization; `main` never mutated; fleet KPI `w4_promote_ready_l5` remains a separate claim surface.

### [Senior Developer]
State machine: analyze→queue→heal→verify→promote→**L5 gate**. Soft-admit banned. Demo/`samples/`/`fixtures/` ⇒ `fixture_only=true`. Non-fixture soak uses `skip_heal` + `promote_mappings` for evidence without inventing heal success.

### [Applied Mathematician]
Indicator product above; estimator for false promote is a count that must stay exactly 0 (not a rate). Unlock check is Bernoulli gate with fail-closed prior (absent ⇒ refuse).

### [Cognitive Neuroscientist]
Unlock = exogenous authorization (attention/permission scarce). Fixture-only refuse = refuse to generalize from lab fixtures to production cortex. Error-tolerant: refuse codes are explicit, not silent.

### [AI/ML Specialist]
No hot-path SGD / maturity overwrite (`LOAD=0`). L5 is inference-time policy, not learning. Overfitting risk addressed by WORLD-3405 fixture gate.

### [Algorithmic Master]
\(O(1)\) env/file unlock; fixture path scan \(O(|M|)\) over already-built mappings; CI gates \(O(|G|)\) already paid in analyze. No \(\Theta(N)\) pack.

### [Out-of-the-Box]
Constraint-as-feature: requiring unlock **and** non-fixture prevents “demo green ⇒ ship to main” — the dress-rehearsal success is not the production admission token.

### [Master Roadmapper]
Ship: unlock resolve + evaluate + honesty fields + tests + playbook. Stub: live post-redeploy matrix. Next: AGENT-3711 offline Q/σ (out of scope).

### [Ultra-Realistic Creative]
Concrete refuse: agent runs demo apply with unlock absent → `l5_refuse_code=l5_unlock_absent`, `promote_ready=false`, sandbox PR still exists for inspection, `HUMAN_MERGE.json` absent. With unlock + non-fixture green → `HUMAN_MERGE.json` says `auto_merge=false`.

### [QA Architect / Engineer / Specialist]
| Layer | Cases |
|-------|-------|
| Unit | conjunction falsifiers; unlock artifact parse |
| Integration | unlock absent; fixture-only+unlock; non-fixture promote_ready; force_regression; dry_run |
| Playbook | `l5_promote_human` Full; Job A / closed_loop_status non-steal |
| Live (post-redeploy) | matrix in evidence JSON |
| Metrics | `false_promote_to_main=0`; flakiness=0 (ENV_LOCK + deterministic fixtures) |

## Unlock grant (recorded)

| Field | Value |
|-------|-------|
| id | `human_unlock_3710_l5` |
| authority | product_owner |
| granted_at | 2026-08-12T18:32:00Z |
| grant_text_sha256 | `881a48f7…2bd34b` |
| tip SHA (implement base) | `12bb943e…` |
| artifact committed? | **No** (keeps default unlock-absent honesty) |

## Stress-test (required)

**Where it breaks down:** if operators commit a perpetual unlock artifact to every clone, unlock-absent tests and live honesty degrade unless tests use tmp roots / ENV_LOCK (we do). Multi-host “fleet L5” is **not** admitted by this single-host gate — claiming otherwise would be a falsifier.

**Where it scales badly:** labeling every path as non-fixture by hand; prefer auto path heuristics (`samples/` / `fixtures/`) and keep `promote_mappings` as an explicit soak escape hatch.

**Simpler approach that can outperform:** a single global `SYMBOTREE_L5=1` boolean without fixture detection — faster to ship, but would let demo fixtures set `promote_ready` (WORLD-3405 honesty failure). We ship the bounded conjunction anyway.

## Residual

- AGENT-3711 offline Q/σ — not in scope.
- Do not start 3712–3714 here.
- Ops optional: set daemon-host `SYMBOTREE_HUMAN_UNLOCK_3710_L5` (or plane-local unlock artifact) for live MCP unlock-present without tip-local CLI.

## Live post-redeploy (2026-08-12T19:28:40Z)

PR #280 merged to `main` (`ece3a14`). User redeployed latest MCP; live matrix reconfirmed. Status → `live_proven_post_redeploy`.

| Case | Surface | Observed |
|------|---------|----------|
| Unlock absent dry_run | live MCP | `promote_ready=false`, `l5_refuse_code=l5_unlock_absent`, `world_to_repo_applied=false` |
| Unlock absent apply | live MCP | `promote_ready=false`, refuse unlock; sandbox PR only; `main_untouched=true`; `false_promote=0` |
| Unlock present dry_run | tip-local CLI (env grant) | unlock present; `promote_ready=false` (`l5_dry_run_or_plan_only`); no main merge |
| Unlock present demo apply | tip-local CLI | `l5_fixture_only`; `promote_ready=false`; `false_promote=0` |
| Non-fixture promote_ready | tip unit | `promote_ready=true`; `HUMAN_MERGE` `auto_merge=false` |
| force_regression | live MCP | rollback=1.0; never `promote_ready` |
| list_promote_status | live MCP | L5 honesty fields present |

**Plane FS note:** agent-written `.symbotree/human_unlock_3710_l5.json` is not visible to the private-plane checkout; unlock-present cases used tip-local CLI with `SYMBOTREE_HUMAN_UNLOCK_3710_L5=granted` (same tip SHA / code as deployed MCP). Unlock artifact remains gitignored / not committed.
