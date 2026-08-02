# SELFOPT-1700 | Cursor-Driven Platform Self-Optimize & Heal Iteration

**Type:** Epic (post–CLOUD-1600)  
**Status:** Implemented (SELFOPT-1701..1706 complete; cut pack for `v0.0.1-rc3`)  
**Owner role:** Principal Architect  
**Depends on:** AUTONOMY-1501..1506 (soak + closed-loop), BOOTSTRAP-701..703 (host-parse / PGO / self-host), CLOUD-1601 ADR (edge vs soak split), CI-1004 (pre-release publish)  
**Outcomes:** One full Cursor-driven analyze → queue → heal → verify → sandbox-promote iteration against a **private** Symbotree MCP control plane; then cut pre-release **`v0.0.1-rc3`** (rc1/rc2 already shipped).

---

## 1. Verdict (architecture)

**Yes — feasible**, and it is the natural next phase after CLOUD-1600.

What already exists:

| Layer | Capability | Status |
|-------|------------|--------|
| AUTONOMY-1501 | Multi-hour Actions soak | Implemented |
| AUTONOMY-1502 | Authenticated remote MCP + Cursor stdio bridge | Implemented |
| AUTONOMY-1503 | Architect inventory (CLI) | Implemented — **not MCP-exposed** |
| AUTONOMY-1504 | Heal queue + `list_` / `ingest_heal_queue` | Implemented |
| AUTONOMY-1505 | Shadow Graph self-heal (CLI; used inside closed-loop) | Implemented |
| AUTONOMY-1506 | `run_closed_loop` / `list_promote_status` (sandbox PR only) | Implemented |
| BOOTSTRAP-702 | `symbotree self-optimize` PGO path (CLI) | Implemented — **not MCP-exposed** |
| CLOUD-1600 | Public Cloud Run **edge** (`autonomy-edge`) | Complete |

**Critical topology decision (non-negotiable):**

```text
Cursor Web / Desktop Agent
        │
        ├─► Public Cloud Run edge (autonomy-edge)     ← inspection only
        │     query_ast_node / run_sast_scan / list_*
        │     NO surgery, NO closed-loop apply, NO full PGO
        │
        └─► Private soak control plane (this epic)    ← self-opt / heal
              symbotreed --allow-tools autonomy|all
              full repo mount + heal fixtures
              ingest_heal_queue + run_closed_loop
              optional all for surgery/probes
                    │
                    ▼
              sandbox PR artifacts → CI gates → human merge
                    │
                    ▼
              CI-1004 tag cut → v0.0.1-rc3
```

Self-optimize / self-heal of the **entire platform** must **not** widen the public Cloud Run allowlist to `all`. That would violate CLOUD-1601 ADR D6/D7/D8. Cursor Web reaches the private plane via cloud-agent **stdio MCP** (Command transport) pointed at a tunnelled or private HTTPS soak host.

---

## 2. Deep analysis summary

### 2.1 What “full surface” means

| Preset | Tools | Where |
|--------|-------|-------|
| `autonomy-edge` | query/SAST + read-only lists | Public Cloud Run (today) |
| `autonomy` | edge + `ingest_heal_queue` + `run_closed_loop` | Private soak (minimum for one heal iteration) |
| `all` | + `execute_ast_surgery` + probe/USDT attach | Private soak only when explicitly gated |

A **one-iteration heal** can complete with **`autonomy`** (closed-loop invokes Shadow Graph internally).  
**`all`** is optional for direct surgery / live INSTRUMENT PGO signals — never on the public URL.

### 2.2 Gaps blocking “optimize entire platform via MCP today”

1. **Public edge deny:** `run_closed_loop`, `ingest_heal_queue`, surgery, probes → `-32003`.
2. **Source mount:** Cloud Run image only ships `/work/samples/hello/hello.py` — not `crates/` or heal fixtures.
3. **CLI-only control surfaces:** `architect-inventory`, `host-parse`, `self-optimize` are not MCP tools.
4. **Cursor Web ≠ Desktop mcp.json:** Cloud agents need dashboard stdio MCP + env token; project `.cursor/mcp.json` does not attach to cloud agents.
5. **Promote discipline:** AUTONOMY-1506 never force-pushes `main`; epic must end in PR + CI + tagged pre-release.

### 2.3 What “one full iteration” means (DoD shape)

```text
1. Inventory / analyze   (query_ast_node, run_sast_scan, optional architect-inventory)
2. Ingest findings       (ingest_heal_queue)
3. Heal                  (run_closed_loop apply → Shadow Graph sandbox)
4. Verify                (fmt/clippy/test/SAST gates; list_promote_status)
5. Human merge PR        (no silent main)
6. Cut pre-release       (v0.0.1-rc3 via CI-1004)
```

