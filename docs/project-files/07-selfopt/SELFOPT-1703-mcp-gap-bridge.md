# SELFOPT-1703 | MCP Gap Bridge (Inventory / Self-Optimize / Host-Parse)

**Type:** Cursor-agent playbook + structural contracts (minimal MCP surface)  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** SELFOPT-1701 (private Cursor MCP control plane); can parallel SELFOPT-1702  
**Owner role:** Principal Architect  

---

## 1. Verdict

`architect-inventory`, `host-parse`, and `self-optimize` remain **CLI surfaces**.
SELFOPT-1703 bridges them into the Cursor Web iteration via a **documented agent
playbook** with clear JSON contracts — **not** by widening the MCP catalog or
the public Cloud Run `autonomy-edge` allowlist.

| Surface | Role | Where |
|---------|------|-------|
| MCP (private `autonomy`) | `query_ast_node`, `run_sast_scan`, `ingest_heal_queue`, `run_closed_loop`, `list_*` | Private plane (SELFOPT-1701) |
| CLI bridge (this ticket) | `architect-inventory`, `host-parse`, `self-optimize` | Agent shell on private workspace |
| Public Cloud Run | `autonomy-edge` inspection only | Unchanged — **never** these CLIs as edge MCP tools |

Rationale (SELFOPT-1700 §5 / “prefer minimal MCP surface growth”):

1. Closed-loop heal already runs over MCP (`ingest_heal_queue` + `run_closed_loop`).
2. Inventory / host-parse / PGO are analyze adjuncts best invoked as CLI with
   explicit roots, caches, and timeouts.
3. Adding three heavy tools to the daemon would grow the attack surface and
   risk accidental edge exposure — out of scope for this ticket.

Z3 / BMC / decoder gates stay enabled. No SMT/BMC/decoder disable flags.

---

## 2. Topology (Cursor Web)

```text
Cursor Web Agent
        │
        ├─► Public Cloud Run edge (autonomy-edge)     ← inspection only
        │     query_ast_node / run_sast_scan / list_*
        │
        └─► Private soak control plane (SELFOPT-1701)
              MCP: ingest_heal_queue + run_closed_loop + query/SAST
              Shell (this bridge): architect-inventory / host-parse / self-optimize
                    │
                    ▼
              feed findings → ingest_heal_queue → run_closed_loop → list_promote_status
```

Private plane remains the mutation/heal surface. Public Cloud Run stays
`autonomy-edge`. Never set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run.

---

## 3. CLI contracts

All commands run from the private-plane workspace root
(`SYMBOTREE_WORKSPACE`, default: repo checkout). Prefer `--format json`.
Machine-readable contract:
[`deploy/private-plane/mcp-gap-bridge.manifest.json`](../../../deploy/private-plane/mcp-gap-bridge.manifest.json).

### 3.1 `symbotree architect-inventory` (AUTONOMY-1503)

Platform-wide hot-path inventory over the host-parse fixture subset.

```bash
symbotree --format json --cache .symbotree/architect-inventory.db --no-vault \
  architect-inventory --root . --require-dod true
```

| Field | Contract |
|-------|----------|
| Envelope | `{ "command": "architect-inventory", "cache": "...", "inventory": {…} }` |
| `inventory.ticket` | `AUTONOMY-1503` |
| `inventory.schema_version` | `1` |
| `inventory.ok` | `true` when DoD met |
| `inventory.components[]` | Per-crate presence / entrypoint / `root_h_node` |
| `inventory.findings[]` | Path-linked findings (optional `h_node`) |
| `inventory.missing_crates` | Empty when DoD met |

**Agent use:** Run before heal ingest to enumerate first-party crate coverage
and path/`H_node` findings that seed `ingest_heal_queue` items.

### 3.2 `symbotree host-parse` (BOOTSTRAP-701)

Self host-parse of the repo with ERROR-free + parity gates.

```bash
symbotree --format json --cache .symbotree/host-parse.db --no-vault \
  host-parse --root . --parity true --cache-write true
```

| Field | Contract |
|-------|----------|
| Envelope | `{ "command": "host-parse", "cache": "...", "parity": true, "cache_write": true, "report": {…} }` |
| `report.error_free` | `true` |
| `report.parity_ok` | `true` when `--parity true` |
| `report.ok` | `true` on success |
| `report.files` / `report.mapped` | Per-file parity + mapped entities |

**Agent use:** Prove the workspace parses cleanly before / after closed-loop
apply. Long-running on full trees — prefer fixture roots when iterating.

### 3.3 `symbotree self-optimize` (BOOTSTRAP-702)

PGO → Neuro-Symbolic → Pareto → Shadow Graph rewrite. Does **not** disable
Z3/BMC/decoder admission.

```bash
# DoD fixture path (inject inefficient sort):
symbotree --format json --cache .symbotree/self-optimize.db --no-vault \
  self-optimize --inject-inefficient-sort

# Or against bootstrap fixture:
symbotree --format json --cache .symbotree/self-optimize.db --no-vault \
  self-optimize --path samples/bootstrap/inefficient_sort_parser.cpp
```

| Field | Contract |
|-------|----------|
| Envelope | `{ "command": "self-optimize", "cache": "...", "report": {…} }` |
| `report.bottleneck_detected` | `true` on DoD path |
| `report.rewritten` | `true` when Shadow Graph rewrite applied |
| `report.improvement_ratio` / `improvement_pct` | ≥15% DoD on inject path |
| `report.ok` | `true` on success |
| Gates | ENGINE/Z3/BMC/DECODER remain enabled (no disable flags) |

