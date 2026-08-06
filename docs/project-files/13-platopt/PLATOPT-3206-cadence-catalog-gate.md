# PLATOPT-3206 | Continuous cadence + catalog / LangGraph evidence gate

**Type:** Validation / epic close  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
**Depends on:** PLATOPT-3204, PLATOPT-3205  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale / agent-local UDS). Never public Cloud Run.

---

## 1. Goal

Close **PLATOPT-3200** at **L4**: operationalize continuous cadence and prove
catalog + LangGraph evidence (mirror MCPOPS-3005 / TINF-3205) so that:

1. L0→L3 private-plane loop has a committed runbook (schedule + triage).
2. Redacted attestation index points at PLATOPT-3201..3205 evidence (no
   re-collection unless a required assert is missing).
3. `platopt_validate` chunks + shell gate are green.
4. Phase 25 `catalog.next_open(25)` is **None**; epic **Complete**.
5. Public Cloud Run `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` unchanged.
6. **L5** unattended merge stays explicitly parked.

This ticket does **not** redo inventory / ingest / probe / campaign / policy.

---

## 2. Preconditions (consume; do not redo)

| Ticket | Status | Artifact surface |
|--------|--------|------------------|
| **PLATOPT-3201** | Implemented | `PLATOPT-3201-inventory-evidence.json` + inventory playbook |
| **PLATOPT-3202** | Implemented | `PLATOPT-3202-ingest-evidence.json` + heal-queue JSON |
| **PLATOPT-3203** | Implemented | `PLATOPT-3203-probe-evidence.json` (`live=true`, bpftime) |
| **PLATOPT-3204** | Implemented | `PLATOPT-3204-campaign-evidence.json` (dry_run→sandbox; ≥3 crates) |
| **PLATOPT-3205** | Implemented | `.symbotree/platopt-policy.json` + `platopt_policy.py` |

Phase 26 / **TINF-3200** is Complete — prefer agent-local MCP for everyday
cadence; sticky MagicDNS only when live probes / `--allow-tools all` needed.

---

## 3. L4 cadence runbook (private plane)

### 3.1 Autonomy ladder reminder

| Level | Meaning | Merge |
|-------|---------|-------|
| L0 | Inventory (`pack_context` / `query_ast_node`) | n/a |
| L1 | Sense → heal queue (SAST / soak / CI / tests / telemetry) | n/a |
| L2 | Probe → telemetry → queue (needs `all` + live bpftime) | n/a |
| L3 | Closed-loop dry_run → sandbox apply → `list_promote_status` | human PR |
| L4 | Scheduled L0→L3 across crates under policy | **human merge only** |
| L5 | Unattended merge to `main` | **OUT OF SCOPE** |

### 3.2 Recommended cadence

| Pass | Frequency | Scope | Plane preset |
|------|-----------|-------|--------------|
| **L0 inventory refresh** | Weekly (or after large multi-crate merges) | §2.4 component matrix; batch `pack_context` comprehend | `autonomy` |
| **L1 multi-signal ingest** | Daily / on CI fail burst | SAST hot paths + soak/tests signals → ticket-scoped queue | `autonomy` |
| **L2 probe→queue** | 2–3× / week (or on instrument regressions) | Selective hashes only; attest `live` + `bpftime_available` | `all` (sticky or agent-local with bpftime) |
| **L3 closed-loop campaign** | Weekly platform pass (≥3 crates) + on-demand per incident | dry_run → apply-sandbox; assert `main_untouched` | `all` |
| **Policy check** | Before every L3 apply | `evaluate_apply` / `validate_platopt_policy.sh` | local (no daemon) |
| **Gate re-check** | After each ticket close / before cut | `validate_platopt_cadence_gate.sh` | local |

Prefer **agent-local** private-plane MCP for L0/L1. Use **sticky MagicDNS**
(`symbotree-sticky:8741`) only when L2 live probes or full `all` tool surface
is required and agent-local bpftime is unavailable.

### 3.3 Per-cycle checklist

```text
1. Confirm plane allow-tools ∈ {autonomy, all} — never autonomy-edge / public
2. Load .symbotree/platopt-policy.json (do not redesign)
3. L0: pack_context batch on target crates (R1–R7; honour context_loss)
4. L1: run_sast_scan / ingest_heal_queue / list_heal_queue (ticket-scoped JSON)
5. L2 (optional this cycle): list_probe_targets → selective attach → drain →
   ingest → detach; honesty-document if plane/bpftime down
6. L3: run_closed_loop dry_run=true → list_promote_status
7. L3: evaluate_apply in-policy → run_closed_loop apply=true (sandbox) →
   list_promote_status (main_untouched=true, force_push_main=false)
8. Open / update human PR from sandbox artifact — do NOT merge unattended
9. Refresh redacted evidence pointers if asserts moved; re-run gate script
```

### 3.4 Failure triage

