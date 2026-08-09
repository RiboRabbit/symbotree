# WORLD-3601 | Architecture ADR — World↔Repo Multi-Agent Field

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted (design freeze; **no daemon WorldCommit persistence in this ticket**)  
**Epic:** WORLD-3600 / Phase 46  
**Priority:** 180  
**Depends on:** WORLD-3600 charter (merged); WORLD-3301 C1–C8; WORLD-3305 evolve; COGARCH-3512 merge; COGARCH-3513 sticky; COGARCH-3514 E∞; COGARCH-3515–3522 plasticity stack (fail-closed); COGARCH-3520 session FS; COGARCH-3525 tool-use standard  
**Out of scope here:** WORLD-3602+ implementation; new MCP tool / new `pack_context` mode; `autonomy-edge` widen; L5 auto-merge; silent maturity overwrite; fake multi-host proof; cross-tenant merge  

**Evidence:** [`WORLD-3601-world-repo-multi-agent-evidence.json`](./WORLD-3601-world-repo-multi-agent-evidence.json)

---

## 0. Assumptions (explicit)

1. **[Master Roadmapper]:** This ticket freezes architecture only. Persistence, sync loops, leases, orchestrator, and multi-host soak are **3602–3608**.
2. **[Systems Architect]:** One read surface remains `pack_context`. World durability is an **artifact + protocol**, not a second tool.
3. **[Algorithmic Master]:** “Infinite world” means unbounded *time* under \(\|S\|_c\le B\), never \(\Theta(N)\) full-repo omniscience.
4. **[Cognitive Neuroscientist]:** Multi-agent write contention without leases is interference (catastrophic-forgetting analogue on shared \(H(S)\)). Partition with leases; join with CRDT; never silent maturity SGD.
5. **[Senior Developer]:** Live private-plane under default pins is the honesty baseline for this ADR (Phase 0 evidence).
6. **Product ask** (2026-08-09) already opened WORLD-3600; this ADR is the gate before daemon code in 3602+.

---

## 1. Intent

Freeze the **World↔Repo Multi-Agent Field** so WORLD-3602+ implement without re-litigating:

| Freeze surface | Normative content |
|----------------|-------------------|
| **WorldCommit** schema | \(\{\mathrm{git\_sha},\,H(S),\,\mathrm{sticky}?,\,\mathrm{plastic}?,\,\mathrm{leases}[]\}\) |
| **Finite-\(B\) evolve law** | \(\Delta\)-fuel only; never full re-land; never full-repo pack |
| **Repo↔World sync** | git tip advances ⇒ evolve; surgery ⇒ sandbox/PR ⇒ human merge ⇒ evolve |
| **Lease + CRDT** | same-tenant only; cross-tenant refuse; write refuse outside lease |
| **KPI table W1–W8** | measurable targets + methods |
| **Implementation order** | 3602→3603/3604→3605→3606→3607(unlock)→3608 |

---

## 2. Phase 0 live baseline (gate)

Measured 2026-08-09 on private-plane `pack_context` under default CI pins
(`LOAD=0` / plasticity fail-closed). Full matrix in evidence JSON.

