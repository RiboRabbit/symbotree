# WORLD-4001 | Architecture ADR — Budgeted Repo Engram Field

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted (design freeze + Phase 0 estimator; **no daemon engram persistence in this ticket**)  
**Epic:** WORLD-4000 / Phase 51  
**Priority:** 240  
**Depends on:** WORLD-4000 charter; WORLD-3600 (3608 single-host proven); AGENT-3700 Fluency; CTXPACK-1802; COGARCH-3509 quotient; COGARCH-3512 merge; WORLD-3605 leases; WORLD-3606 orchestrator  
**Out of scope here:** WORLD-4002+ implementation; new MCP tool / new `pack_context` mode; `autonomy-edge` widen; L5; silent maturity overwrite; fake live \(K\)-agent swarm; Hess/NLI of summaries (4006)

**Evidence:** [`WORLD-4001-feasibility-evidence.json`](./WORLD-4001-feasibility-evidence.json)  
**Estimator:** `python/symbotree_orchestrator/symbotree_orchestrator/bref_estimator.py`

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ticket freezes architecture + publishes the mathematical feasibility proof. Persistence, PEG, team Fluency, and live swarm eval are **4002–4008**.
2. **[Systems Architect]:** One read surface remains `pack_context`. BREF is an **artifact + protocol**, not a second tool.
3. **[Algorithmic Master]:** “Budgeted repo” means \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\) forever, never \(\Theta(N)\) omniscience.
4. **Product ask** (2026-08-28) opened WORLD-4000; this ADR is the gate before daemon code in 4002+.

---

## 1. Intent

Freeze the **Budgeted Repo Engram Field** so 4002+ implement without re-litigating:

| Freeze surface | Normative content |
|----------------|-------------------|
| **Conversion** | `compile_bref` = land + hub/quotient index + empty \(\Lambda\); git stays source of truth |
| **Site engram** | Merkle-linked per \(H_{\mathrm{node}}\) (or quotient archetype); STREAM summary \(\le 80\) tokens |
| **Hot set** | \(\Lambda_{\mathrm{hot}}\) on E2 quotient (\(m=8\) live); hub-hot \(8320>B\) so quotient is required |
| **Team protocol** | Prediction-Error Gossip, **not** all-to-all chat |
| **KPI table B1–B8** | measurable targets + methods |
| **Order** | 4002→4003/4004→4005→4006/4007→4008 |
| **Tools** | `mcp_tools_new=0` |

---

## 2. Phase 0 live baseline (gate)

Measured 2026-08-28 on private-plane `pack_context` (`world_id=world-4000-bref`, tip `13f32ea`, `lag_kind=none`).

| Check | Observed | Pass? |
|-------|----------|:-----:|
| Land `LAND_tokens` | 1712 / \(B=8000\) \(\Rightarrow 0.214\) | ✓ \(\le 0.35\) |
| Continents / hubs | 12 / 13 | ✓ |
| `clamped` / `context_loss` | false / false | ✓ |
| `claim_bound` | `working_set_coverage_under_B_not_omniscience` | ✓ |
| WorldCommit write | `world_commit_written=true`; git_sha `13f32ea…` | ✓ |
| Maturity / Cal | `calibrated:57319b31…` / `cal_gate.passed=true` | ✓ |
| `mcp_tools_new` | 0 | ✓ |
| Plasticity | `plasticity_disabled` | ✓ |
| Sticky | `e4_fs_stitch=absent_single_host_poc` | ✓ |
| E2 quotient | \(n=13,m=8,\mathrm{ratio}=0.996\) | ✓ |
| Roam hit | `world_commit.rs` `WorldCommit`/`LeaseRecord`; `agent_leases.rs` `AdmitDecision`; `task_orchestrator.rs` `plan_disjoint_assignments`; horizon 1697 | ✓ |
| Schema prefix | emitted once on land; roam `schema_ref` only | ✓ |

Estimator (pinned \(7\,053\,322\) bytes; live recount \(7\,098\,189\), within 20%):

