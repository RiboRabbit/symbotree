# Fluency

**Product name** for the private-plane agent tool (AGENT-3700 field). Not a Lovable/Bolt clone. Not ragbit.

**Job:** compile a goal into playbook `next_calls[]` and run them on the existing 17 MCP tools so a **full-scale repo** (services, config, tests, PR) is developed under admit/verify.

**Not in scope:** consumer preview iframe, WebContainers, public `pack_context`, daemon merge of `main`, new MCP `mission` tool.

## How to invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
```

After an MCP reply, recompile so Fluency binds the unique next call (AGENT-3717):

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…" --last-reply '<json>'
```

Cursor agents: follow `.cursor/rules/fluency.mdc`.

## Mut rail (AGENT-3715)

`mutate_via_template` is **Full**. Ĵ=270. `next_calls`: `query_ast_node` → `pack_context` edit → `execute_ast_surgery` (K_core `replacement_kind`, `dry_run=true`).

Job A (`edit path::name`, Ĵ=220) is unchanged. Kind tokens must be exact (`parameterized_query`, not the word “parameterize”).

**Comprehend rail (AGENT-3716):** goals like “understand / explain / how does / what is / use case / benefits / review / read / compare” with no `path::name` select `explore_unknown_crate` (land→roam a **file**). Product-asks (“improve / optimize fluency”) also explore — they no longer `no_matching_playbook`. A kind token in Read wording does **not** steal Mut. Known `path::name` without edit/fix/patch/improve selects `locate_known_symbol` (query → pack comprehend, Ĵ=130) — never land-first, never Job A edit-pack. A source **FILE** without `::name` selects `comprehend_known_file` (Ĵ=80): `pack_context` mode=comprehend on that path; never land because the goal mentioned `crates/`. Job A stays for `edit path::name` (and `improve path::name`).

**Ponytail rail (AGENT-3719):** `ponytail` / `yagni` / `shortest diff` / `implement` selects `ponytail_implement` (Ĵ=240). `next_calls`: `query_ast_node` → `pack_context` comprehend. Never land; never surgery-first. Job A (`edit path::name`), Mut (K_core), product-ask explore, and Read (`benefits`) are unchanged. After the reuse pack the agent climbs YAGNI → in-tree → stdlib → installed dep → one line → minimum code.

Live private-plane smoke after PR #308 redeploy: `live_proven_post_redeploy` on tip `85d4728` (lag none). Mut dry_run on `RawSQLExecution` admitted with `applied=0`. See `AGENT-3715-live-mcp-evidence.json`.

Live private-plane smoke after PR #314 redeploy: `live_proven_post_redeploy` on tip `06b724e` (lag none). Named-miss LIVE-0005 → comprehend; `heal_off_by_one` dry_run on `last_index` `applied=0`. See `AGENT-3718-live-mcp-evidence.json`.

## Continuation rail (AGENT-3717 / AGENT-3718 / AGENT-3720)

Refuse / clamp / context_loss / **named miss** / **land hub bind** are the next playbook. `--last-reply` emits **one** unique call: bind `hash`+`node_id` into edit, lower threshold on `context_loss`, drop extra paths on `clamped` (never `narrow_clamp` a land/roam), take `recovery_hint.next_call` on `ok=false`, **comprehend the file** on LIVE-0005 `not_found=true` (never `<H_node_from_query>` placeholders), or **bind roam `focus` from `hubs[0].path`** and emit `pack_context` mode=comprehend after roam so READ can run. Init still emits `<source_FILE_not_directory>` so WORLD-4005 PEG can bind a lease FILE. Non-edit playbook steps use `advance`, not a fake `bind_edit`. Same-payload retry is a structured refuse (`same_payload_retry`). Remaining Ĵ=20. Known `path::name` still never lands. `mcp_tools_new=0`. LangGraph consumers (`python/symbotree_orchestrator`, `agents/tickets.yaml`) keep the Python mirror in lockstep with the Rust compiler.