| Check | Observed | Pass? |
|-------|----------|:-----:|
| Maturity `content_hash` | `57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740` | ✓ |
| Maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` | ✓ |
| `weight_source` / Cal | `calibrated:57319b31…` / `cal_gate.passed=true` | ✓ |
| `mcp_tools_new` | `0`; inventory 17 tools | ✓ |
| `claim_bound` (E∞) | `working_set_coverage_under_B_not_omniscience` | ✓ |
| `fs_identity` | `session` | ✓ |
| Sticky `e4_fs_stitch` | `absent_single_host_poc` | ✓ |
| land → roam(file) → evolve | `LAND_tokens=1104`, `clamped=false`, `context_loss=false`; roam schema once; evolve `never_reland=true`, empty-Δ idempotent | ✓ |
| Plasticity / sync / CRDT / durable | fail-closed (`plasticity_disabled`); `promote_ready=false` | ✓ |
| Promote status | absent; envelope `main_untouched=true` | ✓ |

**Gate:** Phase 0 evidence committed **before** this ADR is marked Accepted — satisfied by co-landing evidence JSON in the same PR.

---

## 3. Current substrate (PoC vs production)

**[Systems Architect / QA Architect]:** What exists on `main` vs what WORLD-3600 still needs:

| Component | Live status | Production gap |
|-----------|-------------|----------------|
| land/roam/travel/probe/quest/evolve | E0 shipped; honest envelopes | — |
| In-memory `WorldState` registry (`world.rs`) | Session-scoped horizon + \(H(S)\) | No durable WorldCommit; lost on restart |
| `mode=merge` (3512) | Same-tenant G-Set×LWW; cross-tenant refuse | No durable lease table; no write-path enforcement |
| Sticky (3513) | Single-host PoC; `lease_gen` on pin | Multi-host sticky needs E4 soak (3607) |
| E∞ Cov (3514) | Working-set soak under \(B\) | Continues under sync; not omniscience |
| Plasticity 3515–3522 | Honesty + fail-closed CI defaults | Never CI-default enable; never maturity overwrite |
| Session FS (3520) | `fs_identity=session`; PathResolver PoC | Two-host bit-identity = 3607 unlock |
| Closed-loop / promote (1506) | Sandbox; `main_untouched` | World→Repo lease-scoped path = 3604 |
| Tool-use standard (3525) | Playbooks + \(J\) harness | Orchestrator assignment = 3606 |
| **WorldCommit store** | **Absent** (no `.symbotree/world/`) | **3602** |
| **git↔evolve sync** | Manual agent evolve only | **3603** |
| **Agent leases (write isolation)** | Sticky `lease_gen` only | **3605** |
| **Multi-agent orchestrator** | None | **3606** |
| **Multi-host soak** | Not proven | **3607 / COGARCH-3523** |

---

## 4. Decisions

### D1 — WorldCommit schema (normative)

**[Systems Architect]:** Persist one commit object per `world_id`:

```text
.symbotree/world/<world_id>/commit.json
```

```json
{
  "schema": "symbotree-world-commit-v1",
  "world_id": "<stable-id>",
  "git_sha": "<40-hex tip of tracking branch>",
  "H(S)": "<64-hex Merkle of horizon>",
  "retained_tokens": 0,
  "sticky": {
    "host_id": "local",
    "e4_fs_stitch": "absent_single_host_poc|session_fs_rpc_proven|…",
    "affinity_key": "<optional>",
    "lease_gen": 1
  },
  "plastic": {
    "durable_content_hash": null,
    "sync_mode": "inactive",
    "promote_ready": false
  },
  "leases": [
    {
      "agent_id": "agent-A",
      "scope": "continent|hub|file",
      "target": "symbotree-daemon",
      "mode": "write|read",
      "expires_at": null,
      "gen": 1
    }
  ],
  "claim_bound": "working_set_coverage_under_B_not_omniscience",
  "written_at": "<ISO-8601>"
}
```

**Laws:**

1. `git_sha` is the **repo truth anchor**. WorldCommit indexes git; it does not fork source bytes.
2. Reload is legal iff `git_sha` matches current tip **and** artifact parses; else evolve (never silent stale use).
3. Bit-identity claim (3602): same bytes ⇒ same \(H(S)\) when tip unchanged.
4. Optional sticky/plastic blocks are honesty mirrors of live envelopes — not a second plasticity channel.

**Complexity (3602):** persist/load \(O(|S|)\); `git_sha` compare \(O(1)\).

### D2 — Finite-\(B\) evolve law (never omniscience)

**[Algorithmic Master / Applied Mathematician]:**

\[
S_{t+1}=\mathrm{Evict}_B\bigl(S_t\cup\mathrm{Pack}(\Delta^{\mathrm{CACHE}}_t)\bigr),\qquad
H_{t+1}=\mathrm{Merkle}(S_{t+1})
\]

| Forbidden | Why |
|-----------|-----|
| Full-repo `comprehend` as “world sync” | \(\Theta(N)\) tokens; breaks W1 |
| Re-land every turn | Schema-tax + atlas churn; evolve is \(\Delta\)-only |
| Unbounded history of \(S_t\) | Exponential space refused (live `e_infinity.complexity`) |
| Claiming \(\mathrm{Cov}=1\) over all hubs under small \(B\) | Contradicts `claim_bound` |

**Live proof sketch:** Phase 0 evolve with empty \(\Delta\) kept \(H(S)\) identical, `never_reland=true`, `patch_over_B=0`, `clamped=false`. Update complexity remains \(O(n\log n)\) capped / space \(O(n)\) capped (envelope).

**Optimality:** For repo tip advance of size \(d\) changed roots, evolve is \(O(d\log n + n\log n)\) vs re-land \(\Omega(\text{atlas})\). Prefer evolve when \(d \ll\) land mass (3305 bound: patch/\(B\le 0.05\)).

### D3 — Repo → World sync (3603)

**[Senior Developer]:**

```text
on new git_sha (hook / CI / agent step):
  1. load WorldCommit (or cold land if absent)
  2. if commit.git_sha == tip: no-op
  3. else: evolve(since=H(S)) → write WorldCommit{git_sha=tip, H(S)=…}