| Symptom | Triage |
|---------|--------|
| **Private plane down / MCP discovery fail** | Honesty-document in evidence; fall back to local UDS `symbotreed` if available; do **not** fake `live=true`. Sticky host only if probes/`all` needed. |
| **Policy refuse** (`evaluate_apply.allowed=false`) | Shrink files/intents/components; never widen policy or edge allowlist to “make it pass”. |
| **`main_untouched=false`** | Abort promote; treat as incident — inspect sandbox path; do not force-push. |
| **CI gate fail** (fmt/clippy/test/sast) | Fix in sandbox branch; re-run closed-loop; human merge only after green. |
| **`context_loss=true` on pack** | Lower threshold (60→40) per R4b; do not reason from lossy stream. |
| **Probe `bpftime_available=false`** | Set `live=false` + unavailable honesty (MCPOPS-3004 contract); do not claim L2 live. |
| **Public edge temptation** | Stop. Mutators belong on private plane only. |

### 3.5 Explicit non-goals (every cycle)

- Human merge only — **no L5** auto-merge to `main`.
- Public Cloud Run stays `autonomy-edge` — never widen `AUTONOMY_EDGE_TOOLS`.
- Do not reopen STREAM-302 / pack schema / cinf / CIOPS-act / TINF sticky ADR.
- Do not invent new blast-radius policy — consume PLATOPT-3205 artifact.

---

## 4. Redacted attestation bundle

Index (no live MCP re-collection required when prior asserts hold):

[`PLATOPT-3206-gate-evidence.json`](./PLATOPT-3206-gate-evidence.json)

| Ticket | Evidence path | Key asserts consumed |
|--------|---------------|----------------------|
| 3201 | `PLATOPT-3201-inventory-evidence.json` | §2.4 coverage gaps=[]; mean reduction high; no context_loss remaining |
| 3202 | `PLATOPT-3202-ingest-evidence.json` | ingest ok; heal-queue items with components |
| 3203 | `PLATOPT-3203-probe-evidence.json` | `honesty.live=true`, `bpftime_available=true` |
| 3204 | `PLATOPT-3204-campaign-evidence.json` | demo+platform apply; `main_untouched=true`; ≥3 crates |
| 3205 | `.symbotree/platopt-policy.json` | caps + hard denies; `l5_auto_merge=false` |

Session honesty: if `symbotree-private-plane` is unavailable in a cloud/agent
session, document that once and attest from committed evidence — do not pretend
a fresh live MCP pass occurred.

---

## 5. Structural validate surface

### Shell gate

```bash
bash scripts/validate_platopt_cadence_gate.sh
```

Delegates policy validate; asserts 3201..3205 artifacts, cadence runbook,
attestation index, edge isolation, catalog Phase 25 empty, epic Complete.

### LangGraph chunks

Module: `python/symbotree_orchestrator/symbotree_orchestrator/platopt_validate.py`  
Graph node: `platopt_validate` (after `warm_sticky_validate`).

`verify_platopt(..., ticket_id="PLATOPT-3206")` runs:

| Chunk | Proves |
|-------|--------|
| `inventory_attested` | 3201 evidence + coverage |
| `ingest_attested` | 3202 ingest / queue evidence |
| `probe_attested` | 3203 live + bpftime honesty |
| `campaign_attested` | 3204 dry_run→sandbox; main_untouched; ≥3 crates |
| `policy_governor` | 3205 policy artifact + loader |
| `cadence_runbook` | This runbook Implemented + L4/L5 markers |
| `attestation_index` | Gate evidence JSON roll-up |
| `edge_unchanged` | autonomy-edge + AUTONOMY_EDGE_TOOLS markers |
| `epic_closed` | 3201..3206 implemented; `next_open(25)` None; epic Complete |

---

## 6. Catalog outcome

| ID | Status |
|----|--------|
| PLATOPT-3201 | implemented |
| PLATOPT-3202 | implemented |
| PLATOPT-3203 | implemented |
| PLATOPT-3204 | implemented |
| PLATOPT-3205 | implemented |
| PLATOPT-3206 | implemented |

- Epic **PLATOPT-3200** → **Complete** (L4)
- `catalog.next_open(25)` → **None**
- `catalog.next_open(26)` → **None** (TINF-3200 already Complete)
- Global `catalog.next_open()` → **None** *or* product-asked `WORLD-330*` (Phase 27 Living World); phases 25/26 stay empty
- L5 / edge widen / STREAM reopen remain parked

---

## 7. Invariants

- Private plane only for `--allow-tools all` / Tailscale / bpftime.
- Do **not** implement L5 unattended merge.
- Do **not** widen public edge allowlist.
- Do **not** redesign PLATOPT-3205 policy.
- Do **not** redo 3201..3204 campaigns; attest from existing evidence.
- Do **not** reopen TINF-3200 / Phase 26 sticky-host tickets.
- Never commit tokens / Tailscale auth keys; docs name ids only.

---

## 8. Definition of Done

- [x] Cadence runbook committed (L0→L3 schedule + failure triage)
- [x] Redacted attestation index for 3201..3205
- [x] LangGraph `platopt_validate` chunks green for PLATOPT-3206
- [x] Shell gate `validate_platopt_cadence_gate.sh` green
- [x] Phase 25 tickets implemented; `next_open(25) is None`
- [x] Epic PLATOPT-3200 Complete; §9 DoD boxes checked
- [x] Public edge / `AUTONOMY_EDGE_TOOLS` unchanged
- [x] L5 still out of scope; no MCP allowlist widen
