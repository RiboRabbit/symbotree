# COGARCH-3525 | Agent tool-use standard (naming, calling, optimal paths)

**Status:** accepted (bounded PoC shipped)  
**Epic:** 15-cognitive  
**Depends on:** COGARCH-3524 (live soak LIVE-0001..0003), CTXPACK R1–R7, WORLD-3302..3305  
**Out of scope:** new MCP tools/modes; public-edge widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; STREAM-302 rewrite; L5 auto-merge; maturity retrain; COGARCH-3523 as sole focus

---

## 1. Council verdict (one voice)

Agents waste attention on **wrong call graphs** more than on missing tools. Phase 0 live evidence shows:

1. Bare `query_ast_node(path)` returns `ok=true` with a truncated 100-node dump — looks successful, is not a locate.
2. `land` with `budget_tokens < 3600` and `roam` with a **directory** focus hard-fail `-32000` — recoverable only if the agent already knows the floors.
3. For a known symbol, **name → edit** dominates land+comprehend by \(\gtrsim 6\times\) on objective \(J\) (derivation below).

Ship shape (preferred order): honesty fields → schema/docs encoding → CI path harness. **Zero new tools/modes.**

| Lens | Contribution |
|------|----------------|
| Systems Architect | Failure isolation: honesty fields + docs only; allowlist byte-stable; maturity pin untouched. |
| Senior Developer | Bare index dump is a 3am footgun (`ok=true` + truncated nodes). |
| Applied Mathematician | Formalize \(\min_\pi \mathbb{E}[\alpha T+\beta S+\gamma E]\) with measured playbook DAG (not online MDP). |
| Cognitive Neuroscientist | Working-memory limit ⇒ max concurrent worlds/hubs small; prefer payloads that fit attention. |
| AI/ML Specialist | Credit assignment: which step reduced uncertainty (name match vs land atlas). |
| Algorithmic Master | Playbook enumeration \(O(|J|\cdot|A|)\); land cannot replace name lookup for edit. |
| Out-of-the-Box | Constraint-as-feature: land floor and file-only focus are *features* once advertised. |
| Master Roadmapper | Phase 0 evidence → honesty+docs+harness → residual LIVE-0004..0010 / 3523. |
| Ultra-Realistic Creative | Illustrative: agent editing `allowlist.rs::from_names` with bare index vs name→edit. |
| QA Architect / Engineer / Specialist | Falsifiable \(J\) targets; flakiness pins; maturity restore `5e29a6ec…`. |

---

## 2. Formal objective

\[
\min_{\pi \in \Pi} \; J(\pi)=\mathbb{E}\big[\alpha\,T(\pi)+\beta\,S(\pi)+\gamma\,E(\pi)\big]
\quad\text{s.t.}\quad
\mathrm{context\_loss}=0,\; \mathrm{honesty}=1
\]

**Chosen weights (Phase 0):** \(\alpha=1\), \(\beta=50\), \(\gamma=200\).

