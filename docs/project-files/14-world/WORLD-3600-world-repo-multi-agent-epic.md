# WORLD-3600 | World↔Repo Multi-Agent Field

**Status:** Charter (product ask recorded 2026-08-09); **WORLD-3601 ADR Accepted**; **WORLD-3602 Implemented**; **WORLD-3603 Implemented**; **WORLD-3604 Implemented**; **WORLD-3605 Implemented**; **WORLD-3606 Implemented**; **WORLD-3607 unlock_absent_honesty_shipped_live_proven_post_redeploy**; **WORLD-3608 single_host_proven_gate_pass_live_phase0**  
**Epic id:** WORLD-3600  
**Catalog phase:** 46 (3601–3608 shipped under stated honesty; 3608 live_proven_post_redeploy; multi-host remains unlock-gated residual; L5 forbidden)  
**Parent lineage:** WORLD-3300 Living World (E0 complete) → WORLD-3400 E1 → COGARCH-3500 cognitive PoCs → **this epic completes E3/E4/E6 product path** without inventing a second MCP tool  
**Out of scope by default:** new MCP tool / new `pack_context` mode; public `autonomy-edge` widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; L5 auto-merge to `main`; STREAM-302 rewrite; silent maturity overwrite

---

## 0. Assumptions (explicit)

1. **Goal:** durable world state that tracks a git repo forever under finite attention budget \(B\), with multi-agent coordinated work and bidirectional sync.
2. **“Infinite”** means unbounded *time* / evolve turns under \(\|S\|_c\le B\), not omniscient full-repo LLM dumps (`claim_bound=working_set_coverage_under_B_not_omniscience`).
3. **Mutations** remain surgery/closed-loop sandbox + human merge unless a future L5 ask + OVERSEER unlock exists.
4. **PoCs already on main** (do not re-litigate): land/roam/travel/probe/quest/evolve; merge CRDT (3512); sticky (3513); E∞ Cov (3514); plasticity stack (3515–3522); session FS stitch (3520); tool-use standard (3525). Residual: **COGARCH-3523** true multi-host soak; LIVE-0004 structured refuse; L5.

---

## 1. Council verdict

[Master Roadmapper]: Do **not** open a vague “infinite agents” mega-ticket. Open **one parent epic** that finishes the frozen E3+E4+E6 charter with falsifiable child tickets.

[Systems Architect]: Keep **one** read surface (`pack_context`) + existing mutators. World durability is a **artifact + sync protocol**, not a new tool.

[Algorithmic Master]: World state is a \(B\)-bounded horizon \(S_t\) with Merkle \(H(S_t)\). Full-repo pack is \(\Theta(N)\) tokens — refused. Evolve is \(\Delta\)-fuel only.

[Cognitive Neuroscientist / AI/ML]: Multi-agent without **leases + credit assignment** causes interference (catastrophic forgetting analogue). Partition work; merge with CRDT join; never silent maturity SGD.

---

## 2. North star (falsifiable)

A **World↔Repo Multi-Agent Field** is achieved iff, on a declared corpus + soak:

| # | Invariant | Metric / target | Measure |
|---|-----------|-----------------|---------|
| W1 | Working-set law | \(\|S\|_c\le B\); evolve never full re-land | live MCP + session accounting |
| W2 | Repo bind | every WorldCommit carries `git_sha` | artifact schema |
| W3 | Sync lag | p95 turns from git tip→\(H(S)\) ≤ 1 evolve after push | soak clock |
| W4 | Bidirectional honesty | surgery→branch does not claim `main` write; evolve follows | promote envelopes |
| W5 | Multi-agent isolation | cross-tenant leakage \(=0\); lease violations refuse | unit + live |
| W6 | Coordination gain | \(K\le 4\) disjoint-lease agents: wall-clock ≤ solo/\((0.6K)\) on fixed suite | agentic eval |
| W7 | Brain safety | maturity sha256 unchanged unless audited unlock; Cal pass | pin check |
| W8 | Edge honesty | `mcp_tools_new=0`; pack_context off autonomy-edge | allowlist tests |

**End-state FAIL if:** agents are told to “pack the whole repo”; re-land every turn; maturity drifts; cross-tenant merge; or multi-agent writes without leases corrupt \(H(S)\).

### Formal core

\[
S_{t+1}=\mathrm{Evict}_B\big(S_t\cup\mathrm{Pack}(\Delta^{\mathrm{CACHE}}_t)\big),\quad
H_{t+1}=\mathrm{Merkle}(S_{t+1})
\]