Root-cause trace for the `infer_last_call` fix (why a bare `"tool"` field on a real MCP reply was silently discarding `mode`/`path`/`focus`/`threshold`/`hash`/`node_id`, and how that broke `planned_index`/`call_fingerprint`/`narrow_clamp`) is in [`AGENT-3720-continuation-root-cause-and-roam-read-notes.md`](./AGENT-3720-continuation-root-cause-and-roam-read-notes.md). **Ticket-number note:** that doc and `AGENT-3720-fluency-hub-bind-notes.md` were filed independently under the same `AGENT-3720` number by two branches fixing overlapping parts of this same regression before either saw the other; the number is reused, not a typo — see this PR's conflict report for the reconciliation.

## Prompt-IR (AGENT-3721)

Charter: [`AGENT-3721-prompt-ir-fluency-upgrade.md`](./AGENT-3721-prompt-ir-fluency-upgrade.md). Structure-only taxonomy: [`AGENT-3721-prompt-pattern-taxonomy.json`](./AGENT-3721-prompt-pattern-taxonomy.json).

**Phase 1 shipped:** product-term lexicon (word-boundary, `|L|≤64`) binds `fluency` / `playbook` → `mission_compiler.rs`, `pack_context` / `ctxpack` / `heal` / `sast` / `surgery` → `platform.rs`, `world` → `world.rs`, `allowlist` → `allowlist.rs`, `soak` → `e_infinity_cov.rs`, `daemon` → `lib.rs`, `closed_loop` → bootstrap `lib.rs`. An explicit source-file token still wins. “improve fluency” compiles to `comprehend_known_file` (Ĵ=80, no land). Unknown product-asks (`improve the frobnicator`) still explore. Job A `improve path::name` stays Ĵ=220. Search / `security-review` / `/plan` / `/simplify` / standalone `verify` bind existing rails (never land). Mut dry_run is followed by a Verify bundle call. Replies echo `checklist` = `mission_steps`.

**Phase 2 shipped:** `PromptIR` gathers intent bits + lexicon + signals; `initiation_matches` reads that record. Select is still \(O(|P|)\) argmin of \(\hat J\). No new playbook. Reply field `prompt_ir`. Golden: [`AGENT-3721-prompt-ir-golden.json`](./AGENT-3721-prompt-ir-golden.json). `mcp_tools_new=0`. Does not reopen `next_open(47)`.

**Phase 3 shipped:** `council_design` (Ĵ=90) for Design-mode goals (`how should we` / `architect` / word `design`) when a lexicon term or FILE is bound. `next_calls`: optional `query_ast_node` only if `::name`, then `pack_context` mode=comprehend. Never land. Never `execute_ast_surgery`. Does not steal Job A (`edit path::name`, Ĵ=220), Mut (K_core), Ponytail (`implement` / `yagni`), or Read (`understand` / `how does`). Unbound Design still explores. `|P|=20≤32`.

**Phase 4 shipped:** Council→Ponytail handoff. After the Design pack, `--last-reply` on the *same* design goal is `done` (no surgery); `recovery_hint.upgrade_path=ponytail_implement`. A **new** `implement`/`yagni` goal selects Ponytail (Ĵ=240) even when `fluency` binds a FILE. Passing the Council `--last-call` (note contains `council_design`) `advance`s to the reuse query. `same_payload_retry` still refused. \(E=0\) vs silent Mut.

**Phase 5 shipped:** Offline \(Q\) on Prompt-IR bits (3711 hygiene). φ stays \(d=40\); IR flags OR into slots 34–36 so the 3711 corpus is unchanged. Cal gate + `SYMBOTREE_MISSION_Q_LOAD` fail-closed stay. Maturity pin unchanged. No hot-path SGD. Default compile is still argmin-Ĵ.

