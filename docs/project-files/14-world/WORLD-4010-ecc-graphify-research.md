# WORLD-4010 Research Integration — ECC + Graphify → Symbotree

**Date:** 2026-09-16  
**Status:** Research complete. Next-agent prompt: [`WORLD-4010-agent-prompt-pack.md`](./WORLD-4010-agent-prompt-pack.md). First ship charter: [`WORLD-4011-cross-file-edge-honesty.md`](./WORLD-4011-cross-file-edge-honesty.md) (code not started).  
**Input:** GitHub clones of [affaan-m/ECC](https://github.com/affaan-m/ECC) and [Graphify-Labs/graphify](https://github.com/Graphify-Labs/graphify)  
**Method:** Fluency `comprehend_known_file` of `crates/symbotree-daemon/src/mission_compiler.rs` (Ĵ=80, continuation `done`) + clamped dual-file pack of `world.rs`/`platform.rs` (R5: did not retry) + source-level read of both external trees  
**Council rule:** `mcp_tools_new=0`. Do not widen public `autonomy-edge`. Never SGD on the Fluency compile path. Never set `SYMBOTREE_ALLOW_TOOLS=all`.

Provenance:

| Repo | Tip SHA | Tree | Notes |
|------|---------|------|-------|
| `affaan-m/ECC` | `8321021c54d670126ce3b2969d5deb880b4b0c2a` | 3716 files; 292 skills; 68 agents | MIT; plugin + `ecc2/` Rust control plane (alpha) |
| `Graphify-Labs/graphify` | `26b02b5e3430e4ab85dd7e72c7b98836d8e65c48` | default branch `v8`; Python library + skillgen | Apache-2.0; tree-sitter AST; Leiden communities |

Adjacent (not cloned, README-only): WeftOS `clawft-graphify` maps Graphify entities into an ECC CausalGraph/HNSW/CrossRefStore. That bridge is **parked** here — HNSW is CACHE-4405, CausalGraph is a new ontology, and Symbotree already has a Merkle world field.

---

## 1. What the two systems actually are

### 1.1 Graphify — a queryable concept graph, not a STREAM

Graphify’s pipeline is six pure stages with no shared mutable state (`ARCHITECTURE.md`, locked by `tests/test_architecture_doc.py`):

```text
detect() → extract() → build() → cluster() → analyze helpers → report/export
```

Every extractor emits the same schema:

```json
{
  "nodes": [{"id": "...", "label": "...", "source_file": "...", "source_location": "L42"}],
  "edges": [{"source": "...", "target": "...", "relation": "calls|imports|uses|...", "confidence": "EXTRACTED|INFERRED|AMBIGUOUS"}]
}
```

What it sells to agents:

- **Query instead of grep.** If `graphify-out/graph.json` exists, the skill jumps to `graphify query "<question>"` and never re-detects.
- **Honest edges.** `EXTRACTED` = explicit in source (import, direct call). `INFERRED` = second-pass call-graph / co-occurrence. `AMBIGUOUS` = human review in `GRAPH_REPORT.md`.
- **Communities.** Leiden (graspologic native Rust, seed=42) with Louvain fallback; oversized communities split; cohesion scores.
- **God nodes.** Highest-degree concepts after stripping builtins, file-hub stubs, and mock names.
- **Path / explain.** Shortest path between two labels; one-node neighborhood dump.
- **Token budget on retrieval.** MCP `query_graph` / `get_neighbors` / `get_community` take `token_budget` (default 2000).
- **Always-on instruction.** Injected into `AGENTS.md` / `CLAUDE.md`: for codebase questions, run `query`/`path`/`explain` first; `GRAPH_REPORT.md` is last resort.
- **Not a vector index** for code. Code extraction is tree-sitter, zero LLM credits. Docs/PDFs/media take an optional semantic pass.
- **MCP surface.** `query_graph`, `get_node`, `get_neighbors`, `get_community`, `god_nodes`, `graph_stats`, `shortest_path`, plus GitHub `list_prs` / `get_pr_impact` / `triage_prs` (community blast radius).
- **Incremental cache.** AST cache namespaced by package version + schema (`cache/ast/v{version}-s{schema}/`); semantic cache fingerprinted by extraction prompt, not by package patch.
- **Watch / git hooks.** Rebuild on file change or post-commit / post-checkout.
- **Skillgen.** One Python generator emits skills for Claude, Cursor, Codex, Copilot, OpenCode, Gemini, Aider, … (~15 hosts) from fragments.

Security model (`SECURITY.md`): SSRF allowlist + private-IP block, 50 MB fetch cap, graph paths must resolve inside `graphify-out/`, `sanitize_label` on MCP text, untrusted-source hash-stamped delimiters on the LLM semantic pass, `os.walk(..., followlinks=False)`.

Benchmarks they publish (same harness, Kimi K2.6, blind second judge κ=0.81): LOCOMO recall@10 **0.497** vs mem0 0.048; graph build **$0** LLM; LongMemEval-S 76% tied with dense RAG. Code-intel suite is ERPNext (~1M LOC) with 689 weekly AST checkpoints.

### 1.2 ECC — a harness operating system, not a code graph

ECC (Everything Claude Code) is a **plugin catalog + hook runtime + memory vault + instinct learner**, portable across Claude Code, Codex, Cursor, OpenCode, Gemini, Zed, Copilot.

What it actually ships:

| Layer | Shape | Count / note |
|-------|-------|----------------|
| Agents | Markdown + YAML frontmatter specialists | 68 (planner, architect, reviewers, build-resolvers, loop-operator, harness-optimizer, …) |
| Skills | Workflow markdown in `skills/` | 292; **skills-first**, `commands/` is a shim |
| Hooks | PreToolUse / PostToolUse / Stop / SessionStart / PreCompact | Stable IDs + fingerprint sidecar so reorder cannot silently swap IDs |
| Instincts (CL v2.1) | Atomic trigger→action YAML with confidence 0.3–0.9 | Project-scoped by git-remote hash; promote to global after 2+ projects |
| Memory vault | Portable `ecc.memory.v1` Markdown | Scopes: `project` (fail-closed `.gitignore`), `team` (VCS), `user` (`~/.ecc/memory/`) |
| AgentShield | Scan of `.claude/` itself | CLAUDE.md injection, MCP allowlists, hook interpolation, agent tool access |
| GateGuard | PreToolUse block | Destructive bash (`rm`, force checkout, `find -exec`) |
| Strategic compact | PreToolUse on Edit/Write | Suggest `/compact` at **phase boundaries** using real context-token size, not call count |
| ecc2 | Rust control plane (alpha) | SQLite sessions, worktrees, harness-eval with SHA-256 config digest + promotion gate + immutable audit + rollback |

Instinct pipeline (the interesting bit):

```text
Pre/PostToolUse observe (100%) → JSONL observations (project-hash)
  → background Haiku pattern detect
  → instincts/personal/*.yaml (confidence + evidence)
  → /evolve clusters into skill/command/agent
  → /promote project → global when seen in 2+ repos
```

Memory is **untrusted context, never executable instructions**. The vault is explicitly not a task tracker, secret store, or policy engine.

ecc2 `harness-eval` is the most Symbotree-shaped ECC artifact: candidate JSON canonicalized and addressed by SHA-256; unique seeds; min-samples / mean-delta / win-rate gates; SQLite triggers reject mutation of candidate/eval/audit rows; failed health restores the prior pointer. They refuse to claim RL, network evaluators, or auto-rewrite of prompts.

---

## 2. What already exists (do not rebuild)

Packed from `mission_compiler.rs` (`digest_id=f4d8d3f50bd48aa8…`) and `world.rs` (clamped dual-file pack, `digest_id=465805eb80bf8a86…`).

### 2.1 Graphify capabilities already in WORLD / CTXPACK

| Graphify | Tip equivalent | Why not rebuild |
|----------|----------------|-----------------|
| Tree-sitter AST extract | `symbotree-parser` polyglot + KERNEL-4201 one-parse-per-epoch | Broader than Graphify’s Python-first extractors |
| Query instead of grep | Fluency R1 `pack_context` comprehend; `query_ast_node` | Compiler already refuses land-on-known and nameless query dumps |
| Token-budgeted subgraph | Response budget clamp (default 8000), land/roam/travel budgets, `Evict_B` | Honesty via `clamped` + recovery_hint, not a second budget knob |
| Shortest path | WORLD-3303 `pack_context` `mode=travel` Dijkstra on crate meta-graph; `probe` is k-hop corridor | Continent path, not concept path — see gap 3.1 |
| God nodes / hubs | Land hub-bank + density eviction + quotient atlas (`aid`) | File-level hubs, not symbol-degree |
| Incremental update | WORLD-3305 / `mode=evolve` git-delta patch; `H(S)` Merkle | Working-tree watch is the remaining delta |
| Graph diff (paths) | Evolve reports added / retained / removed paths | Node/edge/confidence diffs are missing |
| Session persistence | WORLD-3602 WorldCommit; CTXPACK-4303 session pack reuse | Bit-identical `H(S)` on restart |
| Site memory | WORLD-4002 engram ledger per `H_node`/`node_id` | STREAM-shaped, lease-gated, no chat log |
| Always-on “pack first” | `.cursor/rules/symbotree-pack-context.mdc` R1–R7 | Stronger than Graphify’s AGENTS.md snippet |
| Untrusted labels | `mask.rs` before parse; STREAM never echoes secrets | Stronger than `sanitize_label` |
| Bound paths | KERNEL-4202 `BoundPath`; Graphify’s `validate_graph_path` analog | Already fail-closed |
| No vector store | CACHE-4405 embeddings **parked**; STREAM is the retrieval | Graphify’s “not a vector index” is already doctrine |
| Community as subsystem | Continents = `crates/*` + documented bridges | Crate topology, not Leiden modularity — see gap 3.2 |
| Wiki / HTML viz | Out of product. STREAM is the agent surface | Refuse Graphify HTML as a kernel feature |
| Skillgen 15 hosts | Fluency is the private-plane compiler; Cloud Agent harbor is AGENT-3734 | Multi-host skillgen is a distribution problem, not a kernel one |

### 2.2 ECC capabilities already in Fluency / KERNEL

| ECC | Tip equivalent | Why not rebuild |
|-----|----------------|-----------------|
| 68 specialist agents | Playbook catalog `\|P\|≤32`, linear select | Agent zoo **raises** \(J\) (extra \(S\) and \(E\)). Fluency’s point is one compiler |
| Skills-first vs command shims | Playbooks + PromptIR; slash `/plan` → Council, `/simplify` → Ponytail | Already the design |
| Plan before execute | `council_design` Ĵ=90 then `done`; Ponytail implement is a **new** goal | Do not blend Council and Ponytail |
| Verify before claim | `verify_on_apply` playbook; surgery dry_run then apply | AGENT-3709 |
| Strategic compact (schema) | R4 schema prefix once; session_pack_reuse hit omits body (CTXPACK-4310) | Phase-boundary compact is the remaining idea |
| PreCompact save | `persist_world_commit` / engram on lease-apply | Need an explicit compact-hook analog only if the host fires PreCompact |
| Memory vault scopes | Engram (site) + session pack (turn) + WorldCommit (world) | Markdown `ecc.memory.v1` would **duplicate** and invite prompt injection |
| Recall is evidence not certainty | Hess/NLI on engram summaries (WORLD-4006); `context_loss` refuse-to-reason | Already fail-closed |
| Harness-eval SHA-256 + audit | Maturity pin content hash; Cal/Hess gates; scripted Fluency eval | ecc2’s promotion arithmetic is a useful **shape** for Q-load, not a second registry |
| AgentShield (scan the agent config) | SAST + secret_guard + affordance_gate + `refuse_if` | Rebin as a soak of `.cursor/rules` + MCP allowlist, not a new npm dep |
| GateGuard destructive bash | Cloud/agent rules already constrain pkill, force-push, `SYMBOTREE_ALLOW_TOOLS` | Keep; do not import GateGuard JS |
| Eval-driven development | Fluency scripted eval + lovability suite + self-evolution runbook (AGENT-3722) | Already the gate |
| Search-first | Ponytail: reuse in-tree → stdlib → installed dep → one line | Registry/GitHub search is optional preflight, not a playbook steal |
| Cross-harness install | Cursor MCP soak + Cloud Agent harbor | ECC’s 7-harness matrix is their product; not ours |
| Instinct promotion | Offline \(Q\) fail-closed unless `SYMBOTREE_MISSION_Q_LOAD=1` and Cal passes | Instincts that mutate PLAYBOOKS without Q are **refused** |

---

## 3. Where they help — in Symbotree style

Triage: **ship** (narrow ticket on an existing mode/field), **rebin** (same idea, different address), **park**, **refuse**.

### 3.1 Cross-file EXTRACTED / INFERRED edges (ship — highest leverage)

**Gap.** `query_ast_node` and STREAM are **per-file**. Graphify’s second pass resolves `calls` / `imports` / `inherits` / `mixes_in` **across files** and stamps every edge `EXTRACTED|INFERRED|AMBIGUOUS`. World travel is crate-`Cargo.toml` Dijkstra, not symbol call-graph.

**Symbotree shape.** Do **not** add `query_graph` MCP. Attach a typed edge table to the existing AST cache (CACHE-201 already has `edges`) and **emit** it:

- on `mode=roam` / `mode=quest` as compact `op[calls]` / `op[imports]` markers with `confidence`
- on `mode=travel` as an optional symbol-corridor **inside** the dest continent (WORLD-3303 already forbids full dest dump)

Honesty fields: `extracted_n`, `inferred_n`, `ambiguous_n` (parallel to `context_loss`). Ambiguous edges never bind surgery.

**Refuse:** using INFERRED edges as `H_node` identity or as surgery targets.

### 3.2 Leiden communities as a **tint**, not as continents (rebin)

**Gap.** Continents are crates. Graphify communities are modularity clusters — they surface “surprising” cross-module coupling that crate topology hides (e.g. `platform.rs` talking to a leaf test fixture).

**Symbotree shape.** Compute Leiden (or reuse the existing Cheeger/community sweep in `symbotree-decoder` conflict.rs — already \(O(k|E|)\) Lanczos) over the **StructuralGraph** already built in UNIFY-2400 roam residual. Stamp `community_id` + `cohesion` on hub JSON (`enrich_locus_row`). Quest already scores continents; add community as a **tie-break**, not a second atlas.

God-node ranking then becomes: high degree **inside** a community after builtin-noise filter — a hub-bank prior, not a new tool. Graphify’s `_BUILTIN_NOISE_LABELS` (str/int/Mock/Path/Any/…) is copyable as a deny-list on STREAM labels.

**Refuse:** replacing continents with Leiden. Continents are lease/merge/tenant units.

### 3.3 Token-budgeted concept query as quest, not a new tool (ship)

Graphify’s `query_graph(question, mode=bfs|dfs, depth=1..6, token_budget=2000)` is exactly `pack_context` `mode=quest` with a keyword seed plus a hard token cap.

**Symbotree shape.** Extend quest’s existing locus score with:

- keyword / `query_ast_node` name hit as the seed
- BFS vs DFS as the existing travel `policy` (`fast` ≈ BFS, `hunt` ≈ DFS)
- emit a **scoped subgraph STREAM** (nodes+EXTRACTED edges only by default) that stops at `token_budget` **before** the response clamp, so `clamped=false` is the common case

`shortest_path(source,target,max_hops)` rebinned onto `mode=travel` with **symbol** endpoints when both names resolve via `query_ast_node`. Unresolved names → `named_miss` comprehend of the file (AGENT-3718), never a dangling INFERRED path.

### 3.4 Always-on “graph first” is a Fluency continuation, not a skill file (ship)

Graphify’s `always_on/agents-md.md` is three bullets. Fluency already compiles this. The missing **behavior** is: when the user asks “how does X connect to Y”, PromptIR should select travel/quest **before** comprehend-file, and **never** grep.

**Symbotree shape.** One PromptIR signal (`signals.graph_path` or reuse `world_navigate`) when the goal has two names + connect/trace/between. Playbook emits `query_ast_node` ×2 then `pack_context mode=travel`. Catalog size stays `\|P\|≤32`.

### 3.5 Evolve should diff **edges**, not only paths (ship)

Graphify `graph_diff` returns new/removed nodes **and** edges with confidence. World evolve already reports path add/retain/remove and `H(S)` change.

**Symbotree shape.** On evolve, also emit `edge_delta` `{extracted_added, inferred_added, extracted_removed}` bounded by the same `Evict_B`. This is the blast-radius Graphify sells as `get_pr_impact`, without talking to GitHub: the PR is the git delta we already have.

`list_prs` / `triage_prs` **park** (host GitHub MCP exists; do not grow the local allowlist).

### 3.6 Working-tree watch as evolve-on-mtime (park)

Graphify `--watch` and post-commit hooks rebuild the graph. World evolve is git-sha based. Uncommitted edits currently wait for the next pack.

Park behind a measured KPI: if roam `context_loss` or stale_hash rate on dirty trees exceeds a floor, add an mtime serial (platform.rs already has `file_serial_map` / `file_fingerprint`) to trigger evolve without a commit. Do not install git hooks from the daemon.

### 3.7 GRAPH_REPORT suggested questions (rebin)

After land, Graphify writes “suggested questions” from AMBIGUOUS edges, bridge nodes, and low-cohesion communities.

**Symbotree shape.** Fluency `face.next_move_plain` is already this channel. After land, optionally fill `next_move_plain` from the cheapest unread hub + one surprising cross-continent edge (from 3.2 tint). No markdown artifact in the repo.

### 3.8 Rationale / ADR / `# WHY:` as non-AST nodes (rebin)

Graphify lifts `# NOTE:` / `# WHY:` / ADR citations into first-class nodes. SymboDoc already packs documentation claims (SYMBODOC-3800). `non_ast_adapt` is the playbook for JSON/YAML/MD.

**Rebin:** when packing a file, retain `comment` kinds that match `WHY|NOTE|SAFETY|INVARIANT` as STREAM `op[rationale]` **only if** `context_loss` would otherwise be true without them. Do not invent a docs subgraph.

### 3.9 Instincts as Q-gated catalog **candidates**, never as live PLAYBOOKS (park / refuse-as-written)

ECC instincts are the most tempting anti-pattern. They look like Fluency self-evolution. They are not:

- Fluency PLAYBOOKS are a **frozen calibrated catalog** (`maturity_pin_content_hash`, `j_weights_frozen`, `|P|≤32`).
- AGENT-3711 / 3721: offline \(Q\) is fail-closed unless `SYMBOTREE_MISSION_Q_LOAD=1` **and** Cal passes. **Never SGD on the compile path. Never rewrite the maturity pin.**
- ECC writes instincts from a background Haiku that reads tool traces. That is an untrusted model writing policy.

**Allowed park:** append-only **observation JSONL** (project-hash, like ECC) that a **human + Cal** can later promote to a **new** playbook id via the existing self-evolution runbook (AGENT-3722). Promotion looks like ecc2 harness-eval: SHA-256 of the candidate playbook JSON, min-samples, mean-ΔJ, win-rate, immutable audit, rollback of the active pin on failed health.

**Refuse:** auto-evolve of PLAYBOOKS; project instincts that silently change `select_playbook`; importing ECC’s 292 skills.

### 3.10 Strategic compact at **phase** boundaries (ship)

ECC is right that auto-compact mid-surgery is the failure mode. Fluency already has `council_design` → `done` as a phase cut, and Ponytail is a new goal.

**Symbotree shape.** When `--last-reply` is a successful surgery/verify and the next user goal is a **new** phase (implement after design, or a different `path::name`), emit `face.next_move_plain = "compact: phase boundary; reuse digest_id; do not re-land"`. Do not call `/compact` for the host. Optionally persist WorldCommit here (already exists).

Hook-driven suggest-compact.js **refuse** (Node, host-specific). Compiler continuation is the rail.

### 3.11 Unified Memory Vault markdown (refuse as storage, steal the scope policy)

`ecc.memory.v1` Markdown in `.ecc/memory/project|team|user` is the wrong medium: agents treat markdown as instructions (ECC themselves warn “untrusted”). WORLD-4002 engrams are JSON with Merkle parent and STREAM summaries ≤80 tokens.

**Steal:** the **scope table** and fail-closed gitignore.

| ECC scope | Symbotree address |
|-----------|-------------------|
| `project` | WorldCommit + engram under `.symbotree/world/<id>/` (already gitignored / plane-local) |
| `team` | PEG (WORLD-4004) + same-tenant merge (E3); never a chat bus |
| `user` | **Refuse** as a cross-repo instinct store until Q-load exists |

Treat recalled engrams as WORLD-4006 already does: Hess/NLI or structured refuse.

### 3.12 Hook profiles + fingerprint sidecar (rebin)

ECC’s `hooks.json` + `hooks.metadata.json` fingerprint (matcher+command) so reorder cannot swap IDs is excellent engineering.

**Symbotree shape.** Apply to Fluency `PLAYBOOKS` golden tests and to soak MCP tool descriptors: a sidecar of `{id, fingerprint}` already exists in spirit as PromptIR goldens (`PROMPT_IR_GOLDEN_GOALS`). Add fingerprint of `next_calls[0]` matcher so a catalog reorder fails CI the way ECC’s `validate-hooks.js --update-fingerprints` does.

Do not port the JS hook graph.

### 3.13 AgentShield as a soak of **our** surfaces (rebin)

Scan targets: `.cursor/rules/**`, `scripts/cursor_local_mcp.py` allowlist, public `autonomy-edge` allowlist byte-stability, `SYMBOTREE_ALLOW_TOOLS` never `all`. That is SAST + existing allowlist tests, not `npx ecc-agentshield`.

Steal the **threat list**: prompt injection in rules, overly permissive MCP, hook interpolation, agent tool access. Map onto KERNEL refuse codes already listed in Fluency `refuse_if`.

### 3.14 MinHash LSH for graph dedup (refuse as identity; park as retrieval)

Graphify uses MinHash+band-LSH to dedup corpus files without scipy. CACHE-4400 already **refused** LSH as cache identity. Same ruling: `H_node` stays ordered Merkle. If we need near-duplicate **files** in detect(), MinHash may sit next to CACHE-4402 op-set `aid` as retrieval only, never as surgery address.

### 3.15 SCIP ingest (WORLD-4015 — extractor adapter)

Graphify’s `scip_ingest.py` is an unwired skeleton for SCIP-JSON → nodes/edges, with stub external nodes so edges never dangle. WORLD-4011 is the native second pass. WORLD-4015 steals the **job** (not the crate): SCIP-JSON → CACHE-201 `scip_ref` beside 4011, stubs so edges never dangle, SCIP wires never `H_node` / surgery / `nodes.hash`. Opt-in `SYMBOTREE_SCIP_INGEST=1`.

### 3.16 ecc2 TUI / session daemon (park)

Worktree-aware multi-session control is WORLD-3605 leases + 3606 orchestrator. A second dashboard is out of scope. Steal only the **harness-eval digest + rollback** shape for any future Q-loaded playbook pin.

### 3.17 WeftOS CausalGraph bridge (park / refuse-as-product)

Mapping `Calls`→`Causes`, `Contains`→`Enables` is a forensic ontology, not code intelligence. Do not invent causal edge types. If we ever need “why did this change”, that is engram `a` (action) + `J` + `git_sha`, already on WORLD-4002.

---

## 4. Target architecture (one graph, one compiler, zero new tools)

```text
source
  → CACHE-203 mask
  → Tree-sitter parse (one epoch)
  → H_node + content_hash + node_id     ← IDENTITY (surgery)
  → CACHE-201 nodes + **cross-file edges** with EXTRACTED|INFERRED|AMBIGUOUS
  → thresholded STREAM + digest_id      ← EXACT pack reuse
  → StructuralGraph (UNIFY-2400)        ← roam residual / PageRank
  → community tint + god-degree prior   ← hub-bank / quest tie-break
  → pack_context modes:
        comprehend / edit / land / roam / travel / probe / quest / evolve / merge
        travel(symbol,symbol)  ≡ graphify path
        quest(question,budget) ≡ graphify query
        evolve.edge_delta      ≡ graphify graph_diff
  → Fluency next_calls[] orders those modes
  → WORLD-4002 engram on lease-apply    ≡ memory vault (site)
  → Q-gated playbook pin (ecc2 eval)    ≡ instincts after Cal, never before
```

Cost model unchanged: \(J = T + 50S + 200E\). Cross-file edges that save a grep spray drop \(T\) and \(S\) without adding a tool (\(E\) stays 0 vs a new MCP).

---

## 5. Ticket sketch (not opened here)

| Id | Idea | Kind | Depends |
|----|------|------|---------|
| WORLD-4011 | Cross-file EXTRACTED/INFERRED/AMBIGUOUS edges in AST cache; STREAM honesty counts | ship | CACHE-201, KERNEL-4201 |
| WORLD-4012 | Community tint + builtin-noise-filtered god-degree on hub JSON | rebin | UNIFY-2400 StructuralGraph, decoder Cheeger |
| WORLD-4013 | Quest/travel bind **symbol** endpoints via `query_ast_node`; named_miss on miss | ship | AGENT-3718, WORLD-3303 |
| WORLD-4014 | Evolve `edge_delta` bounded by Evict_B (PR blast radius without GitHub) | ship | WORLD-3305, 4011 |
| AGENT-3740 | PromptIR `connect/trace` → query×2 then travel; no grep | ship | AGENT-3721 PromptIR |
| AGENT-3741 | Phase-boundary compact hint on continuation (no host `/compact`) | ship | AGENT-3717 |
| AGENT-3742 | PLAYBOOKS fingerprint sidecar (ECC hooks.metadata analog) | rebin | AGENT-3703 goldens |
| AGENT-3743 | Observation JSONL + ecc2-shaped eval **for future** playbook pins | park | AGENT-3711 Q-load, 3722 runbook |
| CACHE-4406 | MinHash file-dedup as retrieval only | park | CACHE-4402 aid; 4400 refuse-as-identity |
| WORLD-4015 | SCIP ingest as CACHE-201 extractor adapter | park | WORLD-4011 native second pass; CACHE-201 edges |
| — | New MCP `query_graph` / `god_nodes` / `explain` | **refuse** | `mcp_tools_new=0` |
| — | 68-agent zoo, 292-skill import, instinct auto-mutate PLAYBOOKS | **refuse** | catalog bound + no SGD |
| — | AgentShield npm, GateGuard JS, ecc.memory.md, Graphify HTML/wiki | **refuse** | wrong medium |
| — | HNSW / CausalGraph / embeddings | **park/refuse** | CACHE-4405, WORLD-4006 |

---

## 6. What we should **not** copy even though it looks like a win

1. **More tools.** Graphify’s 11 MCP tools are a catalog explosion. Symbotree’s compression comes from **one** `pack_context` with modes. Follow-rate ≥ 0.95 dies if the model must pick among `god_nodes` vs `get_community` vs `query_graph`.
2. **LLM semantic pass over docs.** SymboDoc already claim-packs markdown. Paying per-token to extract “knowledge” from PDFs fights the $0 graph-build claim Graphify itself advertises for **code**.
3. **HTML god-node theater.** Agents do not click `graph.html`. STREAM + `next_move_plain` is the report.
4. **Background Haiku writing policy.** That is how you get a skill that silently prefers a framework the current repo does not use. ECC v2.1 project-scoping is a patch on that; Q+Cal is the actual gate.
5. **Markdown memories.** ECC documents the injection hazard and then stores memories as markdown anyway. Engrams exist so we do not.

---

## 7. Deep notes (kept for implementers)

### Graphify extractors worth stealing **patterns** from (not code)

- Two-pass: structural walk, then call-graph resolution (`resolution.py`, language-specific `ruby_resolution.py`).
- Collision salt for node ids (`_disambiguate_colliding_node_ids`) — same problem as CTXPACK-1803 (`H_node` collision → need `node_id`).
- AST cache version+schema namespace so extractor bugfixes do not serve stale graphs — KERNEL-4201 epoch is the analog; keep it.
- Prompt-fingerprint (not package version) for any LLM-derived cache — if SymboDoc ever caches claim IR, fingerprint the claim schema, not the crate semver.
- `token_budget` **inside** the traversal so the response clamp is a backstop, not the planner.
- Untrusted-source `<untrusted_source path=… sha256=…>` delimiters on any LLM-touching path — maps to STREAM schema_ref + digest_id.

### ECC files worth stealing **contracts** from (not the JS)

- `hooks.metadata.json` fingerprint vs `hooks.json` (CI fail on drift).
- Instinct YAML: `trigger`, `confidence`, `domain`, `scope`, `evidence` — as the **schema of a parked observation**, not as a runtime.
- Memory vault: “recall before write”; “recall is evidence”; fail-closed gitignore on project scope.
- ecc2 harness-eval: digest address, unique seeds, min-samples, mean-delta, win-rate, trigger-immutable rows, rollback pointer.
- Strategic compact: **read actual input+cache tokens**, not tool-call count (they already demoted call-count to a weak secondary). Fluency should do the same if it ever emits a compact hint: use `tokens_per_goal` / `would_have_raw_tokens`, not step index.

### Fluency mapping cheat-sheet

| User phrasing | Wrong copy | Right rail |
|---------------|------------|------------|
| “how does X work” | Graphify query MCP | `comprehend_known_file` or `locate_known_symbol` (already) |
| “how does X connect to Y” | Graphify path MCP | AGENT-3740: query×2 + `mode=travel` |
| “what is everything coupled through” | `god_nodes` tool | Land hubs + 4012 degree prior in hub JSON |
| “remember this decision” | ecc.memory.md | WORLD-4002 engram on lease-apply |
| “learn from this session” | CL v2 instinct write | Parked JSONL; promote only via 3743 eval |
| “compact now” | ECC suggest-compact.js | AGENT-3741 phase-boundary `next_move_plain` |
| “is this PR safe” | Graphify `get_pr_impact` | WORLD-4014 evolve edge_delta on the branch diff |

---

## 8. Method honesty

- Fluency first call: `pack_context` comprehend `mission_compiler.rs` (`context_loss=false`, 97.5% reduction, 1318 stream tokens). Continuation `done`.
- Dual-file pack of `world.rs`+`platform.rs` returned `clamped=true` (`original_tokens=9950`, budget 8000). Per R5 the same payload was **not** retried; world STREAM preview (land/roam/travel/probe/quest/evolve/merge, MetaGraph, Dijkstra, hub-bank, engram attach) was used.
- External repos were cloned `--depth 1` to `/tmp/research-repos/` (not vendored). SHAs above.
- WeftOS Graphify↔ECC CausalGraph bridge was not cloned; only public docs were used; it is parked.
