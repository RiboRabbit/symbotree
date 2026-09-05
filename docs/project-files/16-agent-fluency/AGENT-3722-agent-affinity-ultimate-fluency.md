# AGENT-3722 | Agent Affinity — personification + playbooks + orchestration

**Status:** Phase 0–4 implemented (charter, Face, print-config ritual, lovability suite, self-evolution runbook). Compiler select is unchanged. Does **not** reopen `next_open(47)` / `48` / `49` / `50` / `51`. Phase 5 is **not** opened: Phase 3 F15–F18 all measured 1.0.  
**Epic:** AGENT-3700 follow-on (same field; not a second world).  
**Product name:** Agent Affinity — the Face of Fluency.  
**Ship shape:** library + Cursor skill / orchestrator first. `mcp_tools_new=0`.  
**Parent:** AGENT-3700 → 3702/3703 compiler → 3715–3720 rails → **3721 Prompt-IR** → **this ticket turns structure harvest into a lovable first-party Face**.  
**Upgrade path:** `ponytail_implement` / Job A only after a **new** implement/edit goal. This charter must not auto-Mut.

---

## 0. Assumptions (explicit)

1. “Ultimate Fluency utilisation” means agents complete goals in \(\mathcal{T}\) with near-optimal \(J\), fail-closed Admit∧Verify, and **near-zero “what do I do next?” entropy** — without hand-authoring tool graphs and without copying third-party system prompts into this repo.
2. Cost model stays frozen: \(J=T+50S+200E\). \(|P|\le 32\). Select remains \(O(|P|)\).
3. Public `autonomy-edge` stay inspection-only. No `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint. L5 still unlock-gated. No hot-path SGD. Maturity pin unchanged unless Cal passes on an audited retrain.
4. Prompt corpora are **structure signals only** (headings, XML tag names, presence of plan/verify/tool/memory). **No verbatim system-prompt bodies** are vendored. Leaked prompts stay outside the git tree. AGENT-3721 already walked 2,218 files under that posture; this ticket does not re-ingest bodies.
5. **Personification is inverted.** Vendor leaks personify the *model* (“act as Claude / Devin / Cursor”). Symbotree personifies the *tool*: a stable first-party colleague named Fluency. Council / Ponytail stay *modes*, not characters in `select_playbook` (3721 D-lock).
6. Cursor Cloud MCP namespaces in this session did not expose `pack_context`. Categorization and the Design pack used the **already-up local `symbotreed`** UNIX socket (`.symbotree/mcp.sock`, 17 tools) via JSON-RPC. That is the intended private-plane path (CTXPACK-1802).
7. Self-evolution is the existing Council → Ponytail → Verify → Soak → pin loop run *on Symbotree itself*. It is not unconstrained self-rewrite and not a new cognitive world.

---

## 1. What the idea actually is

The request is three nouns plus a corpus:

| Noun | Naive reading (refuse) | Affinity reading (ship) |
|------|------------------------|-------------------------|
| Personification | Playbooks named after vendors; “act as” routing | First-party **Face**: Fluency speaks `next_move_plain` + recovery in the calling agent’s *ritual* |
| Playbooks | More playbooks, one per famous repo | Existing \(P\) (\(\|P\|=20\le 32\)). Face is a **reply envelope**, not a 21st playbook until Phase 1 proves a Ĵ win |
| Orchestration | New MCP `mission` / parallel spray | Compile → follow `next_calls[]` → `--last-reply` → unique next call. Sequential on purpose (\(S\)) |
| Leaked prompts | Vendor bodies in git | 3721 taxonomy: mode / plan / verify / refuse / xml_tools → Face *shape*, never prose |

Fluency is already a prompt compiler. `SelectPlaybook(g)` + `next_calls[]` + `--last-reply` is the same mechanism frontier system prompts encode as XML tool schemas, `system-reminder`, and autonomous loops. The remaining Γ is not another land. It is: **hand the compiled ritual back in a form the calling agent cannot miss.**

This session is the proof of the Design rail:

| Step | Result |
|------|--------|
| Compile design goal (`fluency` lexicon) | `council_design` Ĵ=90; `land_emitted=false` |
| Local sock `pack_context` comprehend `mission_compiler.rs` | `ok=true`, `context_loss=false`, `raw_tokens=39069`, `stream_tokens=950`, `reduction_ratio=0.976` |
| `--last-reply` same goal | `continuation_kind=done`; `upgrade_path=ponytail_implement`; no surgery |

Packed stream (schema `symbotree-stream-schema-v1`) retained `Playbook`, `PLAYBOOKS`, `PRODUCT_TERM_LEXICON`, `PromptIR`, `select_playbook`, `emit_calls_for`, `compile_continuation`, `compile_mission`, and the 3721 fixtures (`fluency_3721_council_design_does_not_steal`, `fluency_3721_council_to_ponytail_continuation`). That is the change-site for a later implement goal — not this one.

---

## 2. Council verdict (one voice; lens tagged when it matters)

**Do not vendor souls. Do emit a Face.** Agent-lovability is a *contract*, not a costume.

[Systems Architect]: Keep one read surface (`pack_context`) and the existing 17 tools. Affinity is a **façade over `compile_mission`’s reply**, not a second MCP tool and not a second cognitive world. `mcp_tools_new=0`.

[Senior Developer]: 3721 already locked “by-proxy → modes not personas.” A playbook `act_as_claude` would steal Council/Ponytail/Job A and fail F12-adjacent honesty (we would be shipping someone else’s prompt). Face strings are generated from `playbook_id` + `next_calls` + `recovery_hint` + `prompt_ir.signals` — first-party, byte-small, no vendor fingerprints.

[Applied Mathematician]: Measured this session vs explore:

\[
J_{\mathrm{council\,pack}}=90,\quad J_{\mathrm{explore\,land}}=1623,\quad \Gamma_{\mathrm{design}}=\frac{1623}{90}=18.03
\]

The Face does not change those Ĵ tables. It raises **follow-rate** (F2) and **first-call optimal rate** (F3) by lowering the probability that a capable agent ignores `next_calls[]` because the envelope did not match its native ritual. If Face adds even one extra tool call, \(S\) costs 50 and the envelope is a regression. Gate: Face is *derived fields*, never an extra `next_calls` row.

[Cognitive Neuroscientist]: Vendor “act as” is *role priming of the model*. Symbotree needs *tool priming of the agent*: a stable identity + a single next action + a recovery cue. That is working-memory hygiene (\(B\)), not character acting. Lenses in design docs (this section) stay documentation theater — they are not `PLAYBOOKS` keys.

[AI/ML Specialist]: Do not fit a persona classifier online. Affinity mapping is a **finite table** from Prompt-IR signal bits (already in `prompt_signals`) to Face shape (`plain` / `xml_shaped` / `json_shaped` / `skill_first`). Hot-path stays deterministic. Overfit risk is the same as 3721: leaking prompt bodies into Face strings → copyright + distribution shift when vendors rewrite prompts.

[Algorithmic Master]: Face render \(O(1)\) after select. No new playbook unless Phase 1 A/B shows follow-rate lift *and* \(|P|\) still \(\le 32\). Do not parse English for “act as X”.

[Out-of-the-Box Thinker]: The constraint *is* the product. Famous repos win because they **remove decision entropy**, not because they have prettier adjectives. Symbotree becomes the tool agents love when: (1) compile is the only first move, (2) the reply is impossible to misread, (3) recovery is a playbook not a panic, (4) context is cheap (`pack_context`), (5) design cannot silently become surgery. That is more lovable than any stolen preamble.

[Master Roadmapper]: Phase 0 = this charter + taxonomy + sock evidence (no compiler flip, no `tickets.yaml` pending). Phase 1 = Face envelope on `compile_mission` (select unchanged). Phase 2 = portable Affinity card + `--print-config` ritual block (already have Cursor/Gemini/Claude/generic shapes). Phase 3 = lovability suite F15–F18. Phase 4 = self-evolution runbook (this loop, scheduled). Phase 5 = optional offline \(Q\) on Face-shape bits (3711 hygiene; no pin rewrite). Catalog stays closed until Phase 1 has fixtures.

[Ultra-Realistic Creative — illustrative, not a claim]: An agent that has never seen this repo opens a workspace, sees one card: “I am Fluency. Compile the goal. Follow the one next call. When I say `done`, stop or open a new implement goal.” It does not need Claude’s leaked XML or Cursor’s leaked tool list. It needs *our* contract.

[QA Architect]: System tests = compile fixtures: Face present/absent byte-stable; no vendor fingerprint; Job A / Mut / Ponytail / Council / named-miss non-regress; `|P|<=32`; maturity pin byte-identity; `mcp_tools_new=0`.

[QA Engineer]: Concrete cases in §7. Include the **current lock**: this design goal + last-reply → `done`, never surgery.

[QA Specialist]: Acceptance: Face never appears in `next_calls`; follow-rate on the affinity-card suite \(\ge 0.95\); leaked-body grep on `docs/project-files/16-agent-fluency/AGENT-3722*` stays clean; catalog `next_open(47..51)` stay `None`.

---

## 3. Architecture (three layers, one compiler)

```text
                    calling agent (Cursor / Claude Code / Gemini / Codex / …)
                                      │
                                      ▼
                    ┌─────────────────────────────────────┐
                    │  FACE   first-party colleague       │
                    │  next_move_plain · recovery_plain   │
                    │  shape ← prompt_ir.signals          │
                    └─────────────────┬───────────────────┘
                                      │ derived, not selected
                                      ▼
                    ┌─────────────────────────────────────┐
                    │  PLAYBOOKS   P, |P|≤32, argmin Ĵ    │
                    │  council / ponytail / job_a / mut … │
                    └─────────────────┬───────────────────┘
                                      │ next_calls[]
                                      ▼
                    ┌─────────────────────────────────────┐
                    │  ORCHESTRATION   compile loop       │
                    │  last-reply → unique next call      │
                    │  Council→done; new implement→advance│
                    │  Verify → Soak → pin (fail-closed)  │
                    └─────────────────────────────────────┘
