# WORLD-3301 | Architecture ADR — Living World Field + KPI Contracts

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted  
**Epic:** WORLD-3300  
**Priority:** 135  
**Depends on:** CTXPACK-1801..1804, CTXPACK-2002, CLOUD-1601  
**MCP evidence (this ticket):** private-plane `pack_context` (comprehend + edit) and
`query_ast_node` against daemon/stream sources — see §10.

---

## 1. Intent

Freeze the Living World Field architecture for evolving `pack_context` **before
any daemon rewrite**. Encode optimized KPI contracts from real-repo measurement
and the ultimate epoch map (E0–E∞). WORLD-3302+ may implement; this ADR must not
be re-litigated for mode set, \(W_t\), C1–C8, KPI floors, API sketch, edge
policy, or epoch gating.

## 2. Current substrate (as of WORLD-3301)

Inspected via Symbotree private MCP (not autonomy-edge):

| Locus | Fact frozen for 3302 design |
|-------|-----------------------------|
| `platform::pack_context` (`node_id` 7095) | Dispatches **only** `comprehend` \| `edit`; unknown mode → `PlatformError` |
| `platform::pack_context_comprehend` (3886) | Thresholded stream via `serialize_ranked_cached`; schema prefix via `claim_schema_prefix` |
| `platform::apply_response_budget_clamp` (7516) | Dispatch-point clamp; oversized replies set `clamped: true` |
| `platform::PackContextRequest` | Today: `paths`/`path`, `hash`, `node_id`, `content_hash`, `mode`, `threshold`, `depth`, `budget_tokens`, `session_id`, `cache` |
| `allowlist::autonomy` (522) | Builds from `AUTONOMY_READONLY_TOOLS` — **includes** `pack_context` |
| `allowlist::autonomy_edge` (563) | Builds from `AUTONOMY_EDGE_TOOLS` — **excludes** `pack_context` (C6 / R7) |
| `mcp::mcp_tools` (242) | Catalog + schema currently document comprehend/edit only |
| `session_accounting` | 12-turn envelope, schema-prefix once, break-even / reduction metrics |
| `symbotree-stream` `rank_symbol_stream` / `serialize_ranked_cached` | PageRank threshold + STREAM serialize path LAND/TRAVEL will reuse |

**Implication:** Living World modes are **additive** on this one tool and allowlist
surface — never a second MCP tool, never an edge allowlist widen.

---

## 3. Decisions

### D1 — One tool, new modes (not a new tool)

Extend `pack_context` argument surface (C1):

```text
mode ∈ {comprehend, edit, land, roam, travel, probe, quest, evolve}
```

| Mode | Role | Ticket |
|------|------|--------|
| `comprehend` | Thresholded symbol stream (STREAM-301..304) — **keep** | shipped |
| `edit` | Verbatim one \(H_{\mathrm{node}}\) + `node_id` — **keep** | shipped |
| `land` | Budgeted continent atlas + hubs under \(B\) | WORLD-3302 |
| `roam` | Attention refill / horizon patch; no schema re-prefix | WORLD-3302 |
| `travel` | Hierarchical least-cost path on Cargo/ASG meta-graph | WORLD-3303 |
| `probe` | Corridor / cone inspection around a path | WORLD-3303 |
| `quest` | Quest-weighted σ tint (uses ontology) | WORLD-3304 |
| `evolve` | Diff patches + Merkle \(H(S)\) ratchet | WORLD-3305 |

`comprehend`/`edit` remain backward compatible. **No** `pack_repo_context`.
Clinic orchestration uses existing mutators (`list_heal_queue`,
`ingest_heal_queue`, `run_closed_loop`, …) — never a new pack mode that mutates
source (C7).

### D2 — World state \(W_t\)

\[
W_t=\bigl(G_t,\mathcal{A}_t,\kappa,\Phi,\alpha,\sigma,\pi,u,S_t,H(S_t),\mathcal{K}_t\bigr)
\]

