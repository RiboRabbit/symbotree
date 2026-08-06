# PLATOPT-3200 | MCP-Strict Continuous Platform Self-Heal & Optimize

**Type:** Epic (post–CTXPACK-2600 / post–SELFOPT-1700)  
**Status:** Complete (PLATOPT-3201..3206 Implemented — L4 cadence + catalog/LangGraph gate green; public edge unchanged; L5 parked)  
**Owner role:** Principal Architect  
**Depends on:** AUTONOMY-1501..1506, SELFOPT-1700..1706, MCPOPS-3000, TINF-2500/3100, CTXPACK-1800..2600 (heal-path install complete), CLOUD-1601 ADR (edge vs private split)  
**Outcomes:** A **continuous, MCP-tool-strict** campaign that inventories, senses, heals, and optimizes **every first-party Symbotree crate** under the private plane — with evidence gates, blast-radius policy, and **zero** public-edge allowlist widening.

---

## 1. Verdict (architecture)

**Yes — strategically required**, and distinct from prior epics:

| Prior epic | What it proved | What it did *not* deliver |
|------------|----------------|---------------------------|
| **AUTONOMY-1500** | Soak + MCP gateway + heal queue + shadow heal + closed-loop promote | Continuous **whole-platform** coverage; MCP-only discipline as DoD |
| **SELFOPT-1700** | **One** Cursor-driven iteration + `v0.0.1-rc3` cut pack | Recurring cadence; per-crate campaigns; probe→queue feedback productized |
| **MCPOPS-3000** | Find→heal→verify attested on **tinf** | Platform-wide crate matrix; optimize class (perf) as first-class |
| **CTXPACK-2400..2600** | Surgical cache install for heals | Does not open pack_context; heal *path* only |

**PLATOPT-3200** is the next product ask: treat Symbotree **as its own patient**, drive the loop **only through MCP tools** on the private plane, and graduate from demo fixtures to a **crate-complete** self-heal / self-optimize program.

### Critical topology (non-negotiable)

```text
Architect / Cursor / Cloud Agent
        │
        ├─► Public Cloud Run (autonomy-edge)     ← FORBIDDEN for this epic’s mutators
        │     query_ast_node / run_sast_scan / list_*
        │     NO pack_context, NO ingest, NO closed_loop apply,
        │     NO surgery, NO probe attach
        │
        └─► Private plane (tinf / soak)          ← PLATOPT execution surface
              allow-tools: autonomy  (minimum)
                           all       (gated: surgery + live probes)
                    │
                    ▼
         MCP-strict loop (see §3)
                    │
                    ▼
         shadow artifacts → sandbox PR → CI gates → human merge
                    │
                    ▼
         evidence JSON + LangGraph gate → epic close
```