| Gate | Value | Pass? |
|------|-------|:-----:|
| \(T_{\mathrm{raw}}\) | \(2.007\times 10^6\) | — |
| \(T_{\mathrm{packed}}\) STREAM-304 | \(2.141\times 10^5\) | — |
| dump_calls \(T_{\mathrm{packed}}/B\) | **26.76** | ✓ \(>1\) (dump refused) |
| \(T_{\mathrm{raw}}/\mathrm{LAND}\) | **1173×** | ✓ |
| PEG \(K=4\) \(\mathbb{E}C=320\) vs chat \(4800\) | ratio \(15\times\); \(320/4800\le 1/4\) | ✓ B4 |
| PEG \(K=8\) \(T=13.28\le 16.67\) | speedup \(6.02\times\) | ✓ B5 |
| Chat \(K=8\) \(T=56.8\) | fails \(0.6K\); still \(<\) solo \(80\) | ✓ honesty |
| Chat exceeds solo at | \(K^\star=13\) | recorded |
| \(\Lambda_{\mathrm{hot}}\) quotient | \(5120\le 8000\) | ✓ |
| \(\Lambda_{\mathrm{hot}}\) all-hubs | \(8320>8000\) | ✓ (why quotient) |
| MC \(K=4\) mean PEG | 314.72 vs closed form 320 (rel \(<8\%\)) | ✓ |
| `mcp_tools_new` | 0 | ✓ |

---

## 3. Decisions

### D1 — Conversion is a dual, not a rewrite

**[Systems Architect]:** `compile_bref(repo)` produces WorldCommit + engram index. It does not emit a parallel source tree. Git remains the byte authority (WORLD-3601 D1 retained).

**Forbidden:** “download budgeted zip of packed files as the repo.” That is \(T_{\mathrm{packed}}\approx 2.14\times 10^5\) tokens (\(\approx 26.8\times B\)).

**Complexity:** land \(O(|C|)\) already shipped; index \(O(|H|)\); full corpus rescan refused.

### D2 — Site engrams, not session journals

**[Senior Developer]:** SYMBODOC-3903 keys by `(session_id, turn_seq)` and dies with the session. Git keys by commit. BREF keys by \(H_{\mathrm{node}}\) (unique with `node_id` when hashes collide — CTXPACK-1803). Parent pointer is the previous engram **at that site**.

**Complexity:** append \(O(1)\) amortized; lookup \(O(1)\) expected; replay last \(d\) is \(O(d)\).

### D3 — Quotient hot set (constraint = feature)

**[Out-of-the-Box / Algorithmic Master]:** Live E2 \(m=8 < |H|=13\). Hot trails on archetypes fit \(B\); hub-complete hot set does not (\(8320>8000\)). Disk may store more; Evict\(_B\) must not.

Mechanism: **synaptic pruning / working-memory capacity** → keep \(m\cdot d\) hot engrams.

### D4 — PEG, not chat

**[Cognitive Neuroscientist]:** Predictive processing: transmit error, not the full state. Stigmergy: write \(\varepsilon\) at the site; peers roam on surprise.

\[
C_{\mathrm{chat}}=K(K-1)m=\Theta(K^2),\qquad
\mathbb{E}[C_{\mathrm{PEG}}]=Kpse=\Theta(K)
\]

Under \(m=400,e=80,s=4,p=0.25\): chat/PEG \(=5,15,35\) at \(K=2,4,8\).

**Amdahl (stated bandwidth 500 token-units):** chat \(K=8\) misses W6; PEG expected meets W6. Crossover where chat \(>\) solo: \(K=13\).

**Not claimed:** live swarm; closed-form optimality of \(\tau\); biological fidelity.

### D5 — Hippocampal replay = evolve of recent \(\varepsilon\)

**[Cognitive Neuroscientist / WORLD-3305]:** Sharp-wave-ripple analogue = compressed replay into \(S\), then evict. Implementation: evolve already does \(\Delta\)-fuel merge + Evict\(_B\). 4003 wires engram heads as an additional \(\Delta\) source. `never_reland` retained.

### D6 — One tool / edge / brain safety

Retains WORLD-3601 D8: `mcp_tools_new=0`; pack_context off edge; maturity sha256 `5e29a6ec…`; L5 forbidden; plasticity fail-closed in CI.

### D7 — Team Fluency is a compiler, not a chat room

**[AI/ML / AGENT-3702]:** WORLD-4005 emits \(K\) playbooks from `plan_disjoint_assignments`. Agents do not message; they consume PEG `focus` hints. Job A non-steal (3715) remains.

### D8 — Implementation order