```

**Metric (W3):** p95 turns from git tip → updated \(H(S)\) ≤ **1 evolve** after push; measure via soak clock + WorldCommit timestamps.  
**QA:** empty \(\Delta\) no-op; huge \(\Delta\) under Evict\(_B\) (clamp ≠ success); `LOAD=0` flakiness pin.

### D4 — World → Repo sync (3604)

**[Systems Architect / QA Specialist]:**

```text
lease-scoped surgery / closed-loop → sandbox branch/PR
  → human merge to tracking branch
  → 3603 evolve advances WorldCommit
  → NEVER force-push main / L5 auto-merge
```

**Invariant (W4):** `main_untouched=true` unless human merge; WorldCommit advances only after git identity advances.  
**Metric:** `false_promote_to_main = 0` (promote envelopes + CI).

### D5 — Leases + multi-agent isolation (3605)

**[Cognitive Neuroscientist / Algorithmic Master]:**

Mechanism borrowed: **working-memory capacity limits** + **synaptic interference** → engineering property = **exclusive write leases** on continents/hubs/files, with wider read allowed.

\[
\mathrm{Write}(a,\,\ell) \;\text{admitted}\iff \exists L\in\mathrm{leases}:\;
L.\mathrm{agent}=a \land \ell\in\mathrm{scope}(L) \land L.\mathrm{mode}=\mathrm{write}
\]

| Case | Rule |
|------|------|
| Disjoint leases | Write-conflict rate → 0 |
| Overlapping write | Refuse **or** (horizon-only) CRDT \(\sqcup\) per 3512 — **never** silent last-writer on maturity |
| Cross-tenant | Refuse; leakage \(=0\) (3507/3512 law) |
| Expired / steal | Refuse; bump `gen` |

**Complexity:** lease check \(O(1)\) expected (hash map); merge \(O(|S_a|+|S_b|)\); plastic CRDT \(O(d)\) when pin enabled (not CI default).

**Metric (W5):** 2 agents × 50 tasks: lease-violation refuses **100%**; cross-tenant leakage **0**.

### D6 — Orchestrator (3606)

**[AI/ML Specialist / Master Roadmapper]:** Planner assigns leases from quest/\(\sigma\) / continent scores; agents follow COGARCH-3525 playbooks optimizing

\[
J=\alpha T+\beta S+\gamma E
\quad(\alpha{=}1,\;\beta{=}50,\;\gamma{=}200)
\]

**Metric (W6):** \(K\in\{2,4\}\) disjoint-lease agents: wall-clock ≤ solo/\((0.6K)\); mean \(J\) not worse than solo on own lease; suite mean \(J\) reduction vs naive land-everything ≥ **20%**.

### D7 — Multi-host (3607) unlock-gated

**[Systems Architect]:** Absorbs COGARCH-3523. Requires `human_unlock_3523_multi_host_soak` (or successor) + two-host evidence. Do **not** claim multi-host from single-host sticky PoC (`e4_fs_stitch=absent_single_host_poc` today).

### D8 — One tool / edge / brain safety (non-negotiable)

Retains WORLD-3301 C1–C8 and COGARCH stack:

| Law | Target (W7/W8) |
|-----|----------------|
| No new MCP tool/mode for this epic (default) | `mcp_tools_new=0` |
| `pack_context` off `autonomy-edge` | allowlist tests |
| Maturity pin unchanged unless audited unlock | sha256 `5e29a6ec…` |
| Plasticity/sync/RPC/session/CRDT/retrain pins **not** CI defaults | fail-closed envelopes |
| L5 auto-merge forbidden | `promote_ready=false` for L5 |

---

## 5. KPI table W1–W8 (frozen)

| # | Invariant | Metric / target | Measure |
|---|-----------|-----------------|---------|
| **W1** | Working-set law | \(\|S\|_c\le B\); evolve never full re-land | live MCP + session accounting; `never_reland`; `clamped`/`context_loss` |
| **W2** | Repo bind | every WorldCommit carries `git_sha` | artifact schema unit + load path |
| **W3** | Sync lag | p95 tip→\(H(S)\) ≤ 1 evolve after push | soak clock + commit timestamps |
| **W4** | Bidirectional honesty | surgery→branch does not claim `main` write; evolve follows | promote envelopes; `main_untouched` |
| **W5** | Multi-agent isolation | cross-tenant leakage \(=0\); lease violations refuse | unit + live multi-client |
| **W6** | Coordination gain | \(K\le 4\): wall-clock ≤ solo/\((0.6K)\) on fixed suite | agentic eval harness |
| **W7** | Brain safety | maturity sha256 unchanged unless audited unlock; Cal pass | pin check + Cal gate |
| **W8** | Edge honesty | `mcp_tools_new=0`; pack_context off autonomy-edge | allowlist / inventory |

**End-state FAIL if:** agents told to pack whole repo; re-land every turn; maturity drifts; cross-tenant merge; or multi-agent writes without leases corrupt \(H(S)\).

---

## 6. Implementation order + unlock gates

```text
3601 ADR + gap matrix          ✅ Accepted
  ↓
