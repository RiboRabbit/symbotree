# MCPOPS-3000 | MCP-native find → heal → verify on tinf

**Type:** Epic  
**Status:** Active (next: MCPOPS-3005)  
**Depends on:** TINF-2500 complete; CTXPACK-2200 complete  
**Owner role:** Principal Architect  

**Plane:** **tinf only**. cinf / local act CI (CIOPS-2600..2900) is
**discontinued** — see `docs/project-files/10-ciops/DISCONTINUED.md`.

---

## 1. Problem / why now

Live MCP on the private plane (**tinf**) still shows idle autonomy surfaces:

| Probe | Result |
|-------|--------|
| `list_heal_queue` | **MCPOPS-3003:** samples + known-bug ingest → 9 items on tinf |
| `list_promote_status` | **MCPOPS-3003:** durable dry-run status (`main_untouched=true`) |
| `list_probe_targets` / telemetry | **MCPOPS-3004:** hard unavailable when `bpftime_available=false` (`live=false`) |

Agents can inspect via MCP but cannot close find → heal → verify with durable
artifacts. Product CI is CircleCI (not local act).

## 2. Scope sentinel

- Live plane is **tinf** (`symbotree-private-plane`). No cinf work.
- Does **not** reopen CIOPS-2600..2900 or local `run_local_ci` green-path work.
- Does **not** open CTXPACK-2300 (dense PageRank) or CTXPACK-2400 (surgery).
- Does **not** widen `autonomy-edge` or set `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints.
- Every open ticket DoD is **MCP-attested** on tinf (tool replies / artifacts).

## 3. Tickets

| ID | Status | Concern |
|----|--------|---------|
| **MCPOPS-3001** | cancelled | Local CI → heal ingest (cinf path retired) |
| **MCPOPS-3002** | cancelled | Local act CI green on cinf (retired) |
| **MCPOPS-3003** | implemented | Closed-loop dry_run → promote status on **tinf** |
| **MCPOPS-3004** | implemented | Probe/telemetry honesty on **tinf** |
| **MCPOPS-3005** | pending | Catalog + LangGraph MCP evidence gate / epic close |

## 4. Definition of Done (epic)

1. ~~`run_closed_loop` dry_run + promote status artifact exist on **tinf**.~~ (**MCPOPS-3003**)
2. ~~Probe tools either work or hard-declare unavailable (no false live) on **tinf**.~~ (**MCPOPS-3004**)
3. `catalog.next_open()` advances ~~3003~~ → ~~3004~~ → 3005 → **None** (3001/3002 cancelled).