\[
\mathrm{WorldCommit}_t=\{\mathrm{git\_sha}_t,\,H(S_t),\,\mathrm{sticky}?,\,\mathrm{plastic}?,\,\mathrm{leases}[]\}
\]

Complexity (retained from live envelopes): evolve/update \(O(n\log n)\) capped; space \(O(n)\) capped; unbounded history refused; full corpus rescan refused.

---

## 3. Dependency graph (what’s already done vs this epic)

```text
WORLD-3300 E0 (land…evolve)          ✅
WORLD-3400 E1 (Cal σ)                ✅ (promote still gated)
COGARCH-3512 merge CRDT PoC          ✅
COGARCH-3513 sticky single-host PoC  ✅
COGARCH-3514 E∞ Cov PoC              ✅
COGARCH-3515..3522 plasticity        ✅ (fail-closed CI)
COGARCH-3520 session FS stitch PoC   ✅
COGARCH-3525 tool-use standard       ✅
COGARCH-3523 multi-host soak         ❌ charter → WORLD-3607
WorldCommit durable artifact         ✅ WORLD-3602
git↔evolve sync loop                 ✅ WORLD-3603 (Repo→World) + WORLD-3604 (World→Repo)
leases (3605) ✅; orchestrated split (3606) ✅
```

---

## 4. Child epics / tickets (build order)

Preferred ship shapes: honesty/schema → durable artifact → sync → leases → multi-host → orchestration eval. **Zero new MCP tools/modes** unless a ticket proves insufficient (default refuse).

### WORLD-3601 — ADR + gap matrix (ship first)

| | |
|--|--|
| **Builds** | Architecture ADR; inventory PoC vs production gap; KPI table; non-goals |
| **Deps** | none (reads main) |
| **Claim** | Completing E3/E4/E6 needs WorldCommit+leases+sync, not a new pack tool |
| **Metric** | ADR accepted; gap matrix covers W1–W8; `mcp_tools_new=0` stated |
| **Gate** | ADR merged before any daemon code in 3602+ |
| **QA** | doc review; catalog phase 46 tickets present; regression list 3508–3525 |

### WORLD-3602 — Durable `WorldCommit` artifact

| | |
|--|--|
| **Builds** | Persist/load `.symbotree/world/<world_id>/commit.json` (+ optional Merkle object); land can rehydrate from artifact when `git_sha` matches tip (or evolve if behind) |
| **Deps** | 3601; session FS honesty (3520 PathResolver) |
| **Claim** | Reload bit-identity: same bytes ⇒ same \(H(S)\) when repo tip unchanged |
| **Complexity** | persist/load \(O(\|S\|)\); compare git_sha \(O(1)\) |
| **Metric** | reload bit-identical rate **100%** on fixture; wrong `git_sha` triggers evolve not silent use |
| **Gate** | unit + single-agent restart soak |
| **QA** | corrupt JSON refuse; missing file honesty; maturity pin untouched |

### WORLD-3603 — Repo → World sync (git Δ → evolve)

| | |
|--|--|
| **Builds** | Hook/CI/agent step: on new `git_sha`, compute CACHE Δ, call `evolve`, write WorldCommit |
| **Deps** | 3602; WORLD-3305 evolve semantics |
| **Claim** | After sync, retained hubs’ roots match CACHE; `context_loss=0` |
| **Metric** | p95 sync lag ≤ **1 evolve**; evolve patch/\(B\) ≤ **0.05** (3305 bound) |
| **Gate** | real-repo fixture CI green |
| **QA** | empty Δ no-op; huge Δ under Evict_B (no clamp-as-success); flakiness LOAD=0 |

### WORLD-3604 — World → Repo sync (mutations honest)