```

### 3.1 Face (personification)

Face is **Symbotree’s identity**, not a vendor cosplay.

| Field | Source | Why agents love it |
|-------|--------|--------------------|
| `name` | constant `"Fluency"` | Stable colleague; one noun to trust |
| `role` | `"compiler_colleague"` | Not “architect character”; not “act as” |
| `next_move_plain` | first `next_calls[0]` rendered in English | F2: the agent cannot miss the next action |
| `why_this_j` | `playbook_id` + Ĵ vs naive explore | Makes the cost model *felt* |
| `recovery_plain` | `recovery_hint` in English | Refuse-as-playbook, not a dead end |
| `shape` | `plain` / `xml_shaped` / `json_shaped` / `skill_first` | Matches calling-agent ritual without their prose |
| `upgrade_path` | already on `recovery_hint` | Design cannot silently Mut |

**Shape table** (finite; from 3721 signal bits — no new IR required in Phase 0):

| `prompt_ir.signals` hit | Face `shape` | Render rule |
|-------------------------|--------------|-------------|
| `xml_tools` | `xml_shaped` | First-party tags `<next_call>`, `<stop_when>` wrapping *our* fields |
| `schema` without xml | `json_shaped` | Same fields, JSON-only (default today) |
| `skill` | `skill_first` | Lead with the compile-bin / Python `compile_mission` line |
| else | `plain` | `next_move_plain` only |

Never: `shape=claude`, `shape=cursor_agent`, `shape=devin`. Those are vendor IDs, not rituals.

### 3.2 Playbooks (already the expert)

No new `PLAYBOOKS` row in Phase 0. 3721 Phase 3 already added `council_design` (Ĵ=90). Stealing that with a persona playbook would:

- raise \(|P|\) for zero Ĵ win
- blend Design with “act as”
- fail the 3721 fixture `fluency_3721_council_design_does_not_steal`

If Phase 3 lovability suite shows agents still spray tools *after* Face ships, the next playbook candidate is **not** a persona. It is a tighter `refuse_if` on the existing rails.

### 3.3 Orchestration (the OS loop)

The orchestration story that makes Symbotree the default future tool:

1. **Compile first.** Every client’s Affinity card starts with the same two lines (3702 pack, kept):

   ```text
   cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
   # after MCP: compile again with --last-reply '<json>'
   ```

2. **Follow one call.** Sequential `next_calls[]`. Parallel spray stays rejected (3721: Cursor P0 pattern `maximize_parallel_tool_calls` → keep sequential because \(S\)).

3. **Continue or stop.** Honesty fields (`context_loss`, `clamped`, `not_found`, `recovery_hint`) *are* the orchestrator. Face only translates them.

4. **Self-evolve Symbotree.** Product-ask with lexicon → comprehend / council on the bound FILE → human or agent opens implement → Ponytail reuse → Job A / Mut if the new goal says so → `verify_on_apply` → soak → pin. This session executed steps 1–3 of that loop on Fluency itself.

5. **Multi-agent** remains WORLD-3600 / unlock-gated. Affinity does not fake two-host proof.

---

## 4. Why this is what leaked prompts were *for*

3721 already mapped the harvest. Affinity spends it:

| Leak-structure (names only) | Fluency analogue | Affinity spend |
|-----------------------------|------------------|----------------|
| Mode routing / plan-then-act | `council_design` vs `ponytail_implement` | Face says which mode and why Ĵ |
| `system-reminder` | `--last-reply` continuation | `recovery_plain` |
| XML tool schemas | existing 17-tool MCP | `xml_shaped` wrapper around *our* next call |
| Autonomous loop | `run_closed_loop` + Ver after Mut | Face points at Verify, never skips Admit |
| Memory filesystems | refused as new MCP | unchanged |
| Maximize parallel tools | **reject** | Face `refuse_if` echoes sequential |
| By-proxy “act as” | **reject as playbook** | Face is first-party identity |
| Skills / SOPs | `.cursor/rules/fluency.mdc` + 3702 pack | Affinity card is the portable SOP |
| Verification headings | `verify_on_apply` | Face after Mut names the Verify bundle |

The corpus stays at `/tmp/prompt-corpora` (or equivalent, out of git). This ticket does not clone those repos again.

---

## 5. Formal claims

**Claim F (Face is free).** Adding derived Face fields does not change \(\hat J_p\) or `next_calls`. \(\Delta T\) is the token cost of ~80–120 words. If that cost is billed inside the compile reply (already paid), \(\Delta J=0\). If a client treats Face as a tool call, that is a bug in the client adapter — fix the card, do not add a tool.

**Claim G (follow-rate).** Let \(p_{\mathrm{follow}}\) be the probability an agent executes `next_calls[0]` next. Face targets \(p_{\mathrm{follow}}\ge 0.95\) on the Affinity-card suite (same F2). Measurement: scripted eval that *only* sees Face + `next_calls` (no human prose).

**Claim H (copyright).** Catalog bytes contain paths, heading titles, XML *tag names we invent*, and signal bit names. Prompt bodies \(\notin\) repo. CI grep on `AGENT-3722*` for banned vendor fingerprints (optional, same as 3721 Claim E).

**Claim I (self-evolution bound).** One self-dev turn is one Fluency mission. Escape (durable apply without Verify) \(=0\). L5 false-promote \(=0\). Pin rewrite without Cal \(=0\). “Evolves far beyond what we imagine” is **not** a claim we will certify; the certified claim is: agents can run the existing loop on this repo with \(\Gamma\ge 6\) vs land on lexicon product-asks.

**Claim J (complexity).** Unchanged: select \(O(|P|)\); lexicon \(O(|L|)\), \(|L|\le 64\); Face \(O(1)\).

---

## 6. Lovability suite (F15–F18) — measure, don’t market

3700 already has F1–F14. Affinity adds *agent-facing* invariants. They do not reopen Phase 47.

| # | Invariant | Metric / target | Measure |
|---|---------|-----------------|---------|
| F15 | Compile-first | Affinity-card agents emit compile before any MCP mutator \(\ge 0.95\) | scripted card eval |
| F16 | Unmissable next move | After compile, next action equals `next_calls[0]` \(\ge 0.95\) | same |
| F17 | Recovery is a playbook | On `same_payload_retry` / `context_loss` / named-miss, agent takes `recovery_hint` \(=1.0\) | continuation fixtures (3717–3720) + Face wording |
| F18 | Cheap first stream | Time-to-first-useful-pack: one `pack_context` with `context_loss=false` on the bound FILE; no land when lexicon/FILE bound | this session: 950 stream tokens, \(R=0.976\) |

**End-state FAIL if:** Face contains vendor prompt body; Face appears as a `next_calls` tool; public allowlist widens; or “Fluency now contains Claude’s prompt.”

---

## 7. Buildable roadmap

### Phase 0 — this PR (charter)

**Build:** this doc, affinity taxonomy JSON, sock evidence JSON, Affinity card, FLUENCY.md + README pointers.  
**Deps:** 3721 Phases 1–5 shipped.  
**Claim:** the remaining Γ is follow-rate / ritual match, not missing tools or persona playbooks.  
**Metric:** live sock pack + council `done` recorded.  
**Gate:** docs review. **No** `tickets.yaml` pending row.  
**QA:** compiler still `council_design` → pack → `done` for this design goal.

### Phase 1 — Face envelope (select unchanged) — **implemented**

**Build:** `face` object on `compile_mission` JSON (Rust `MissionReply::to_json` + Python `_base_reply`). Strings first-party.  
**Deps:** Phase 0.  
**Claim:** \(\Delta J=0\); Face present on every compile reply; 3721 IR golden unchanged.  
**Gate:** no Ĵ table change; no new playbook (`|P|=20`); fingerprint grep clean.  
**QA:** Council last-reply still `done`; Ponytail still never surgery-first.

### Phase 2 — portable card + print-config ritual — **implemented**

**Build:** `AGENT-3722-agent-affinity-card.md` stays the canonical SOP; `--print-config` emits a first-party `fluency_ritual` **JSON object** (stdout must stay parseable — not a comment block). Cursor / Gemini / Claude / generic already exist in `cursor_local_mcp.py`.  
**Deps:** Phase 0 card + Phase 1 Face.  
**Claim:** a second MCP client can compile-first without reading FLUENCY.md end-to-end.  
**Gate:** `mcp_tools_new=0`; no token in config (1802/2001 hygiene); cursor `mcpServers` entry unchanged.

### Phase 3 — lovability suite F15–F18 — **implemented**

**Build:** `run_lovability_eval` next to the 3703 `run_scripted_eval` harness (Rust + Python). Integration: `crates/symbotree-daemon/tests/agent_3722_lovability_suite.rs`.  
**Deps:** Phase 1 Face.  
**Metric:** F15–F16 \(\ge 0.95\); F17 \(=1.0\); F18 \(\ge 0.95\) (no land on lexicon design/read; first pack is comprehend on the bound FILE).

### Phase 4 — self-evolution runbook — **implemented**

**Build:** [`AGENT-3722-self-evolution-runbook.md`](./AGENT-3722-self-evolution-runbook.md) — product-ask → council (or Read) → `done` → **new** implement goal → verify → scheduled soak. CI lock: `run_self_evolution_eval` / `fluency_3722_self_evolution_runbook_loop` on Fluency **and** every non-stealing lexicon FILE (`pack_context`, `world`, `allowlist`, `daemon`, `closed_loop`). Face fingerprint lock on compile replies (Claim H).  
**Deps:** Phase 0 (this charter) + 3721 Council→Ponytail. **Not built:** orchestrator node that refuses fresh implement without a prior council `done` — that would steal legal Ponytail.  
**Gate:** L5 / pin / edge unchanged. `|P|=20`. `mcp_tools_new=0`.

### Phase 5 — offline \(Q\) on Face-shape bits — **not opened**

**Build:** only if Phase 3 shows residual follow-rate miss *explained* by shape mismatch. Phase 3 measured F15=F16=F17=F18\(=1.0\). No residual shape miss.  
**Refuse:** hot-path SGD; persona classifier; pin rewrite; opening this phase “just in case.”

---

## 8. Stress-test of this design

| Break | Mitigation |
|-------|------------|
| “Just add act-as playbooks” | 3721 lock + this D-lock; fixtures refuse persona ids |
| Face becomes a 21st playbook that steals Council | Phase 1 is envelope-only; select tests byte-stable |
| Face billed as extra tool call (\(S=+50\)) | Card says Face is reply JSON, not a tool |
| Vendor fingerprint in Face strings | first-party word list; CI grep |
| Parallel spray “because Cursor does it” | sequential `next_calls`; cost model |
| Self-evolution as silent Mut after design | 3721 Phase 4 `done`; this session reproduced it |
| Lexicon “affinity” steals explore | do **not** add `affinity`/`lovable` to `PRODUCT_TERM_LEXICON` until an implement ticket with fixtures |
| **Simpler wins** | Phase 0 card + existing 3702 pack may capture F15–F16 without a compiler Face. Stop at Phase 0 if Phase 1 A/B is flat |

---

## 9. Non-goals

- New MCP tool or `pack_context` mode.
- Opening `agents/tickets.yaml` as `pending` in this PR.
- Copying or reconstructing vendor system prompts.
- Persona playbooks (`claude`, `devin`, `cursor_agent`, …) inside `select_playbook`.
- Mode-3 personal decision council inside the compiler.
- Widening public edge; L5 auto-merge; multi-host fakery; maturity overwrite.
- Claiming Symbotree will become an unconstrained self-improving AGI.

---

## 10. Ponytail note (when Phase 1 is accepted)

A **new** goal such as `implement the Fluency Face envelope on compile_mission` selects `ponytail_implement` (Ĵ=240): `query_ast_node` → `pack_context` mode=comprehend. Never land. Never `execute_ast_surgery` first. Reuse in-tree reply fields (`recovery_hint`, `prompt_ir`, `checklist`) before adding types. YAGNI: if the Affinity card alone lifts follow-rate, do not ship Face.

This design goal must stay `done`.