| Symbol | Meaning |
|--------|---------|
| \(G_t\) | Repo / Cargo+ASG meta-graph at time \(t\) |
| \(\mathcal{A}_t\) | Atlas (continents, hubs, L0–L1 summaries) |
| \(\kappa,\Phi,\alpha\) | Ontology kinds / properties / affordances |
| \(\sigma\) | Contextual good/bad score \(\sigma(v\|C)\) |
| \(\pi\) | Travel / roam policy (fast / safe / hunt, …) |
| \(u\) | Agent utility / quest weights |
| \(S_t\) | Active horizon (retained loci under budget) |
| \(H(S_t)\) | Merkle / structural digest of horizon |
| \(\mathcal{K}_t\) | KPI / honesty ledger for the world session |

**Horizon constraint (physics):**

\[
\sum_{v\in S} c_v \le B
\]

Default \(B = 8000\) `approx_cl100k` (daemon response budget). Eviction by value
density **beats** silent clamp (C2). Prefer `clamped: false` on happy paths;
when over budget, drop lowest-value horizon members rather than amputate mid-stream.

### D3 — Constraints C1–C8 (non-negotiable)

| ID | Law |
|----|-----|
| **C1** | One MCP tool — extend `pack_context`, never mint `pack_repo_context` |
| **C2** | Every reply \(\le B\) (default 8000); eviction by value density ≻ clamp |
| **C3** | Addressability: \((H_{\mathrm{node}}, node\_id)\) on every actionable locus |
| **C4** | Honesty: `context_loss`, coverage, \(\sigma\) axes, `clamped` explicit |
| **C5** | Diff fuel: CACHE changed subtree roots only for `evolve` |
| **C6** | `pack_context` local / `autonomy` only; **off** public `autonomy-edge` |
| **C7** | Clinic never force-pushes `main`; SMT + blast-radius admit |
| **C8** | Prefer co-located daemon; remote stitch needs CLOUD-1607 (E4) |

### D4 — KPI contracts (DoD floors) with real citations

Baselines measured on:

- **CTXPACK-2002** (`docs/project-files/08-ctxpack/CTXPACK-2002-real-repo-report.json`):
  270 files, `source_tokens=715115`, `stream_tokens=25438`,
  `response_budget_tokens=8000`, `clamped_count=0`, `context_loss_count=0`
- **CTXPACK-1802** (`docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json`):
  12-turn envelope, `session_reduction_ratio≈0.4931`, `break_even_turn=4`,
  `schema_prefix_tokens=1941`, `clamped_replies=0`, `context_loss=false`

| KPI | Floor (DoD) | Citation / derivation |
|-----|------------:|------------------------|
| **RepoFitRatio** = stream/\(B\) | Report; Travel **mandatory** if \(>1\) | \(25438/8000\approx\mathbf{3.180}\) (2002) |
| **LAND\*/B** | \(\le 0.35\) | ≤ ~2800 tok atlas; hubs \(K^\star\) under φ (WORLD-3300 §3) |
| **hub_stream_cov** @ LAND\* | \(\ge 0.45\) | Real opt ≈ 0.50 @ \(K=31\) |
| Mean **Travel\*** tokens | \(\le 120\) | Real ≈ 75–79 on Cargo meta-graph |
| Mean \(\eta\) (dump/travel) | \(\ge 10\) | Real ≈ 24× vs dumping dest continent stream |
| Session reduction vs raw (12-turn) | \(\ge 0.55\) (**≥55%**) | Beat 1802 baseline **0.4931** |
| Break-even turn | \(\le 3\) | Beat 1802 **BE=4** |
| `clamped_count` / `context_loss` on 2002 corpus | **0** | Hold 2002 zeros; eviction ≻ clamp |

Fractional knapsack / PPR / pyramid \(\alpha^\star=0.5623\) (\(L=4,\theta=0.1\))
are implementation guidance for 3302 — freeze measured values in evidence JSON
at ratchet time (3305), not here as daemon code.

### D5 — `pack_context` API sketch (additive)