Distinct from AUTONOMY-1501 **5h soak** and CLOUD-1606 **short edge smoke**.

---

## 3. Goals

1. Stand up a **private Cursor MCP control plane** with repo mount and `autonomy` (operator-gated `all` if needed).
2. Drive **one complete** analyze → queue → heal → verify → sandbox-promote loop from Cursor Web using Symbotree MCP tools.
3. Emit OVERSEER/QA evidence hooks without implementing full OVERSEER-1401/1402.
4. Preserve public Cloud Run edge invariants (CLOUD-1601..1606 remain intact).
5. Ship **`v0.0.1-rc3`** after the iteration lands on `main` via PR/CI.

---

## 4. Ticket plan

| ID | Title | Priority | Intent |
|----|-------|----------|--------|
| **SELFOPT-1701** | Private Cursor MCP Control Plane (Soak / `autonomy`\|`all`) | 60 | Cursor Web stdio MCP → private soak host; token; never public `all` |
| **SELFOPT-1702** | Platform Source Mount & Fixture Pack | 61 | Mount repo + heal/bootstrap fixtures; paths usable by MCP tools |
| **SELFOPT-1703** | MCP Gap Bridge (Inventory / Self-Optimize / Host-Parse) | 62 | Expose or wrap CLI-only surfaces as MCP tools or documented agent bridges |
| **SELFOPT-1704** | One Full Cursor Self-Heal Iteration | 63 | End-to-end: ingest → `run_closed_loop` apply sandbox → verify |
| **SELFOPT-1705** | Gate Evidence & Promote Discipline | 64 | CI/QA/OVERSEER hooks; no force-push main; rollback story |
| **SELFOPT-1706** | Pre-Release Cut `v0.0.1-rc3` | 65 | CI-1004 tag/release; Cloud Run optional mirror; catalog closure notes |

### Dependencies

```text
CLOUD-1600 (complete) + AUTONOMY-1500 (complete)
        │
        ▼
SELFOPT-1701 (private MCP plane)
   ├─► SELFOPT-1702 (source mount)
   │        └─► SELFOPT-1704 (full iteration) ──► SELFOPT-1705 (gates)
   └─► SELFOPT-1703 (MCP gaps; can parallel 1702)
                    │
                    ▼
              SELFOPT-1706 (rc3 pre-release)
```

---

## 5. Per-ticket acceptance sketches

### SELFOPT-1701 — Private Cursor MCP control plane
- Documented private soak (GCE / Cloud Shell tunnel / Actions runner) with `symbotreed --listen` + Bearer.
- Cursor Web cloud MCP: **Command** transport → `scripts/cursor_remote_mcp.py` + URL + `SYMBOTREE_RPC_TOKEN`.
- Default allowlist `autonomy`; `all` only via explicit operator flag + threat note.
- Public Cloud Run remains `autonomy-edge` unchanged.
- Smoke: `tools/list` shows closed-loop + ingest tools on private plane; edge still denies them.

### SELFOPT-1702 — Source mount & fixtures
- Private host has workspace with `samples/heal-queue/`, `samples/bootstrap/`, and first-party `crates/` (or documented subset).
- MCP `query_ast_node` / `run_sast_scan` succeed on at least one heal fixture + one platform crate path.
- No requirement to bloat public Cloud Run image with full tree.

### SELFOPT-1703 — MCP gap bridge
- Either:
  - add MCP tools wrapping `architect-inventory` / `host-parse` / `self-optimize`, **or**
  - ship a Cursor-agent playbook that invokes those CLIs alongside MCP closed-loop with clear contracts.
- Prefer minimal MCP surface growth; do not disable Z3/BMC/decoder gates.
- LangGraph optional async validation node for gap-bridge presence.

### SELFOPT-1704 — One full Cursor iteration
- From Cursor Web: ingest known-bug or live finding → `run_closed_loop` dry-run → apply sandbox.
- Artifacts under `.symbotree/closed-loop-sandbox/`; durable fixtures byte-identical.
- `list_promote_status` shows sandbox branch / `main_untouched`.
- Documented prompt pack for the agent.
- **Implemented:** see [`SELFOPT-1704-one-full-cursor-self-heal-iteration.md`](./SELFOPT-1704-one-full-cursor-self-heal-iteration.md) + [`SELFOPT-1704-agent-prompt-pack.md`](./SELFOPT-1704-agent-prompt-pack.md).