| Symbol | Meaning | Measurement |
|--------|---------|-------------|
| \(T\) | Body `stream_tokens` / `LAND_tokens` (schema prefix amortized per R4) | Live MCP reply fields |
| \(S\) | Tool steps to resolution (including retries) | Call count |
| \(E\) | Hard-error / `-32000` refuse count | MCP errors |
| honesty | Cal on \(H'\); no silent maturity overwrite; fail-closed plasticity | Envelope fields |

**Assumptions:** (1) one retryable hard refuse ≈ 200 body-token opportunity cost; (2) one extra round-trip ≈ 50; (3) `context_loss>0` is infeasible; (4) policy class \(\Pi\) is a **finite playbook DAG**, not an unbounded MDP.

### 2.1 Policy class and complexity

[Algorithmic Master / Applied Mathematician]: Actions are the live tool/mode inventory (\(|A|\approx 17+9\) modes). Jobs are the five Phase 0 canonical jobs. Optimal policy under \(\Pi=\) fixed playbooks is exact enumeration:

\[
\pi^\star(job)=\arg\min_{\pi\in\Pi_{job}} J(\pi)
\]

Complexity: \(O\big(\sum_{job}|\Pi_{job}|\big)=O(1)\) for the shipped suite (constant-size tables). Online shortest-path on a full meta-graph with information gain \(I(a)\) would be \(O(|V|+|E|)\) Dijkstra if costs are deterministic and additive; we **do not** claim online optimality — we claim playbook dominance on measured constants.

**Clamp bound:** For budget \(B\), replies with body size \(>B\) set `clamped=true`. Optimal playbooks use `land` with \(B\ge 3600\), single-file `comprehend`/`edit`, and `probe` with `full_dest_dump=false`, so they do not increase clamp probability vs naive multi-file dumps. `context_loss` stays false on Phase 0 optimal paths (observed).

### 2.2 Credit assignment / attention

[Cognitive Neuroscientist]: Attention is a scarce resource (limited concurrent bindings ≈ working-memory capacity). Prefer smaller payloads: edit neighborhood (~46 tokens) over multi-file comprehend (1490).  
[AI/ML]: Credit assignment — for locate+edit, the **name query** is the uncertainty-reducing step (\(match\_count=1\)); land atlas does not yield `node_id`. Catastrophic-forgetting guard: never mutate maturity while optimizing tool use (\(H'=57319b31\ldots\) stable).

### 2.3 Competing baseline (lower bound sketch)

Let \(\pi_{\mathrm{naive}}=\) land → comprehend(target file) → edit-guess, and \(\pi_{R3}=\) name → edit.

For known symbol on `allowlist.rs` (Phase 0):

\[
J(\pi_{\mathrm{naive}})\ge 1104+101+3\cdot 50=1355,\quad
J(\pi_{R3})\approx 120+2\cdot 50=220
\]

Ratio \(\ge 6.1\). Land cannot identify `node_id`, so it is **not** informationally sufficient for edit when the symbol name is known. Bound is tight under “name known a priori”; collapses toward land+roam when the crate is unknown.

---

## 3. Standard (agent-facing)

### 3.1 Naming

| Convention | Rule |
|------------|------|
| Tool names | Stable snake_case inventory (~17 private-plane); never invent aliases |
| Modes | `pack_context.mode` enum only; no new modes without proof |
| Arg aliases | `path`≡`paths=[path]`; `dest`≡`to`; `quest`≡`context`; `since`/`H(S)` — pick one per call |
| Honesty fields | Prefer structured JSON; document `-32000` cases (land floor, dir focus, blank world_id) |

### 3.2 Calling — optimal playbooks

| Job | Optimal path \(\pi^\star\) | Stop when |
|-----|---------------------------|-----------|
| Locate+edit known symbol | `query_ast_node(path,name)` → `pack_context(edit,hash,node_id)` | `hash_match_count` checked; bytes in hand |
| Explore unknown crate | `land(B≥3600, world_id≠\"\")` → `roam(focus=**file**)` → optional travel/probe | Hub/path identified; do not re-land |
| Heal/SAST known file | `list_heal_queue` / `run_sast_scan(path)` — **skip land** | Scan aggregates returned |
| World navigate | land → roam(file) → travel → probe(k=1) | `full_dest_dump=false`; evolve not re-land |
| Closed-loop status | `list_promote_status` → `run_closed_loop(dry_run=true)` | Status honesty; never apply by default |

**Clamp-narrow:** if `clamped=true`, fewer paths / higher threshold / edit-one-hash — never re-request same payload (R5).  
**Context-loss:** if `context_loss=true`, lower threshold (60→40) until false (R4b).  
**Session:** keep stable `world_id`/`session_id` so schema prefix emits once (R4).

### 3.3 Refuse matrix (honest)

| Call shape | Shape today | Agent action |
|------------|-------------|--------------|
| `land` \(B<3600\) | `-32000` | Retry with \(B\ge 3600\) |
| `roam` directory focus | `-32000` | Pass a source **file** path |
| `world_id=""` | `-32000` | Non-empty id |
| Bare `query_ast_node` | `ok=true` + **`selector_absent=true`** (shipped) | Narrow with `name`/`hash`/`node_id` |
| Empty `name` | `ok=false` | Do not use empty selector |
| Absent promote status | structured honesty | Treat `status_present=false` |

---

## 4. Shipped items

| ID | What | Metric target |
|----|------|---------------|
| TOOLSTD-0001 | ADR + evidence + playbook standard | Suite mean \(J\) reduction ≥20% vs naive on 5 jobs |
| TOOLSTD-0002 | `selector_absent` + `recommended_path` on bare query | Field present unit+live |
| TOOLSTD-0003 | MCP schema/docs: land floor, file focus, R3 path, stable session | Schema unit asserts; world-nav \(E=0\) when followed |
| TOOLSTD-0004 | `agent_tool_paths` harness | \(J_{opt}<J_{naive}\) for each job under LOAD=0 |

**Not shipped:** 3523 multi-host; LIVE-0007..0010.  
**LIVE-0004:** structured refuse **live_proven_post_redeploy** (PR #233 → tip `55e5c34…`).  
**LIVE-0005:** empty-name / miss honesty **live_proven_post_redeploy** (PR #235 → tip `bc9c106…`; see `LIVE-0005-query-ast-empty-name-evidence.json`).

---

## 5. Roadmap

### Phase 0 — Baseline (done)

Live path matrix + envelope reconfirm + opportunity list. Gate: evidence JSON committed.

### Phase 1 — Honesty + docs-as-schema (shipped)

selector_absent; MCP description encoding; allowlist edge test.  
**Acceptance:** unit green; `mcp_tools_new=0`; maturity sha256 unchanged.  
**Tests:** unit (platform/mcp/allowlist); live MCP after redeploy for selector field.

### Phase 2 — Path harness (shipped)

`agent_tool_paths` scores playbooks with Phase 0 constants.  
**Claim:** \(\forall\) jobs in suite, \(J(\pi^\star)<J(\pi_{\mathrm{naive}})\).  
**Gate:** cargo test asserts; flakiness=0 under LOAD=0.

### Phase 3 — Residual (backlog)

LIVE-0004 structured refuse; 3523 charter; USDT/bpftime env; closed-loop CI discovery; rust surgery codegen.

### Final Phase — Falsifiable end-state

**Proven achieved iff** on the fixed 5-job suite: (a) mean \(J(\pi^\star)/J(\pi_{\mathrm{naive}})\le 0.80\); (b) `context_loss=0` on optimal paths; (c) Cal on \(H'\); (d) edge byte-stable.  
**Proven not achieved if** any optimal playbook increases clamp rate or `context_loss`, or maturity hash changes without unlock.

---

## 6. Stress-test (where this fails)

1. **Unknown symbol name:** R3 name→edit fails; land+comprehend (or roam) correctly wins — the harness encodes this via the explore job, not locate.
2. **Single-file one-shot under ~8KB:** R1b carve-out says raw read can beat pack — standard must not forbid it.
3. **Simpler fixed playbook:** For closed-loop status, the two-step list→dry_run already is optimal; a learned MDP would waste compute.
4. **Scale:** Playbook tables do not auto-adapt to new tools; adding a tool requires updating \(\Pi\) deliberately (feature, not bug).

---

## 7. QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | selector_absent; mcp COGARCH-3525 strings; edge allowlist; agent_tool_paths \(J\) |
| Integration | none required for this PoC |
| Live MCP | envelopes; name→edit; land→roam→travel→probe; post-redeploy selector_absent |
| Regression | 3508–3524 honesty; maturity restore `5e29a6ec…` |
| Flakiness | LOAD/PLASTICITY/… pins stay fail-closed defaults |

---

## 8. Decision

**Accept COGARCH-3525** as the agent tool-use standard ticket: ship honesty + docs + harness; leave structured refuse and 3523/LIVE residual explicit; do not widen edge or retrain maturity.