Keep existing fields. WORLD modes add optional world-session args (names are
normative for 3302 schema work):

```text
pack_context({
  // Existing (CTXPACK-1801..1804) — must keep working
  mode: "comprehend" | "edit" | "land" | "roam" | "travel" | "probe" | "quest" | "evolve",
  paths? | path?,
  hash?, node_id?, content_hash?, depth?,     // edit
  threshold?, session_id?, cache?, budget_tokens?,

  // Living World Field (3302+)
  world_id?,          // stable world-session key (may alias/extend session_id)
  since?,             // prior H(S) or turn cursor for diff/roam
  "H(S)"? | h_s?,     // Merkle / horizon digest client last saw
  focus?,             // paths / node refs / quest ids for roam|travel|probe
  policy?,            // travel/roam policy: fast | safe | hunt | …
  // budget_tokens already present — remains the per-call B override
})
```

**Reply honesty (minimum):** `schema_ref` / one-shot `schema_prefix`,
`raw_tokens`, `stream_tokens`, `reduction_ratio`, `context_loss`, `clamped`,
plus mode-specific: `LAND_tokens`, `hub_stream_cov`, coverage, `H(S)`, travel
cost / \(\eta\), \(\sigma\) axes when quest-enabled.

**Schema prefix (R4 / CTXPACK-1804):** still emitted **once** per
world/session via `claim_schema_prefix`; land/roam/travel must not re-bill it.

### D6 — Ultimate epochs E1–E∞ remain product-gated

E0 = this epic (WORLD-3301..3306). Documented in
`WORLD-3300-ultimate-epochs.md`. **This ticket forbids silent execution** of
E1–E∞ and forbids inventing Phase 28+.

| Epoch | Capability | Opens when |
|------:|------------|------------|
| **E0** | World session, land/roam/travel/probe/evolve, KPI ratchet | WORLD-3300 |
| **E1** | Calibrated \(\sigma\) / \(\mathbf{w}(C)\) from outcomes | After 3304 + product ask |
| **E2** | Quotient atlas \(m^\star\!\ge\!3.18\) single-reply | Measured multiplicity + ask |
| **E3** | Multi-agent shared \(H(S)\) / forkable worlds | Multi-client demand + ask |
| **E4** | CLOUD-1607 FS identity for remote plane stitch | ADR + impl + ask |
| **E5** | Clinic auto-Dx→Rx (sandbox; human merge) | After σ calibration + ask |
| **E6** | Fleet / sticky-host shared atlas | After E3+E4 + ask |
| **E∞** | \(\mathrm{Cov}\to 1\) while \(\|S\|_c\le B\) | Continuous product charter |

### D7 — Edge / allowlist (CLOUD-1601 alignment)

- `ToolAllowlist::autonomy()` includes `pack_context` (private plane).
- `ToolAllowlist::autonomy_edge()` does **not** include `pack_context`.
- Tests already pin edge byte-stability
  (`ctxpack_1801_leaves_the_public_edge_tool_list_unchanged`).
- **Hard deny:** `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run;
  widening `AUTONOMY_EDGE_TOOLS`; shipping pack evidence from autonomy-edge.

---

## 4. Agent loop (normative narrative for 3302+)

```text
LAND → ROAM → TRAVEL → PROBE → (optional CLINIC via existing mutators)
     → EVOLVE → maximize evolutionary value ℰ under ∑c_v ≤ B