**Invariant:** Never set `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint. Never widen `AUTONOMY_EDGE_TOOLS`.

---

## 2. Full vision

### 2.1 North star

Symbotree becomes a **governed autonomous engine that continuously improves itself**:

1. **Understand** its own structure cheaper than raw reads (`pack_context`)  
2. **Sense** defects and waste (SAST, soak, tests, live probes, telemetry)  
3. **Decide** under SMT / decoder admission (inside closed-loop / surgery)  
4. **Act** only in shadow / sandbox (`main_untouched=true`)  
5. **Verify** with CI gates + `list_promote_status`  
6. **Learn** via durable queue classifications and OVERSEER hook artifacts  

Humans govern **policy and merge**; the engine owns **structural change proposals**.

### 2.2 Autonomy levels (graduate deliberately)

| Level | Name | MCP behavior | Promote |
|------:|------|--------------|---------|
| **L0** | Observe | `pack_context`, `query_ast_node`, `run_sast_scan`, `list_*` | none |
| **L1** | Queue | + `ingest_heal_queue` | none |
| **L2** | Shadow heal | + `run_closed_loop` `dry_run=true` | plan only |
| **L3** | Sandbox PR | + `run_closed_loop` `apply=true` | sandbox PR artifacts |
| **L4** | Continuous | scheduled L0→L3 across crates | still human merge |
| **L5** | Policy auto-merge | *(out of epic — needs OVERSEER-1401/1402 + org RBAC)* | blocked here |

PLATOPT-3200 DoD stops at **L4**. L5 is vision-only.

### 2.3 MCP-strict tool contract (mandatory)

Agents executing this epic **must not** use `cat`/`Read` of Rust/C/C++/Python sources as the primary comprehension path when `pack_context` is available. Primary path:

| Stage | Allowed MCP tools | Forbidden shortcuts |
|-------|-------------------|---------------------|
| Inventory | `pack_context` (comprehend, batched), `query_ast_node` | Whole-file raw reads of packable sources |
| Static sense | `run_sast_scan` | Ad-hoc unattested scripts as sole evidence |
| Live sense | `list_probe_targets`, `attach_bpftime_probes`, `attach_usdt_probes`, `inject_usdt_markers`, `trace_object_staleness`, `list_stale_objects`, `list_telemetry_events`, `drain_probe_telemetry`, `detach_bpftime_probes` | Claiming live without `live=true` attestation |
| Queue | `ingest_heal_queue`, `list_heal_queue` | Silent source edits outside closed-loop/surgery |
| Act | `run_closed_loop` (preferred); `execute_ast_surgery` only under gated `all` | Force-push / direct `main` writes |
| Verify | `list_promote_status`, CI gate evidence | “Looks good” without status JSON |

If `pack_context` MCP is unavailable in a session: say so once, fall back to documented CLI bridges from SELFOPT-1703, and **do not** pretend MCP-strict DoD was met.

### 2.4 Platform patient map (entire first-party surface)

| Component | Crate / path | Heal class focus | Optimize class focus |
|-----------|--------------|------------------|----------------------|
| Core types | `symbotree-core` | hash / language edge cases | — |
| Parser | `symbotree-parser` | grammar / worker-pool bugs | parse throughput |
| Cache | `symbotree-cache` | MVCC / install correctness | warm-hit latency |
| Stream | `symbotree-stream` | ranking faithfulness | PageRank / serialize cost |
| Engine | `symbotree-engine` | SMT admit / intent schema | prefill / TTFT path |
| Decoder | `symbotree-decoder` | surgery fidelity / rollback | surgical vs upsert ratio |
| Daemon | `symbotree-daemon` | allowlist / RPC auth | pack dispatch budget |
| CLI | `symbotree-cli` | command contract bugs | — |
| Instrument | `symbotree-instrument` | probe honesty | selective attach cost |
| SAST | `symbotree-sast` | differential false paths | scan batching |
| Bootstrap | `symbotree-bootstrap` | self-host fixtures | micro-opt (PGO-adjacent) |
| Quant | `symbotree-quant` | risk-gate axioms | latency profile |
| Orchestrator | `python/symbotree_orchestrator` | catalog / gate honesty | — |

Every component must appear in at least one **L0 inventory** and one **L1+ evidence** pass before epic close.

---

## 3. Continuous loop (canonical)

```text
                 ┌─────────────────────────────────────────┐
                 │           PLATOPT continuous loop         │
                 └─────────────────────────────────────────┘
1. INVENTORY   pack_context(paths=[crate globs…], mode=comprehend)
               query_ast_node on named hotspots / risk symbols
2. SENSE       run_sast_scan(paths=…, structural?=…)
               [gated all] attach probes → drain telemetry → detach
3. CLASSIFY    ingest_heal_queue(sast|soak|telemetry|tests|ci)
               list_heal_queue(classification?, component?)
4. HEAL/OPT    run_closed_loop(dry_run=true) → review plan
               run_closed_loop(apply=true)  → sandbox only
               [optional] execute_ast_surgery on single NodeHash under `all`
5. VERIFY      list_promote_status → main_untouched / mode / branch
               CI: fmt, clippy, test, sast (block merge on regression)
6. EVIDENCE    write redacted MCP attestation JSON per ticket
               OVERSEER compliance-hook.json (hooks only)