| | |
|--|--|
| **Builds** | Lease-scoped surgery/closed-loop → sandbox branch/PR; after merge to tracking branch, 3603 evolve; **never** force-push `main` |
| **Deps** | 3602; AUTONOMY-1506 closed-loop; COGARCH-3525 paths |
| **Claim** | `main_untouched=true` unless human merge; WorldCommit advances only after git identity advances |
| **Metric** | false_promote_to_main **= 0**; promote envelopes honest |
| **Gate** | closed-loop demo + WorldCommit ratchet integration test |
| **QA** | dry_run default; apply path rollback; LIVE-0009 CiDisc honesty **live_proven_post_redeploy** (PR #252 → tip `99a89f6…`) |

### WORLD-3605 — Agent leases (same-host multi-agent)

| | |
|--|--|
| **Builds** | Lease table on continents/hubs/files; write refuse outside lease; read may be wider; `merge` for horizon ⊔ (extends 3512) |
| **Deps** | 3602; COGARCH-3512 |
| **Claim** | Disjoint leases ⇒ write-conflict rate → 0; overlap ⇒ CRDT converges; cross-tenant refuse |
| **Complexity** | lease check \(O(1)\) expected; merge \(O(|S_a|+|S_b|)\) / plastic \(O(d)\) |
| **Metric** | 2 agents × 50 tasks: lease-violation refuses **100%**; cross-tenant leakage **0** |
| **Gate** | local multi-client unit/integration green |
| **QA** | expired lease; steal attempt; empty lease set |

### WORLD-3606 — Coordinated task split (orchestrator)

| | |
|--|--|
| **Builds** | Planner assigns leases from quest/σ / continent scores; agents follow COGARCH-3525 playbooks; aggregate \(J\) and wall-clock |
| **Deps** | 3605; COGARCH-3525 harness |
| **Claim** | For disjoint work, wall-clock scales ≈ \(1/K\) until contention; with \(\alpha,\beta,\gamma\) from 3525, mean \(J\) not worse than solo on own lease |
| **Metric** | \(K\in\{2,4\}\): speedup ≥ **0.6K**; suite mean \(J\) reduction vs naive land-everything ≥ **20%** |
| **Gate** | agentic eval harness green under LOAD=0 |
| **QA** | straggler agent; overlapping lease assignment refuse |

### WORLD-3607 — Multi-host soak (absorbs COGARCH-3523)

| | |
|--|--|
| **Builds** | Two-host WorldCommit + sticky + plastic/FS stitch bit-identity under explicit unlock |
| **Deps** | 3602–3605; COGARCH-3520 PoC; **human_unlock_3523_multi_host_soak** (or successor unlock) |
| **Claim** | Same-tenant peers: `sync_bit_identical` (or documented LWW) under stated transport |
| **Metric** | two-host proof JSON; `e4_fs_stitch` honesty; maturity unchanged |
| **Gate** | unlock + live two-host evidence — **do not fake** |
| **QA** | peer absent refuse; cross-tenant refuse; redeploy lag flakiness controls |

### WORLD-3608 — Fleet KPI gate + Proof-of-Arrival slice

| | |
|--|--|
| **Builds** | Aggregate W1–W8 gate; update living-brain / ultimate-epochs; catalog close criteria |
| **Deps** | 3603–3606 required; 3607 optional if unlock absent (then fleet marked *single-host proven*) |
| **Claim** | Shared-world field is “arrived” only if gate_pass on non-fixture soak |
| **Metric** | gate_pass true/false with evidence JSON; promote_ready still false for L5 |
| **Gate** | explicit product review of gate JSON |
| **QA** | fixture-only lift cannot set gate_pass (3405 lesson) |

---

## 5. Parallel hygiene (not blockers, track explicitly)

| ID | Note |
|----|------|
| LIVE-0004 | Structured refuse channel for land floor / dir focus — **live_proven_post_redeploy** (PR #233 → tip `55e5c34…`) |
| LIVE-0005 | Empty-name / miss honesty for `query_ast_node` — **live_proven_post_redeploy** (PR #235 → tip `bc9c106…`) |
| LIVE-0011 | Residual agent-error `-32000` → structured refuse — **live_proven_post_redeploy** (PR #238 → tip `7798854…`) |
| LIVE-0010 | Rust surgery codegen honesty (`language_unsupported_codegen`) — **live_proven_post_redeploy** (PR #242 → tip `535f1f2…`) |
| LIVE-0007 | bpftime allowlisted debug-binary fixture **live_proven_post_redeploy** (PR #246 → tip `e37bd9f…`) |
| LIVE-0008 | USDT allowlisted JIT fixture **live_proven_post_redeploy** (PR #244 → tip `41155c4…`) |
| LIVE-0012 | Path-only index re-rank — **live_proven_post_redeploy** (PR #240 → tip `474181a…`) |
| L5 auto-merge | Forbidden in this epic |

---

## 6. Phased delivery (roadmap)

### Phase 0 — Charter freeze
**Build:** this doc + catalog phase 46 stubs + ultimate-epochs pointer.  
**Claim:** product ask opens E3/E4/E6 completion without new tool.  
**Metric:** docs merged; tickets pending.  
**Gate:** WORLD-3601 ADR start allowed.

### Phase 1 — WorldCommit PoC (3601→3602)
Single-agent restart survival.  
**Gate:** bit-identical reload.

### Phase 2 — Sync loop (3603→3604)
git tip and \(H(S)\) ratchet together.  
**Gate:** sync lag + main_untouched.

### Phase 3 — Same-host multi-agent (3605→3606)
Leases + orchestrated split.  
**Gate:** speedup + leakage=0.

### Phase 4 — Multi-host (3607) [unlock-gated]
**Gate:** two-host evidence or explicit deferral in 3608.

### Phase 5 — Fleet gate (3608)
**Gate:** W1–W8 evidence JSON reviewed.

### Final phase — End-state proof
**Achieved iff:** WorldCommit↔git_sha sync + leased multi-agent merge + (optional multi-host) under \(B\), Cal maturity stable, edge byte-stable, no L5.  
**Not achieved if:** whole-repo pack API ships; omniscience claimed; maturity silent mutate; cross-tenant merge; or agents without leases share write access to the same hubs.

---

## 7. Illustrative scenario (flagged)

*Illustrative, not a live soak claim:* Repo tip `abc123`. WorldCommit stores `{git_sha:abc123, H(S):…, leases:[daemon→agent-A, decoder→agent-B]}`. Agent A edits `allowlist.rs` via name→edit→surgery dry_run→PR. Agent B heals decoder SAST. On merge of A’s PR, CI runs evolve; both agents `merge` horizons; sticky host keeps atlas; maturity pin unchanged.

---

## 8. Stress-test

1. **Whole-repo comprehend** still loses to land+roam+evolve for monorepos — keep refusing omniscience.
2. **Many agents, one lease pool** → CRDT thrash; a single agent with 3525 playbooks can beat a chaotic swarm.
3. **World as second git of source bytes** duplicates truth; WorldCommit must index git, not fork the tree.
4. **Plasticity “brain adjusts”** without Cal/clip → catastrophic forgetting; keep fail-closed CI defaults.

---

## 9. Opening rule

This epic may proceed because **product explicitly asked** (2026-08-09) to plan/achieve world↔repo multi-agent sync. Child tickets stay **pending** until implemented. Do not widen edge. Do not open L5 from this charter.

**Next concrete ticket:** HEAL-refuse-clamp-passthrough — **shipped_local_awaiting_redeploy** (LIVE-AUDIT-20260810b; structured `ok=false`+`refuse_code` passthrough so land \(B=20\) keeps `land_budget_floor` instead of PackAvoid rewrite). HEAL-sast-first-parse-delta — **live_proven_post_redeploy** (PR #258 → tip `25150dd`; cold_cache/content_change honesty live on `run_sast_scan`). OPT-platform-pack-clamp — **live_proven_post_redeploy** (forced `budget_tokens=20` recovery_hint on tip `5b0833c`; residual=false; reconfirm via comprehend, not land). OPT-ringbuf-drain-observe — **live_proven_post_redeploy** (PR #256 → tip `6ad3c8f`; live empty drain stamps `drain_latency_p95_ns` + claim_bound; `mcp_tools_new=0`; residual=false). OPT-pagerank-dense — **green_document_not_ship** (live STREAM-304 batch \(\bar{r}=0.9708\ge 0.75\), context_loss=0). LIVE-0009 closed-loop CI discovery honesty — **live_proven_post_redeploy** (PR #252 → tip `99a89f6…`); LIVE-0014 tip-lag honesty on land/WorldCommit — **live_proven_post_redeploy** (PR #250 → tip `ab481b2…`); LIVE-0013 corpus sweep + `probe_sources_absent` **live_proven_post_redeploy** (PR #248 → tip `e3b953e…`); LIVE-0007 **live_proven_post_redeploy** (PR #246 → tip `e37bd9f…`); LIVE-0008 **live_proven_post_redeploy** (PR #244 → tip `41155c4…`); LIVE-0010 **live_proven_post_redeploy** (PR #242 → tip `535f1f2…`); LIVE-0012 **live_proven_post_redeploy** (PR #240 → tip `474181a…`); multi-host remains unlock-gated (COGARCH-3523 / WORLD-3607 unlock). L5 forbidden. LIVE-0004 structured refuse **live_proven_post_redeploy**. LIVE-0005 empty-name honesty **live_proven_post_redeploy** (PR #235 → tip `bc9c106…`). LIVE-0011 residual `-32000` structured refuse **live_proven_post_redeploy** (PR #238 → tip `7798854…`). Ranked residual after LIVE-AUDIT-20260810b: IMPROVE-lib-rs-path-only-density / ENH-homeostasis-tau / EVOLVE-codegen-rust-template (prefer refuse) / OPT-agent-tool-paths / unlock-gated multi-host.