**Agent use:** Optional PGO pass on bootstrap hot paths. Heal iteration
(SELFOPT-1704) does **not** require self-optimize for the minimum loop;
inventory + MCP closed-loop are sufficient.

---

## 4. Cursor Web playbook (alongside MCP closed-loop)

Use private-plane MCP (SELFOPT-1701 stdio bridge) **and** shell CLI in the
same agent turn. Public edge may be used only for inspection (`query_ast_node`
/ `run_sast_scan` on hello.py) — never for gap-bridge CLIs or mutators.

### Step A — Inventory / analyze (CLI + MCP)

1. Shell: `architect-inventory` (contract §3.1) → note findings / components.
2. Optional shell: `host-parse --parity true` on workspace or fixture subset.
3. MCP private: `query_ast_node` / `run_sast_scan` on mount paths
   (SELFOPT-1702: `samples/heal-queue/known_bug.rs`,
   `crates/symbotree-daemon/src/allowlist.rs`).

### Step B — Ingest (MCP private only)

```text
ingest_heal_queue  ← seed from inventory findings and/or heal fixtures
list_heal_queue    ← confirm classified items
```

Public Cloud Run **denies** `ingest_heal_queue` (`-32003`).

### Step C — Heal / verify (MCP private)

```text
run_closed_loop    ← dry-run first; apply sandbox only when ready (SELFOPT-1704)
list_promote_status ← main_untouched / sandbox branch
```

Optional shell after apply: `host-parse --parity true` to re-assert ERROR-free
ingest. Optional `self-optimize` for PGO evidence — not required for the
minimum heal iteration.

### Step D — Never on public edge

- Do **not** expect `architect-inventory` / `host-parse` / `self-optimize` as
  MCP tools on Cloud Run.
- Do **not** set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run.
- Do **not** disable Z3/BMC/decoder gates for any bridge step.

Ready-to-copy agent prompt fragment:

```text
On the private Symbotree MCP plane (stdio bridge → private host):
1) Shell: symbotree architect-inventory --format json (contract: inventory.ok,
   ticket AUTONOMY-1503). Optional: host-parse --parity true; self-optimize
   only for PGO — keep Z3/BMC/decoder gates enabled.
2) MCP: query_ast_node + run_sast_scan on heal fixture + crate path.
3) MCP: ingest_heal_queue → list_heal_queue.
4) MCP: run_closed_loop (dry-run, then apply sandbox) → list_promote_status
   (main_untouched). Never use public Cloud Run for ingest/closed-loop/CLIs.
```

---

## 5. Validation (no live private host required)

```bash
# Structural dry-run (CI / LangGraph):
python3 scripts/smoke_mcp_gap_bridge.py --dry-run
bash scripts/validate_mcp_gap_bridge.sh

# Optional: exercise CLIs when cargo-built binary is on PATH
# (still no private MCP host required):
python3 scripts/smoke_mcp_gap_bridge.py --dry-run --with-cli
```

Dry-run asserts:

1. Playbook + manifest contracts for all three CLIs
2. CLI source still exposes `architect-inventory` / `host-parse` / `self-optimize`
3. MCP catalog / allowlists do **not** add these as edge tools
4. Edge mutator denylist + `autonomy-edge` invariants unchanged
5. Docs forbid disabling Z3/BMC/decoder gates
6. Secret hygiene (no plaintext tokens)

---

## 6. LangGraph

Async node `mcp_gap_bridge` (ticket-gated `SELFOPT-1703`) fans concurrent
checks: playbook docs, CLI/MCP contracts, allowlist/edge invariants, and
offline validate/--dry-run — without requiring a live private host.

---

## 7. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. Cursor env holds `SYMBOTREE_RPC_TOKEN` only for the private MCP bridge.
3. Public edge continues Secret Manager `symbotree-mcp-rpc-token` (CLOUD-1604).
4. Gap-bridge scripts and manifests contain paths/contracts only — no tokens.

---

## 8. Out of scope

- SELFOPT-1704 full heal iteration (end-to-end apply sandbox)
- SELFOPT-1705 / 1706 gates / rc3
- Adding MCP tools for the three CLIs (deferred unless a later ticket requires it)
- Widening public Cloud Run to `all` or `autonomy`
- Disabling Z3/BMC/decoder gates
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Storing secrets in git

---

## 9. Acceptance (DoD)

- [x] Documented Cursor-agent playbook covers architect-inventory / host-parse /
      self-optimize with clear JSON contracts
- [x] Documented how Cursor Web uses the bridge alongside `ingest_heal_queue` /
      `run_closed_loop`
- [x] Prefer minimal MCP surface growth (no new edge tools; private plane stays
      mutation/heal surface)
- [x] Z3/BMC/decoder gates remain enabled
- [x] Public Cloud Run `autonomy-edge` invariants unchanged
- [x] Structural dry-run / validate without live private host
- [x] LangGraph `mcp_gap_bridge` async validation node

---

## 10. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Private plane: [`SELFOPT-1701-private-cursor-mcp-plane.md`](./SELFOPT-1701-private-cursor-mcp-plane.md)
- Source mount: [`SELFOPT-1702-platform-source-mount.md`](./SELFOPT-1702-platform-source-mount.md)
- Remote MCP: [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- Closed-loop: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md)
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Manifest: `deploy/private-plane/mcp-gap-bridge.manifest.json`
- Smoke: `scripts/smoke_mcp_gap_bridge.py`
- Validate: `scripts/validate_mcp_gap_bridge.sh`
- CLI: `crates/symbotree-cli/`, bootstrap: `crates/symbotree-bootstrap/`
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