7. NEXT        advance crate cursor; never reopen public edge
```

### Demo vs platform mode

| Mode | Queue source | Intent |
|------|--------------|--------|
| `demo=true` | Built-in DoD fixtures (`poisoned_bug`, `known_bug`, inefficient sort) | Prove loop wiring |
| **Platform** | Real crate findings + soak/probe/SAST artifacts | Prove whole-platform value |

Epic close requires **both**: demo green (regression guard) **and** ≥1 successful platform-mode sandbox promote plan covering ≥3 distinct crates.

---

## 4. Goals

1. Ratify MCP-strict private-plane campaign for **all** first-party components (§2.4).  
2. Stand up **inventory + sense + queue** playbooks that agents can re-run without CLI primacy.  
3. Wire **live probe telemetry → heal queue** as a first-class ingest path (not demo-only).  
4. Execute **component-wise** closed-loop dry-run/apply-sandbox with blast-radius caps.  
5. Emit durable evidence + LangGraph catalog gate; keep CLOUD edge invariants intact.  
6. Leave L5 auto-merge and full OVERSEER-1401/1402 **explicitly out of scope**.

---

## 5. Ticket plan

| ID | Title | Priority | Intent |
|----|-------|----------|--------|
| **PLATOPT-3201** | Architect MCP inventory playbook (crate matrix) | 119 | Batched `pack_context` + `query_ast_node` coverage of §2.4; inventory evidence JSON |
| **PLATOPT-3202** | Multi-signal ingest matrix (SAST / CI / soak / tests) | 120 | `run_sast_scan` → `ingest_heal_queue` / `list_heal_queue`; classification honesty |
| **PLATOPT-3203** | Live probe → telemetry → heal-queue feedback | 121 | `list_probe_targets` → attach → `drain_probe_telemetry` → ingest; `live=true` required |
| **PLATOPT-3204** | Component-wise closed-loop campaign (dry-run → sandbox) | 122 | Per-crate / multi-crate `run_closed_loop`; `list_promote_status`; blast-radius caps |
| **PLATOPT-3205** | Blast-radius & heal policy governor | 123 | Policy artifact: allowed classifications, max files/intents, deny list; enforced in loop docs + tests |
| **PLATOPT-3206** | Continuous cadence + catalog / LangGraph evidence gate | 124 | Schedule/runbook + epic close gate; redacted attestations; `next_open(25) is None` |

### Dependencies

```text
CTXPACK-2600 Complete + SELFOPT-1700 Complete + MCPOPS-3000 + TINF-3100
        │
        ▼
PLATOPT-3201 (inventory) ──────────────────────────────┐
        │                                              │
        ▼                                              │
PLATOPT-3202 (static ingest) ──► PLATOPT-3204 (campaign) ──► PLATOPT-3206 (gate)
        │                              ▲               │
        └──────────────┬───────────────┘               │
                       │                               │
                PLATOPT-3203 (live probes)              │
                       │                               │
                       └─────────► PLATOPT-3205 (policy)┘