3602 Durable WorldCommit       ✅ implemented
  ↓
3603 Repo→World sync  ┐        ← NEXT implementable
3604 World→Repo sync  ┘  (3604 deps 3602; parallelizable after 3602 with 3603)
  ↓
3605 Agent leases (same-host)
  ↓
3606 Orchestrator + K-agent eval
  ↓
3607 Multi-host soak           ← requires human_unlock_3523 / successor
  ↓
3608 Fleet KPI gate (W1–W8)    ← 3607 optional → “single-host proven” if deferred
```

| Ticket | Unlock / hard dep |
|--------|-------------------|
| 3602 | 3601 Accepted |
| 3603 | 3602; WORLD-3305 evolve |
| 3604 | 3602; AUTONOMY-1506; 3525 paths |
| 3605 | 3602; 3512 |
| 3606 | 3605; 3525 harness |
| 3607 | 3602–3605; 3520 PoC; **multi-host unlock** |
| 3608 | 3603–3606 required; 3607 optional |

---

## 7. Phased roadmap (buildable)

### Phase 0 — Live baseline + ADR (this ticket)
**Build:** ADR + evidence gap matrix + catalog `WORLD-3601=implemented`.  
**Claim:** Completing E3/E4/E6 needs WorldCommit+leases+sync, not a new pack tool.  
**Metric:** ADR Accepted; W1–W8 frozen; `mcp_tools_new=0`; maturity unchanged.  
**Gate:** Phase 0 evidence co-landed; catalog updated.  
**QA:** (a) falsifiable: land→roam→evolve honesty fields match evidence JSON; (b) unit N/A (docs); integration = YAML parse; live MCP = Phase 0 matrix; (c) regression list 3508–3525 envelopes; (d) no pin mutation — maturity restore fixtures untouched.

### Phase 1 — WorldCommit PoC (3602)
**Build:** persist/load; land rehydrate when `git_sha` matches.  
**Math:** bit-identity under unchanged tip.  
**Metric:** reload bit-identical rate **100%** on fixture.  
**Gate:** unit + single-agent restart soak.  
**QA:** corrupt JSON refuse; missing file honesty; maturity pin untouched; flakiness: no LOAD/PLASTICITY enable.

### Phase 2 — Sync loop (3603→3604)
**Build:** git Δ→evolve; lease-scoped surgery→PR.  
**Metric:** W3 lag; W4 `false_promote_to_main=0`.  
**Gate:** real-repo fixture CI + closed-loop demo.  
**QA:** empty Δ; huge Δ Evict\(_B\); dry_run default; LIVE-0009 residual tracked.

### Phase 3 — Same-host multi-agent (3605→3606)
**Build:** leases + orchestrator.  
**Metric:** W5 leakage=0; W6 speedup ≥ 0.6K.  
**Gate:** multi-client unit/integration + agentic eval under LOAD=0.  
**QA:** expired lease; steal; straggler; overlapping assignment refuse; pins LOAD/PLASTICITY/ADAPTIVE_TAU/… remain fail-closed in CI.

### Phase 4 — Multi-host (3607) [unlock-gated]
**Build:** two-host WorldCommit + sticky + plastic/FS stitch.  
**Metric:** `sync_bit_identical` or documented LWW; maturity unchanged.  
**Gate:** unlock + live two-host evidence — **do not fake**.  
**QA:** peer absent refuse; cross-tenant refuse; redeploy lag controls; FS_IDENTITY / WORKSPACE_SESSION / SYNC_* pins explicit.

### Phase 5 — Fleet gate (3608)
**Build:** aggregate W1–W8; update living-brain / ultimate-epochs.  
**Metric:** `gate_pass` true/false on non-fixture soak.  
**Gate:** product review of gate JSON.  
**QA:** fixture-only cannot set `gate_pass` (3405 lesson).

### Final phase — End-state falsifiers
**Achieved iff:** WorldCommit↔`git_sha` sync + leased multi-agent merge + (optional multi-host) under \(B\), Cal maturity stable, edge byte-stable, no L5.  
**Not achieved if:** whole-repo pack API ships; omniscience claimed; maturity silent mutate; cross-tenant merge; agents without leases share write access to same hubs.

---

## 8. Residual backlog (explicit)

| ID | Status under this ADR |
|----|------------------------|
| COGARCH-3523 / WORLD-3607 | Unlock-gated; document only until unlock |
| LIVE-0004 | Structured refuse channel — hygiene, not blocker |
| LIVE-0005 | Empty-name policy — largely fixed |
| LIVE-0007..0010 | USDT/bpftime; closed-loop CI discovery; rust surgery codegen |
| L5 auto-merge | **Forbidden** |

---

## 9. Illustrative scenario (flagged)

*Illustrative, not a live soak claim:* Repo tip `1db7491…`. WorldCommit stores `{git_sha:1db7491…, H(S):c2a180ba…, leases:[daemon→agent-A write, decoder→agent-B write]}`. Agent A edits `allowlist.rs` via name→edit→surgery dry_run→PR. Agent B heals decoder SAST under 3525 playbooks. On merge of A’s PR, CI runs evolve; both agents `merge` horizons; sticky host keeps atlas; maturity pin unchanged.

---

## 10. Stress-test (own output)

1. **Where “world repo” fails:** If WorldCommit becomes a second copy of source bytes, truth forks. Keep it as **index of git + horizon digest**, not a content-addressed source store.
2. **Scales badly:** Many agents sharing one lease pool → CRDT thrash; wall-clock can exceed solo. Prefer fewer agents with disjoint leases (W6 assumes disjoint).
3. **Simpler approach wins:** For a tiny single-crate repo and one agent, plain `git` + CACHE + land/roam (no WorldCommit) already works — WorldCommit earns its keep at **restart survival**, **multi-agent**, and **sync lag** measurement.
4. **Analogy breakdown:** Biological “working memory” eviction is lossy and non-Merkle; our Evict\(_B\) must stay honest about dropped loci (`context_loss` / coverage), not pretend retained omniscience.
5. **Plasticity “brain adjusts”** without Cal/clip → catastrophic forgetting; keep fail-closed CI defaults forever in this epic.

---

## 11. Falsifiers for this ADR ticket

- Phase 0 evidence missing or maturity hash drifted.
- ADR claims multi-host proven without unlock.
- Catalog marks 3602–3608 implemented without code.
- New MCP tool or edge widen lands in the same PR.
- WorldCommit persistence implemented here without completing ADR first (forbidden; deferred to 3602).

---

## 12. References

- [`WORLD-3600-world-repo-multi-agent-epic.md`](./WORLD-3600-world-repo-multi-agent-epic.md)
- [`WORLD-3300-ultimate-epochs.md`](./WORLD-3300-ultimate-epochs.md)
- [`WORLD-3301-living-world-architecture-adr.md`](./WORLD-3301-living-world-architecture-adr.md)
- [`../15-cognitive/COGARCH-3525-agent-tool-use-standard-adr.md`](../15-cognitive/COGARCH-3525-agent-tool-use-standard-adr.md)
- [`../15-cognitive/COGARCH-3500-living-brain-architecture.md`](../15-cognitive/COGARCH-3500-living-brain-architecture.md)
- [`../15-cognitive/COGARCH-3512-e3-crdt-adr.md`](../15-cognitive/COGARCH-3512-e3-crdt-adr.md)
- Live evidence: [`WORLD-3601-world-repo-multi-agent-evidence.json`](./WORLD-3601-world-repo-multi-agent-evidence.json)