```text
4001 ADR + estimator     ✅ this ticket
  ↓
4002 Site ledger
  ↓
4003 Quotient replay  ┐
4004 PEG protocol     ┘
  ↓
4005 Team Fluency
  ↓
4006 Hess/NLI (optional lag)
4007 K-agent eval
  ↓
4008 BREF fleet gate
```

---

## 4. Complexity / optimality (normative)

| Component | Time / space | Bound / gap |
|-----------|--------------|-------------|
| `compile_bref` / land | \(O(|C|)\) | vs \(\Theta(N)\) dump; 1173× token entry |
| STREAM pack all files | \(O(N\log N)\) rank + \(T_{\mathrm{packed}}\) | **infeasible** under \(B\) (\(26.76\) dumps) |
| Engram append / lookup | \(O(1)\) amortized / expected | hash map; not git O(packfile) |
| PEG write / round | \(O(Kpse)\) | vs chat \(\Theta(K^2 m)\) |
| Evict\(_B\) on \(\Lambda_{\mathrm{hot}}\) | \(O(n\log n)\) | same as world; \(\ge\tfrac12\) OPT fractional if no item \(>B\) (3701) |
| Quotient hot | \(O(md)\) | \(5120\le B\); hub-hot not |
| MC PEG | \(O(RK\cdot s)\) | \(R=2000\); not a live proof |

No closed-form proof that PEG \(\tau\) is information-theoretically optimal. Substitute: MC vs closed form (rel error \(<8\%\) at \(K=4\)) + Amdahl under **stated** bandwidth. If bandwidth is wrong by \(10\times\), chat/PEG *ratio* is unchanged (both scale \(1/\mathrm{bw}\)); only the W6 pass/fail line moves.

---

## 5. Test strategy (QA Architect / Engineer / Specialist)

| Layer | What | Phase 0 coverage |
|-------|------|------------------|
| Unit | attention law, \(C_{\mathrm{chat}}\) quadratic, PEG linear, Amdahl gates, MC, quotient fit, maturity pin | `test_bref_estimator.py` (7) |
| Integration | catalog phase 51; successor `next_open` prefix `WORLD-400` | `test_catalog.py` |
| Live MCP | land/roam honesty fields | evidence JSON; not a swarm |
| Chaos / load | deferred 4007 | — |
| Gaps | no Hess; no live \(K=8\) Cursor; no daemon ledger yet | explicit `not_claimed` |

**Defect escape risk this PR:** docs drift vs estimator numbers. Mitigate: evidence JSON is `emit_evidence()` output plus the live envelope; tests lock the gates.

**Flakiness:** estimator is deterministic (`MC_SEED=4000`). Live byte count may move; tolerance 20%.

---

## 6. Falsifiers for this ADR ticket

- Phase 0 evidence missing, maturity hash drifted, or `mcp_tools_new\neq 0`.
- ADR claims live \(K\)-agent wall-clock.
- Catalog marks 4002–4008 implemented without code.
- New MCP tool or edge widen in the same PR.
- Engram persistence implemented here (forbidden; deferred to 4002).
- Whole-repo pack recommended as the conversion.

---

## 7. Stress-test

See WORLD-4000 §8. Additional ADR-specific: if `BYTES_PER_TOKEN` is wrong, \(T_{\mathrm{raw}}\) scales linearly — dump_calls stays \(\gg 1\) unless the tokenizer is \(\sim 27\times\) denser than approx_cl100k (implausible; CTXPACK-1802 measured 3.51 bytes/token on real C++).

---

## 8. References

- [`WORLD-4000-budgeted-repo-engram-field-epic.md`](./WORLD-4000-budgeted-repo-engram-field-epic.md)
- [`WORLD-3600-world-repo-multi-agent-epic.md`](./WORLD-3600-world-repo-multi-agent-epic.md)
- [`WORLD-3601-world-repo-multi-agent-adr.md`](./WORLD-3601-world-repo-multi-agent-adr.md)
- [`../08-ctxpack/CTXPACK-1802-session-report.json`](../08-ctxpack/CTXPACK-1802-session-report.json)
- [`../15-cognitive/COGARCH-3509-e2-quotient-atlas-adr.md`](../15-cognitive/COGARCH-3509-e2-quotient-atlas-adr.md)
- [`../16-agent-fluency/AGENT-3701-ultimate-fluency-adr.md`](../16-agent-fluency/AGENT-3701-ultimate-fluency-adr.md)