### SELFOPT-1705 — Gate evidence & promote discipline
- CI evidence: fmt / clippy / test / SAST on heal PR path.
- Optional OVERSEER compliance hook artifact (does not implement OVERSEER-1401/1402).
- Rollback = close PR / revert sandbox branch; never force-push `main`.
- **Implemented:** see [`SELFOPT-1705-gate-evidence-promote.md`](./SELFOPT-1705-gate-evidence-promote.md) + [`SELFOPT-1705-agent-prompt-pack.md`](./SELFOPT-1705-agent-prompt-pack.md).

### SELFOPT-1706 — Pre-release `v0.0.1-rc3`
- After iteration PR(s) merge: cut `v0.0.1-rc3` via CI-1004 `release.yml`.
- Optionally mirror + redeploy Cloud Run edge (still `autonomy-edge`).
- Catalog marks SELFOPT-1700 complete / next-open advances appropriately.
- Notes: rc1 = initial runtime; rc2 = dress-rehearsal fixture; rc3 = first Cursor-driven heal iteration release.
- **Implemented:** see [`SELFOPT-1706-pre-release-cut-rc3.md`](./SELFOPT-1706-pre-release-cut-rc3.md) + [`SELFOPT-1706-agent-prompt-pack.md`](./SELFOPT-1706-agent-prompt-pack.md).

---

## 6. Symbotree MCP tools this epic utilises

### Required (`autonomy` private plane)

| Tool | Role in iteration |
|------|-------------------|
| `query_ast_node` | Structural analyze / H_node lookup |
| `run_sast_scan` | Differential / invalidation scan |
| `list_heal_queue` | Inspect queue |
| `ingest_heal_queue` | Seed / ingest findings |
| `run_closed_loop` | analyze→queue→heal→verify→sandbox promote |
| `list_promote_status` | Confirm `main` untouched + sandbox status |
| `list_probe_targets` / telemetry lists | Optional read-only context |

### Optional (`all` private plane only)

| Tool | When |
|------|------|
| `execute_ast_surgery` | Direct decoder surgery outside closed-loop |
| `attach_bpftime_probes` / USDT tools | Live PGO / INSTRUMENT signals for BOOTSTRAP-702 |

### CLI bridges (SELFOPT-1703)

| CLI | Role |
|-----|------|
| `symbotree architect-inventory` | Platform-wide hot-path inventory |
| `symbotree host-parse` | Self host-parse of repo |
| `symbotree self-optimize` | BOOTSTRAP-702 PGO / Pareto pass |

---

## 7. Security & ops invariants

1. **Never** set `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run.
2. **Never** store MCP/GCP/Docker secrets in git, tickets, chat, or PR bodies.
3. **Never** force-push or silently mutate `main` from MCP / Cloud Run / closed-loop.
4. Private plane tokens are high-entropy; rotate if pasted into chat.
5. Cursor Web MCP args must be **split argv** (`script`, `--url`, `url`) — not one concatenated string.
6. AUTONOMY-1501 soak and CLOUD-1606 edge smoke remain distinct from this iteration.

---

## 8. Out of scope

- Expanding public Cloud Run to full MCP surface
- Replacing AUTONOMY-1501 5h soak with Cloud Run
- Full OVERSEER-1401/1402 implementation (hooks only)
- Reworking BOOTSTRAP-702 PGO internals or disabling SMT/BMC gates
- Public unauthenticated MCP
- Unattended merge to `main`
- Post–SELFOPT-1706 feature creep before rc3

---

## 9. Operator checklist (human)

1. Keep Cloud Run edge on `autonomy-edge` + Secret Manager token (CLOUD-1604).
2. Provision private soak host (GCE recommended) with repo checkout.
3. Start `symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy` (or gated `all`).
4. SSH tunnel to laptop / Cloud Agent–reachable endpoint.
5. Configure Cursor Web **User MCP Servers** as Command stdio bridge + env token.
6. Run SELFOPT-1704 prompt pack once; merge heal PR via CI.
7. Publish `v0.0.1-rc3` after merges (SELFOPT-1706).

---

## 10. Success definition

Cursor Web, using Symbotree MCP against a **private** control plane, completes **one** full self-heal/optimize iteration that produces a CI-verified sandbox PR (main untouched), and the repository ships pre-release **`v0.0.1-rc3`** — without weakening the public Cloud Run threat model.

---

## 11. References

- AUTONOMY ops: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md), [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- Cloud ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Edge dress rehearsal: [`../06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md`](../06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md)
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
- MCP catalog: `crates/symbotree-daemon/src/mcp.rs`
- Closed-loop: `crates/symbotree-bootstrap/src/closed_loop.rs`
- Catalog: `agents/tickets.yaml` (phase 8 / SELFOPT-1700)