**Connect/trace (AGENT-3740):** two names + connect/trace/between compiles to `query_ast_node` ×2 then `pack_context` mode=travel on the existing `world_navigate` rail (`signals.graph_path`). Never grep. Never a 33rd playbook. `how does X work` stays Read. Continent navigate stays land→roam. Charter: [`AGENT-3740-promptir-connect-trace.md`](./AGENT-3740-promptir-connect-trace.md).

**Phase-boundary compact hint (AGENT-3741):** continuation Face may append `compact: phase boundary; reuse digest_id; do not re-land.` when last-reply `tokens_per_goal` / `would_have_raw_tokens` are ≥ 8000 **and** the hop is a phase cut (`done` / `named_miss` / clamp recovery / NAV→READ). Fail-closed if meters are omitted. Fluency does not invoke host `/compact`. `next_calls[]` unchanged. Charter: [`AGENT-3741-phase-boundary-compact.md`](./AGENT-3741-phase-boundary-compact.md).

## Agent Affinity (AGENT-3722)

Charter: [`AGENT-3722-agent-affinity-ultimate-fluency.md`](./AGENT-3722-agent-affinity-ultimate-fluency.md). Portable SOP: [`AGENT-3722-agent-affinity-card.md`](./AGENT-3722-agent-affinity-card.md). Taxonomy: [`AGENT-3722-affinity-taxonomy.json`](./AGENT-3722-affinity-taxonomy.json).

**Phase 0 (charter):** personification is the first-party **Face** of Fluency, not vendor “act as” playbooks. Leaked-prompt *structure* stays in 3721; bodies stay out of git. Playbooks are unchanged (\(|P|=20\le 32\)). Orchestration is the existing compile → `next_calls[]` → `--last-reply` loop, including Council `done` → new implement goal for Ponytail. `mcp_tools_new=0`.

**Phase 1 shipped:** `face` object on `compile_mission` JSON (Rust + Python). Derived from `next_calls` / `recovery_hint` / `prompt_ir.signals`. Select and Ĵ tables unchanged. No new playbook. Council last-reply still `done`. Ponytail still never surgery-first. `face.lower` is the HTN view of that same reply: `method` = playbook, `primitives` = `next_calls` tools, `compound` = `mission_steps`. When land won only because the goal named no lexicon FILE, `cheaper_if` names the Ĵ=80–90 pack rewrite. ToT / GoT / self-consistency-k / parallel spray stay refused (\(J=T+50S+200E\)). A five-person “decision council” (named personas, stay-in-character, chairman vote) does **not** ship: it is a persona playbook for personal/strategic calls, and it would be \(|P|=21\). Those jobs already have fields — fail-first is `refuse_if`, assumptions are `prompt_ir`, upside is `upgrade_path`, the obvious rewrite is a lexicon pack, Monday is `next_move_plain`. Face fingerprint lock covers those persona labels.

**Phase 2 shipped:** `--print-config` on `scripts/cursor_local_mcp.py` emits a first-party `fluency_ritual` object for cursor / gemini / claude / generic. Cursor `mcpServers` entry stays the CTXPACK-2001 shape. No token in the snippet. `mcp_tools_new=0`.

**Phase 3 shipped:** lovability suite F15–F18 (`run_lovability_eval`, next to the 3703 harness). Compile-first / unmissable next move / recovery-as-playbook / cheap first stream. Select unchanged. `|P|=20`. `mcp_tools_new=0`.

**Phase 4 shipped:** self-evolution runbook — product-ask → council (or Read) → `done` → new implement goal → verify → scheduled soak. SOP: [`AGENT-3722-self-evolution-runbook.md`](./AGENT-3722-self-evolution-runbook.md). CI lock `run_self_evolution_eval` / `fluency_3722_self_evolution_runbook_loop` covers Fluency **and** every non-stealing lexicon FILE (`pack_context`, `world`, `allowlist`, `daemon`, `closed_loop`). Face fingerprint lock (Claim H) is on compile replies, not charter prose. Does not steal Ponytail. Does not open Phase 5 (F15–F18 all 1.0). L5 / pin / edge unchanged.
