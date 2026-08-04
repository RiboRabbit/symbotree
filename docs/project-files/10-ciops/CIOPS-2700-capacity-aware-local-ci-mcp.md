# CIOPS-2700 | Capacity-aware local CI on cinf (MCP)

**Type:** Epic  
**Status:** Complete (CIOPS-2701..2706 implemented)  
**Depends on:** CIOPS-2600 (complete — remote GH Actions MCP preserved, not reopened),
TINF-2500 (act packaging was deferred; owned here), AUTONOMY-1502, CLOUD-1604  
**Owner role:** Principal Architect  

---

## 1. Problem / why now

CIOPS-2600 gives architects MCP control of **remote** GitHub Actions. Operators
still cannot ask the `cinf` Linux MCP session to run CI **locally on that
instance** (via `act`) for `main` or a feature branch, with capacity-safe
concurrency and status/logs over MCP. TINF-2500 explicitly deferred `act`
packaging; this epic owns that gap without reopening CIOPS-2600.

## 2. Scope sentinel

This epic **will NOT**:

- Replace or remove remote GH Actions tools (`dispatch_workflow`, …).
- Package `act` into `tinf` / widen product-repo CI.
- Widen public Cloud Run `autonomy-edge` or set `SYMBOTREE_ALLOW_TOOLS=all`
  on a public endpoint.
- Add a new MCP server / gateway (extend `symbotreed` + `ci-ops` only).
- Write GitHub secrets/variables via API.

## 3. Architecture (v1)

Capacity governor → admit/refuse → workspace sync (`owner/name@ref`) →
`act` supervisor → MCP lifecycle tools. See ticket docs for details.

**Capacity (measured, strict):**

```text
mem_slots = floor(MemAvailable_MiB / MEM_PER_RUN_MiB)
cpu_slots = floor(max(0, online_cpus - RESERVED_CPUS) / CPU_PER_RUN)
raw_capacity = min(mem_slots, cpu_slots)
max_concurrent = max(0, raw_capacity - HEADROOM)  # stay strictly below raw
admit iff active < max_concurrent
```

## 4. Tickets (dependency order)

| ID | Concern | Depends on |
|----|---------|------------|
| **CIOPS-2701** | Capacity governor + epic/catalog scaffolding | CIOPS-2604 |
| **CIOPS-2702** | Allowlisted workspace sync @ ref | CIOPS-2701 |
| **CIOPS-2703** | `act` runner supervisor | CIOPS-2702 |
| **CIOPS-2704** | Local CI MCP tools + allowlist | CIOPS-2703 |
| **CIOPS-2705** | Wire `cinf` session (`act` + env) | CIOPS-2704 |
| **CIOPS-2706** | Smoke + LangGraph validate | CIOPS-2705 |

## 5. Definition of Done (epic)

1. `get_local_ci_capacity` / admit path report measured capacity; starts refuse
   when `active >= max_concurrent` with a capacity snapshot.
2. Client can start local CI for allowlisted `repo` + `ref` (`main` or branch)
   and query status/logs/cancel over MCP.
3. Runner is local `act` on the instance (missing `act` → structured error;
   never silent fallback to remote Actions).
4. `ci-ops` preset includes local tools; `autonomy-edge` denies them.
5. `cinf` session installs/configures local CI env; smoke evidence recorded.
6. Catalog phase 16 `next_open()` is `None` when all tickets are `implemented`.
7. Prior CIOPS-2600 remote Actions tools remain intact.

---

**Status:** Complete — tickets CIOPS-2701..2706 implemented.