```

Quest mode biases roam/travel via \(\sigma\); evolve patches horizon from CACHE
\(\Delta\) and ratchets KPIs. Clinic **orchestrates** heal/closed-loop tools; it
does not bypass C7 or invent L5.

---

## 5. Non-goals (this ticket and epic sentinels)

| Non-goal | Notes |
|----------|-------|
| Daemon feature rewrite in WORLD-3301 | Docs/catalog only for production behavior |
| Second MCP tool / gateway | C1 |
| `pack_context` on autonomy-edge | C6 / R7 |
| L5 unattended merge | Remains OVERSEER-gated forever in this charter |
| STREAM-302 PageRank playground reopen | Reuse `rank_symbol_stream`; no math rewrite |
| CLOUD-1607 implementation | Cite only (E4) |
| Heal-path CTXPACK-2400..2600 reopen | Orthogonal; clinic uses existing tools |
| cinf / CIOPS reopen | Out of scope |
| Implementing land/roam/travel/probe/quest/evolve | 3302..3305 |
| Inventing Phase 28+ or executing E1–E∞ | Product ask required |

---

## 6. Implementation handoff (so 3302 does not re-argue)

1. **Extend** `pack_context` match arms beyond comprehend/edit; keep error for
   unknown modes.
2. **World session** store: atlas \(\mathcal{A}\), horizon \(S\), \(H(S)\),
   keyed by `world_id` / session; reuse `pack_session_registry` /
   `claim_schema_prefix` discipline.
3. **Budget:** prefer horizon eviction before `apply_response_budget_clamp`
   returns `clamped: true` on land/roam happy paths.
4. **Allowlist:** zero change to `AUTONOMY_EDGE_TOOLS`; world modes inherit
   `pack_context` already on autonomy.
5. **Stream stack:** land/travel summaries call
   `serialize_ranked_cached` / rank entrypoints — do not fork a parallel
   serializer.
6. **KPIs:** evidence JSON under `docs/project-files/14-world/` (or
   `08-ctxpack/` lineage) must cite 2002/1802 floors above.

---

## 7. Acceptance

- [x] ADR committed under `docs/project-files/14-world/`
- [x] Modes, \(W_t\), C1–C8, KPI table with real citations, API sketch, E1–E∞ gate
- [x] Catalog marks WORLD-3301 `implemented`; `next_open(27)` → WORLD-3302
- [x] No production daemon rewrite in this ticket
- [x] MCP-strict evidence: `pack_context` + `query_ast_node` used on cited code

---

## 8. References

- `WORLD-3300-living-world-pack-context.md`
- `WORLD-3300-ultimate-epochs.md`
- `WORLD-3300-agent-prompt-pack.md`
- `CTXPACK-2002-real-repo-report.json` (RepoFitRatio≈3.180; clamp/loss=0)
- `CTXPACK-1802-session-report.json` (session red≈49.31%; BE=4 → floors 55%/≤3)
- `CLOUD-1601-hosted-mcp-adr.md` (edge topology; pack stays private)
- Daemon: `crates/symbotree-daemon/src/{mcp,allowlist,session_accounting,platform}.rs`
- Stream: `crates/symbotree-stream/src/{rank,serialize,lib}.rs`

---

## 9. Status line for epic

**WORLD-3300:** WORLD-3306 **done** — E0 Complete; `next_open(27)` None.
E1–E∞ remain product-gated charter only (do not invent Phase 28+).

---

## 10. MCP inspection ledger (WORLD-3301 DoD evidence)

Private plane `symbotree-private-plane` / autonomy min — **not** public
autonomy-edge.

| Tool | Targets / symbols |
|------|-------------------|
| `pack_context` mode=`comprehend` | `mcp.rs`, `allowlist.rs`, `session_accounting.rs`, `platform.rs` (batch); `rank.rs`, `serialize.rs`, `lib.rs`; `mcp.rs` @ threshold 60 |
| `pack_context` mode=`edit` | `allowlist::autonomy` node_id=522; `autonomy_edge` 563; `platform::pack_context` 7095 |
| `query_ast_node` | `autonomy`, `autonomy_edge`, `AUTONOMY_*_TOOLS`, `pack_context`, `pack_context_comprehend`, `dispatch_tool_inner`, `apply_response_budget_clamp`, `mcp_tools`, `claim_schema_prefix`, `PackContextRequest`, `rank_symbol_stream`, `serialize_ranked_cached` |

Forbidden mutators **not** used: `execute_ast_surgery`, `ingest_heal_queue`,
`run_closed_loop`, probe attach/detach/inject/drain.
