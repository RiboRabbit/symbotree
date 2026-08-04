# MCPOPS-3000 | MCP-native find → heal → verify on cinf

**Type:** Epic  
**Status:** Active (MCPOPS-3001)  
**Depends on:** CIOPS-2900 complete; CTXPACK-2200 complete (catalog was empty)  
**Owner role:** Principal Architect  

---

## 1. Problem / why now

Catalog `next_open()` was **None**. Live MCP on the private plane showed:

| Probe | Result |
|-------|--------|
| `list_heal_queue` | 0 items |
| `list_promote_status` | missing promote-status artifact |
| `list_local_ci_runs` | last `lci-*` **failed** while GitHub `ci.yml` on main is green |
| `list_probe_targets` / telemetry | bpftime unavailable; empty ring |

Agents could see failures via MCP but could not turn them into durable heal-queue
signal without hand-written `ci_report` JSON. Closed-loop and promote stay idle.

## 2. Scope sentinel

- Does **not** open CTXPACK-2300 (dense PageRank) or CTXPACK-2400 (surgery).
- Does **not** widen `autonomy-edge` or set `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints.
- Does **not** rewrite product `ci.yml` job filters.
- Every ticket DoD is **MCP-attested** (run_id / queue ids / tool replies).

## 3. Tickets

| ID | Concern |
|----|---------|
| **MCPOPS-3001** | Bridge failed local CI → `ingest_heal_queue` / heal queue |
| **MCPOPS-3002** | Local act CI green path on cinf (env parity) |
| **MCPOPS-3003** | Closed-loop dry_run → promote status |
| **MCPOPS-3004** | Probe/telemetry honesty (`bpftime_available`) |
| **MCPOPS-3005** | Catalog + LangGraph MCP evidence gate / epic close |

## 4. Definition of Done (epic)

1. Failed `run_local_ci` runs ingest into heal queue via MCP (`local_ci_run_id`).
2. Local act CI reaches a measured green (or documented act-only skip) via MCP.
3. `run_closed_loop` dry_run + promote status artifact exist on the plane.
4. Probe tools either work or hard-declare unavailable (no false live).
5. `catalog.next_open()` advances 3001 → … → **None**.