```

3201 blocks honest campaign targeting.  
3205 may start after 3201 (policy from inventory), but **must** land before 3206 close.  
3203 requires private plane with `all` + live bpftime (`TINF-3100`).

---

## 6. Per-ticket sketches

### PLATOPT-3201 — Inventory playbook

- Batch `pack_context` over crate entrypoints (`lib.rs` / critical modules); honour `context_loss` (re-pack lower threshold).  
- `query_ast_node` for known risk names (`RawSQLExecution`, alloc sites, allowlist funcs).  
- Deliverable: `PLATOPT-3201-inventory-evidence.json` (paths, reduction_ratio, node hits).  
- **No** surgery; **no** edge changes.

### PLATOPT-3202 — Multi-signal ingest

- `run_sast_scan` on inventoried hot paths.  
- `ingest_heal_queue` with real/synthetic reports under `samples/heal-queue/` + generated SAST artifacts.  
- Assert `list_heal_queue` classifications ∈ {`bug_fix`,`performance_optimize`,`architectural_debt`}.  
- Reject noise (`benign_noise`) stays rejected.

### PLATOPT-3203 — Probe feedback

- On tinf/`all`: `list_probe_targets` → selective `attach_bpftime_probes` → exercise → `drain_probe_telemetry` / `list_telemetry_events` → map events to queue items → `detach_bpftime_probes`.  
- DoD: attestation with `live=true`, `bpftime_available=true`, at least one telemetry-derived queue item **or** explicit honesty when idle.  
- Never claim live when CLI missing (preserve MCPOPS-3004 honesty).  
- **Status:** Implemented — see `PLATOPT-3203-probe-evidence.json`.

### PLATOPT-3204 — Component campaign

- For each targeted crate set: `run_closed_loop` dry-run → inspect plan → optional apply sandbox.  
- Hard asserts: `main_untouched=true`, `force_push_main=false`, CI gate list present.  
- Prefer closed-loop over raw `execute_ast_surgery` unless a single-hash surgical demo under `all` is required for evidence.  
- Minimum: demo path green **and** platform path covering ≥3 crates.  
- **Status:** Implemented — see `PLATOPT-3204-campaign-evidence.json`.

### PLATOPT-3205 — Policy governor

- Document + machine-readable policy:  
  - max intents / files per apply  
  - allowed components  
  - deny: public edge, allowlist widen, STREAM schema mutation, force-push  
  - classification routing (bug vs optimize)  
- Tests that campaign scripts / LangGraph nodes refuse out-of-policy applies.  
- **Status:** Implemented — `.symbotree/platopt-policy.json` + `platopt_policy.py`
  refuse path; consumed by PLATOPT-3206 gate (not redesigned).

### PLATOPT-3206 — Cadence + gate

- **Status:** Implemented — L4 cadence runbook + redacted attestation index +
  `platopt_validate` / `validate_platopt_cadence_gate.sh` (mirror MCPOPS-3005 /
  TINF-3205).  
- Runbook: how often to run L0→L3 on private plane; failure triage; human merge
  only; prefer agent-local MCP (sticky MagicDNS only when live probes/`all`
  needed).  
- Catalog: Phase 25 tickets → `implemented`; epic Complete; `next_open(25) is None`.

---

## 7. Out of scope (parked / forbidden)

| Topic | Why |
|-------|-----|
| Widen `autonomy-edge` / public `ALLOW_TOOLS=all` | CLOUD-1601 ADR D6/D7 |
| Full OVERSEER-1401/1402 | Hooks only (SELFOPT posture) |
| L5 unattended merge to `main` | Needs org identity + OVERSEER |
| Reopen STREAM-302 / pack_context ranking math | Pack-path closed; consume only |
| Reopen discontinued cinf / local-act CIOPS | Historical only |
| Quant trading live capital / production broker | Domain sample only |
| New MCP protocol version migration | Unrelated |

---

## 8. Risks & mitigations

| Risk | Mitigation |
|------|------------|
| Agent raw-reads instead of pack | Epic DoD requires pack evidence JSON; R1–R7 in plane instructions |
| Private plane MCP flaky / down | Ticket evidence may use tinf session; document unavailability; no false close |
| Heal campaign scope explosion | PLATOPT-3205 caps; start with 3 crates |
| Probe attach on wrong host | Require `live=true` attestation; selective hashes only |
| Silent main mutation | Closed-loop invariants + promote status asserts |
| Treating demo fixtures as platform success | Dual DoD: demo + platform (≥3 crates) |

---

## 9. Definition of Done (epic)

- [x] PLATOPT-3201..3206 tickets implemented (or explicitly cancelled with rationale)  
- [x] MCP-strict inventory evidence covers all §2.4 components at L0  
- [x] At least one live or honesty-attested probe→queue path (3203)  
- [x] Closed-loop dry-run + sandbox apply evidence with `main_untouched=true`  
- [x] Platform-mode campaign ≥3 crates (not demo-only)  
- [x] Policy governor present and tested (3205)  
- [x] LangGraph / catalog gate green; Phase 25 `next_open` empty  
- [x] Public edge allowlist **unchanged**  

---

## 10. Success metrics

| Metric | Target |
|--------|--------|
| Inventory pack `context_loss` | `false` after threshold ladder |
| Mean pack `reduction_ratio` on crate libs | ≥ 0.75 (prefer ≥ 0.89 where historically measured) |
| Closed-loop `main_untouched` | `true` on every apply |
| Demo heal | healed≥1 and/or optimized≥1 in shadow |
| Platform crates touched | ≥ 3 distinct first-party crates |
| Edge mutator denylist | intact (tests green) |

---

## 11. Vision beyond this epic (not DoD)

1. **Fleet PLATOPT** — many repos, same MCP loop + shared policy packs  
2. **L5 auto-merge** — only after OVERSEER + org SSO/RBAC  
3. **Proof-carrying promote** — SMT evidence attached to every PR  
4. **Self-evolving thresholds** — pack/probe policies tuned from telemetry under governor  

Those are the **next evaluation** after L4 continuous autonomy is real.

---

## 12. Operator checklist (MCP-strict session)

```text
1. Confirm private plane allow-tools ∈ {autonomy, all} — not autonomy-edge
2. pack_context batch on target crates (comprehend)
3. query_ast_node / run_sast_scan on hotspots
4. Optional: probe attach → drain → detach (all + live bpftime)
5. ingest_heal_queue → list_heal_queue
6. run_closed_loop dry_run=true → list_promote_status
7. run_closed_loop apply=true (sandbox) → list_promote_status
8. Attach redacted evidence; do not merge without CI gates
```

---

## 13. References

- SELFOPT-1700 (one-iteration predecessor): `../07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md`  
- Closed-loop promote: `../05-autonomy-ops/closed-loop-promote.md`  
- Edge ADR: `../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`  
- MCPOPS find→heal→verify: `../11-mcpops/MCPOPS-3000-mcp-native-find-heal-verify.md`  
- Live bpftime: `../12-livebpf/TINF-3100-live-bpftime-on-tinf.md`  
- Surgical heal install: `../08-ctxpack/CTXPACK-2600-root-child-surgical-install.md`  
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`  
