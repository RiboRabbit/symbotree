# AGENT-3721 | Fluency Prompt-IR + product-term bind

**Status:** Phase 5 implemented (offline \(Q\) on Prompt-IR bits; no hot-path SGD). Does **not** reopen `next_open(47)` / `48` / `49` / `50` / `51`.  
**Epic:** AGENT-3700 follow-on (same field; not a second world).  
**Product name:** Fluency.  
**Ship shape:** library + Cursor skill / orchestrator first. `mcp_tools_new=0`.  
**Parent:** AGENT-3700 → 3702/3703 compiler → 3715 Mut → 3716 comprehend → 3717–3720 continuation / hub bind → **this ticket absorbs prompt-structure into select**.

---

## 0. Assumptions (explicit)

1. “Next-level Fluency” means agents complete goals in \(\mathcal{T}\) with near-optimal \(J\), fail-closed Admit∧Verify, and **near-zero decision entropy** \(H(a\mid g)\) — without hand-authoring tool graphs and without copying third-party system prompts into this repo.
2. Cost model stays frozen: \(J=T+50S+200E\). \(|P|\le 32\). Select remains \(O(|P|)\).
3. Public `autonomy-edge` stay inspection-only. No `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint. L5 still unlock-gated. No hot-path SGD.
4. Prompt corpora used for **structure signals only** (headings, XML tag names, presence of plan/verify/tool/memory). **No verbatim system-prompt bodies** are vendored. Leaked prompts stay outside the git tree (`/tmp/prompt-corpora` this session).
5. “Do anything seamlessly” is completeness **relative to \(\mathcal{T}\)** plus a bounded **product-term lexicon** (fluency, pack, world, …) — not unconstrained string generation.
6. Cursor Cloud MCP `symbotree-private-plane` discovery failed this session (auth skipped). Categorization used the **already-up local `symbotreed`** (`100.91.244.115:8741`, 17 tools) via JSON-RPC. Packed context via Cursor MCP tools was unavailable; local `pack_context` was used instead.

---

## 1. What we fetched (priority: powerful-model prompts first)

| Corpus | Role | Files walked | Why |
|--------|------|--------------|-----|
| [x1xhlol/system-prompts-and-models-of-ai-tools](https://github.com/x1xhlol/system-prompts-and-models-of-ai-tools) | Coding-agent + IDE prompts | 111 | Cursor, Devin, Windsurf, Warp, Amp, VS Code Agent, Lovable, v0, … |
| [asgeirtj/system_prompts_leaks](https://github.com/asgeirtj/system_prompts_leaks) | Frontier model + coding-CLI prompts | 475 | **P0 first:** Claude Fable 5.1 / Opus 5 / Claude Code, Codex GPT-6-Astra / GPT-5.6, Grok 4.6, Gemini 3.7, Cursor |
| [dukeluo/awesome-awesome-ai](https://github.com/dukeluo/awesome-awesome-ai) | Meta-index | 6 | Pointers to pattern guides, not more leak dumps |
| [phodal/prompt-patterns](https://github.com/phodal/prompt-patterns) | Prompt **design-pattern** language | added | By-specific / instruction-template / by-proxy / by-demonstration |
| [dair-ai/Prompt-Engineering-Guide](https://github.com/dair-ai/Prompt-Engineering-Guide) | Official pattern pedagogy | added | CoT, ReAct, ToT, RAG — names only |
| [PatrickJS/awesome-cursorrules](https://github.com/PatrickJS/awesome-cursorrules) | Agent-steer rules | added | How IDEs encode playbooks as `.mdc` (Fluency already does this) |

Power-tier used for decode order (not star-count):

| Tier | What | Examples |
|------|------|----------|
| **P0** | Latest frontier chat + coding CLIs | Claude Fable 5.1, Claude Code, Codex GPT-6-Astra, GPT-5.6 Sol, Grok 4.6, Gemini 3.7, Cursor Agent |
| **P1** | Strong coding agents | Devin, Windsurf, Warp, Amp, VS Code Agent, Muse Code, OpenCode |
| **P2** | App-builders / search assistants | Lovable, v0, Replit, Manus, Perplexity, Notion |
| **P3** | Other labs | Kimi, Qwen, GLM, DeepSeek, Mistral, Meta chat |
| **P4** | Guides / awesome lists | prompt-patterns, PEG, cursorrules, awesome-awesome-ai |

Structure-only catalog: [`AGENT-3721-prompt-pattern-taxonomy.json`](./AGENT-3721-prompt-pattern-taxonomy.json). MCP session: [`AGENT-3721-mcp-categorize-evidence.json`](./AGENT-3721-mcp-categorize-evidence.json).

---

## 2. Council verdict (one voice; lens tagged when it matters)

**Fluency is already a prompt compiler.** `SelectPlaybook(g)` + `next_calls[]` + `--last-reply` is the same mechanism frontier system prompts encode as XML tool schemas, `system-reminder`, and autonomous loops. The next level is **not** a new MCP `mission` tool and **not** pasting Claude/Codex/Grok text into `.cursor/rules`. It is: decode prompt *structure* into features, bind product vocabulary to hubs, and hand Council→Ponytail through the existing continuation rail.

[Systems Architect]: Keep one read surface (`pack_context`) and the existing 17 tools. Prompt-IR is a **façade over `initiation_matches`**, not a second cognitive world.

[Senior Developer]: Today `improve_intent` is four substrings (`improve` / `make better` / `optimize` / `refactor`). Product-ask “improve fluency” **must** explore (`AGENT-3716` lock). Live land this session bound `hubs[0].path = crates/symbotree-bootstrap/src/lib.rs` — the world default, not `mission_compiler.rs`. That is a compiler miss, not an exploration success.

[Applied Mathematician]: Measured this session:

\[
J_{\mathrm{explore\,land}}=1623,\quad J_{\mathrm{comprehend\,file}}=80,\quad \Gamma_{\mathrm{lexicon}}=\frac{1623}{80}=20.2875
\]

If a product-term bind is correct with \(p\ge 0.95\) on a lexicon of size \(|L|\le 64\), expected product-ask cost drops from \(1623\) to \(80+(1-p)\cdot 1543\). At \(p=0.95\): \(\mathbb{E}[J]\approx 157\), \(\Gamma\approx 10.3\) vs today’s land. Closed-form only under the assumption that the bound file is the right change-site; otherwise \(E\) rises (wrong-file Mut). Gate: bind **read-only** first (comprehend), never surgery.

[Cognitive Neuroscientist]: Product terms are *semantic priming* — a small associative lexicon (working-memory capacity), not a language model in the hot path. Mechanism borrowed: **cued recall** (term → file), not “brain-like search.” Land without a cue is free-recall and hits the highest-score world hub.

[AI/ML Specialist]: Do **not** fit a classifier online. Offline, a bag-of-features over heading/XML/signal bits can extend AGENT-3711 \(Q(s,o)\) later. Hot-path stays deterministic tokens + lexicon. Overfit risk: leaking prompt bodies into features → copyright + distribution shift when vendors rewrite prompts.

[Algorithmic Master]: Lexicon lookup \(O(|L|)\), \(|L|\le 64\); still \(|P|\le 32\); select \(O(|P|)\). Do not build a CFG parser for English goals. Feature vector \(d\le 40\) matches 3711’s inference bound.

[Out-of-the-Box Thinker]: The constraint *is* the feature. Frontier prompts win by **mode routing** (plan vs act vs refuse) and **structured sections**, not by more tools. Fluency already refuses same-payload retry. Missing piece: **Council (design) vs Ponytail (implement)** as a *continuation kind*, and **product-term → hub** so explore is not a random continent.

[Master Roadmapper]: Phase 0 = this charter + taxonomy + evidence (no compiler flip). Phase 1 = lexicon bind, read-only. Phase 2 = Prompt-IR features in `initiation_matches` (still keywords + bits, not an LLM). Phase 3 = `council_design` playbook (Ĵ between 80 and 240) that does **not** steal Job A / Mut / explore-without-lexicon. Phase 4 = Council→Ponytail handoff via `--last-reply`. Phase 5 = optional offline \(Q\) on IR bits. Catalog yaml stays closed until Phase 1 has fixtures (an open `pending` row would flip `next_open`).

[Ultra-Realistic Creative — illustrative, not a claim]: Goal “upgrade fluency so any task is effortless.” Today: land bootstrap `lib.rs` (3 retained symbols after comprehend; `reduction_ratio=0.994` because the file is a tiny façade). After Phase 1: `pack_context` mode=comprehend on `crates/symbotree-daemon/src/mission_compiler.rs` (this session: `raw_tokens=31023`, `stream_tokens=741`, `context_loss=false`). The agent actually sees `improve_intent`, `ponytail_intent`, `PLAYBOOKS`.

[QA Architect]: System tests = compile fixtures: product-term bind, unknown-term still explores, Job A / Mut / Ponytail / named-miss non-regress, `|P|<=32`, maturity pin byte-identity, `mcp_tools_new=0`.

[QA Engineer]: Concrete cases in §7. Include the **current lock**: `"Can we improve the fluency feature in symbotree"` → `explore_unknown_crate` + `land_emitted=true` until Phase 1 **deliberately** replaces that fixture.

[QA Specialist]: Acceptance: product-ask follow-rate \(=1.0\) on lexicon; wrong-hub rate \(\le 0.05\); escape (durable apply without Verify) \(=0\); catalog `next_open(47..51)` stay `None` unless a new phase is explicitly opened.

---

## 3. Live gap (this session — not re-measured to “win”)

Fluency compile for `improve fluency feature using prompt pattern corpora`:

| Step | Playbook / call | Result |
|------|-----------------|--------|
| Init | `explore_unknown_crate` Ĵ=1623 | `land` `world_id=mission-3702` `budget_tokens=3600` |
| Land | `pack_context` mode=land | `ok=true` `clamped=false` `context_loss=false` hub=`crates/symbotree-bootstrap/src/lib.rs` score=0.94 |
| Continue | `advance` Ĵ=20 | roam `focus` bound from `hubs[0].path` (AGENT-3720 works) |
| Roam | `pack_context` mode=roam | `ok=true`; thin refill (`raw_tokens=1`) |
| Continue | `advance` Ĵ=20 | comprehend that FILE (AGENT-3718/3720 READ) |
| Comprehend hub | mode=comprehend bootstrap `lib.rs` | 820→5 tokens; **not the Fluency compiler** |
| Extra (known FILE) | mode=comprehend `mission_compiler.rs` | 31023→741; `context_loss=false`; shows the real select surface |

Continuation rail is healthy. **Initiation** is the miss: product vocabulary does not bind a FILE, so land spends \(T\approx 1100\) class tokens on the world default hub.

---

## 4. Prompt-IR (mechanism, not flavor)

A **Prompt-IR** record is a bounded feature struct compiled from the goal (and, later, from a structure catalog). It is **not** a reconstruction of anyone’s system prompt.

```text
PromptIR {
  mode:      Read | Design | Implement | Mut | New | NonAst | Ver | Prom | Explore
  atoms:     subset of T
  lexicon:   Option<(term, path)>     # product-term bind
  path, name: Option as today
  kind:      Option<K_core>
  signals:   bitset {plan, verify, memory, refuse, skill, loop, xml_tools}
}
```

**Compile rule (Phase 1–2):**

1. Parse `path::name` / source FILE (existing).
2. Lexicon scan \(O(|L|)\). Hit + no `path` → treat as **known FILE** for Read/Design (`comprehend_known_file`, Ĵ=80). Hit + edit/fix/patch → Job A still requires `path::name` (do not invent a symbol).
3. Intent bits (existing `comprehend_intent` / `improve_intent` / `ponytail_intent` / `k_core_kind_from_goal`) become fields of `PromptIR`, not a second matcher.
4. `SelectPlaybook` remains exact argmin of \(\hat J\) over matches. IR only **narrows the match set**.

[Algorithmic Master]: This is the same \(O(|P|)\) argmin. IR is \(O(|g|+|L|)\) preprocess.

Mapping from **P0 section names** (structure only) onto rails already shipped:

| Frontier section (name only) | Fluency rail already | Gap |
|------------------------------|----------------------|-----|
| `tool_calling` / `antml:invoke` / Tools | `next_calls[]` (17 tools) | none — do not add a tool |
| `system-reminder` / `system_reminder` | `--last-reply` continuation | none |
| `autonomous-loop` | `run_closed_loop` | auto-chain Ver after Mut (Phase 4, optional) |
| `Memory` / `memory_filesystem` | not a hot-path store | **refuse** new memory MCP; optional offline 3711 only |
| `Context management` / pack | `pack_context` R1–R7 | none |
| `refusal_handling` | refuse-as-playbook | none |
| `workflow` / plan-then-act headings | missing as a playbook | `council_design` (Phase 3) |
| `making_code_changes` / YAGNI-like | `ponytail_implement` Ĵ=240 | handoff from Design via continuation |
| `skill-name` / SOPs | Cursor skill + playbooks | lexicon, not new skills per vendor |
| `verify` / `Behavior – Verification` | `verify_on_apply` Ĵ=160 | keyword-only today; IR `signals.verify` can match |
| `maximize_parallel_tool_calls` | Fluency follow-rate **sequential** | **keep sequential** (cost model \(S\); do not spray) |

phodal’s four base patterns → Fluency:

| Pattern | Fluency analogue |
|---------|------------------|
| By-specific (keywords) | today’s `contains("improve")` — keep as fallback |
| Instruction template | playbook `next_calls` + `refuse_if` |
| By-proxy (act as) | **do not** add persona playbooks; Council/Ponytail are *modes*, not characters in the compiler |
| By-demonstration | scripted eval fixtures (already) |

---

## 5. Mode routing (Council / Ponytail / Decision) without blending

The user’s master prompt is a **prompt-pattern**, not a new daemon mode.

| User mode | Fluency compile | Ĵ |
|-----------|-----------------|---|
| MODE 1 Council (design / architect / how should we) | `council_design` = query-optional + `pack_context` comprehend. Never land if lexicon or FILE bound. Never surgery. | 90 |
| MODE 2 Ponytail (implement / yagni) | `ponytail_implement` (AGENT-3719) | 240 |
| MODE 3 Five-adviser (should I / stuck between) | **Out of \(\mathcal{T}\)** — do not add a playbook. Suite marks N/A. Agents answer in prose. | — |
| Product-ask without lexicon | `explore_unknown_crate` (keep) | 1623 |
| Product-ask **with** lexicon (Phase 1) | `comprehend_known_file` on bound path | 80 |

Council designs; Ponytail implements. Compiler must not blend: `council_design` refuses `execute_ast_surgery`; `ponytail_implement` still never lands and never surgery-first. Handoff = `--last-reply` after the design comprehend (`continuation_kind=advance` → ponytail only when the **new** goal contains implement/yagni, not automatically).

---

## 6. Formal claims (proof or estimation protocol)

**Claim A (lexicon Γ).** For goal \(g\) with a unique lexicon hit and no `path::name`,

\[
J_{\mathrm{opt}}=80,\quad J_{\mathrm{naive}}=1623,\quad \Gamma=20.2875
\]

Derivation: Ĵ tables already shipped (`comprehend_known_file` / `explore_unknown_crate`). Not a new measurement.

**Claim B (entropy).** First-call optimal rate on the lexicon suite \(\ge 0.95\) (same F3 target). Random among 8 Nav-ish tools is \(\sim 1/8\). Lexicon reduces the match set to one playbook.

**Claim C (safety).** Wrong-hub Mut probability: Phase 1 bind is Read-only ⇒ \(\Pr[\mathrm{applied}\mid\mathrm{wrong\,hub}]=0\). Phase later that auto-Muts a lexicon path is **forbidden** without `path::name` or K_core kind.

**Claim D (complexity).** Unchanged: select \(O(|P|)\); lexicon \(O(|L|)\), \(|L|\le 64\); no item \(>B\) in Evict.

**Claim E (copyright).** Catalog bytes contain paths, heading *titles*, XML *tag names*, and signal bit names. Prompt bodies \(\notin\) repo. Enforce with a CI grep over `docs/project-files/16-agent-fluency/AGENT-3721*` for banned vendor prompt fingerprints if needed — optional, not Phase 0.

If closed-form Admit for “any English task” is wanted: **intractable**. Substitute: published suite \(\mathcal{F}\) plus a new **lexicon suite** \(N\ge 20\) product terms. Do not inflate \(\mathrm{Cov}_{\mathcal{T}}\) with Mode-3 personal decisions.

---

## 7. Buildable roadmap

### Phase 0 — this PR (charter + categorize)

**Build:** this doc, taxonomy JSON, MCP evidence JSON, FLUENCY.md pointer.  
**Deps:** none (reads 3700/3716/3720 + live daemon).  
**Claim:** product-ask gap is initiation/lexicon, not missing tools.  
**Metric:** evidence `land_hub_path` recorded; taxonomy `copyright_posture=structure_only`.  
**Gate:** docs review. **No** `tickets.yaml` pending row (would flip `next_open`).  
**QA:** compiler still emits `explore_unknown_crate` for the locked improve-fluency string.

### Phase 1 — product-term lexicon (read-only bind) — **implemented**

**Build:** `PRODUCT_TERM_LEXICON` in `mission_compiler.rs` + Python mirror. Seed:

| term (word-boundary) | path |
|----------------------|------|
| `fluency` | `crates/symbotree-daemon/src/mission_compiler.rs` |
| `pack_context` / `ctxpack` | `crates/symbotree-daemon/src/platform.rs` |
| `playbook` | `crates/symbotree-daemon/src/mission_compiler.rs` |

**Deps:** Phase 0.  
**Claim:** “improve fluency” → `comprehend_known_file` Ĵ=80; land_emitted=false. Unknown product-ask still explores.  
**Metric:** fixture follow-rate \(=1.0\); Job A `improve path::name` still Ĵ=220; Mut kind tokens unchanged.  
**Gate:** replace the 3716 lock that *requires* land on improve-fluency; keep a fixture that unknown “improve the frobnicator” still explores.  
**QA:** word-boundary (`contains_word`); “fluency” inside a path token does not double-bind.

### Phase 2 — Prompt-IR struct (no new playbook) — **implemented**

**Build:** `PromptIR` filled by existing intent fns + lexicon + signal bits; `initiation_matches` reads IR. Golden: [`AGENT-3721-prompt-ir-golden.json`](./AGENT-3721-prompt-ir-golden.json) (≥30 goals).  
**Deps:** Phase 1.  
**Claim:** one struct, same \(|P|\).  
**Metric:** golden JSON of IR for 30 goals; byte-stable.  
**Gate:** no Ĵ table change except documentation.

### Phase 3 — `council_design` playbook — **implemented**

**Build:** Full playbook Ĵ=90; match design/architect/“how should we” **without** implement/yagni/Read; lexicon or FILE ⇒ no land. Catalog was 19/32; now 20.  
**Deps:** Phase 2.  
**Claim:** Council≠Ponytail≠Mut.  
**Metric:** `land_emitted=false`; `execute_ast_surgery` absent from `next_calls`.  
**Gate:** `|P|<=32` still (20 Full rows; no stub dropped).  
**QA:** “implement council_design” stays Ponytail; “understand council_design” stays Read/explore; “how should we architect fluency” → `council_design` Ĵ=90. Unbound Design still explores.

### Phase 4 — Council→Ponytail continuation — **implemented**

**Build:** `--last-reply` after council comprehend does **not** auto-implement (`continuation_kind=done`, `upgrade_path` named). A new `implement`/`yagni` goal selects `ponytail_implement` (Ĵ=240), including when a lexicon FILE is bound (no longer stolen by Read-80). If `--last-call` still carries the Council pack note (or last-reply `playbook_id=council_design` / Design IR), continuation `advance`s to ponytail’s reuse query — never surgery.  
**Deps:** Phase 3.  
**Claim:** \(E=0\) vs silent Mut after design.  
**Metric:** same_payload_retry still refused on the identical Council comprehend.

### Phase 5 — offline \(Q\) on IR bits — **implemented**

**Build:** Prompt-IR bits (`ir_design` / `ir_ponytail` / `ir_lexicon`) OR into φ slots 34–36 (unused on the 3711 corpus). \(d=40\) unchanged. Cal gate + fail-closed LOAD unchanged. Maturity pin unchanged (not audited, not rewritten). Lexicon suite = 32 Design near-Ĵ pairs (80 vs 90); ridge fit is offline only (`run_ir_trainer`).  
**Deps:** Phase 2 + 3711.  
**Claim:** +pp on held-out lexicon suite at same \(J\) band (\(\varepsilon=25\)). **No hot-path SGD.** Default compile stays argmin-Ĵ (`q_tiebreak_applied=false`).

### Final falsification

**Success:** lexicon suite median \(\Gamma\ge 6\) vs land; follow-rate \(\ge 0.95\); F12 edge denylist intact; no leaked prompt body in git; `mcp_tools_new=0`.  
**Failure:** median product-ask still lands on bootstrap; wrong-file apply; catalog `next_open` flipped without a phase vote; public allowlist widen; or “Fluency now contains Claude’s prompt.”

---

## 8. Stress-test of this design

| Break | Mitigation |
|-------|------------|
| Lexicon binds the wrong file | Read-only Phase 1; word-boundary; suite includes near-misses |
| “fluency” in every goal steals explore | bind only with improve/comprehend/product-ask, not with navigate/sast/heal |
| Council playbook steals Job A | `path::name` + edit still Ĵ=220 |
| Prompt-IR becomes an LLM call | forbidden in hot path; Phase 5 offline only |
| Vendoring leaks | structure catalog; corpora stay `/tmp` |
| Parallel tool spray (Cursor P0 pattern) | Fluency keeps sequential `next_calls` (cost \(S\)) |
| **Simpler wins** | Phase 1 lexicon alone captures \(\Gamma\approx 20\) of the product-ask win. Stop there if Phase 3 Ĵ=90 does not beat “just bind the file.” |

---

## 9. Non-goals

- New MCP tool or `pack_context` mode.
- Opening `agents/tickets.yaml` as `pending` in this PR.
- Copying or reconstructing vendor system prompts.
- Mode-3 personal decision council inside the compiler.
- Widening public edge; L5; multi-host fakery; maturity overwrite.

---

## 10. Ponytail note (implementation, when Phase 1 is accepted)

YAGNI: the first rung that holds is a 10-line `contains_word` lexicon in `parse_source_path_from_goal` / `initiation_matches`, plus fixture edits. Stdlib `str` + existing `contains_word`. No new crate. One test file extension on `mission_compiler.rs` unit tests + Python mirror. Deliberate corner-cut: lexicon is hand-authored, not mined from the leak repos — upgrade path = Phase 2 IR bits if \(|L|\) grows past 64.
