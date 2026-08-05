# TINF-3100 | Live bpftime on tinf

**Type:** Epic  
**Status:** Complete  
**Depends on:** TINF-2501 (session host), SETUP-004 (bootstrap scripts),
INSTRUMENT-601 (probe engine), MCPOPS-3004 (honesty contract when unavailable)  
**Owner role:** Principal Architect  

**Plane:** **tinf only** (`symbotree-private-plane`).  
cinf / local act CI remains discontinued.

---

## 1. Problem / why now

Probe/telemetry MCP tools are **implemented in product code** (INSTRUMENT-601..604,
SETUP-004 bootstrap). On the live private plane they still report
`bpftime_available=false` / `live=false` because the **tinf session host never
installs the bpftime CLI + agent**.

MCPOPS-3004 correctly hard-declared that honesty contract and closed MCPOPS-3000.
There was **no ticket** to flip the plane from unavailable → live. This epic is
that ticket family.

| Surface | State today |
|---------|-------------|
| `scripts/bootstrap_bpftime.sh` / Dev Container | Builds `~/.bpftime` (SETUP-004) |
| `BpftimeEngine::locate_bpftime` / `ProbeManager` | Detects CLI → `live=true` |
| tinf `n1.yml` | Builds daemon only — **no bpftime install** |
| MCPOPS-3004 evidence | Measured `bpftime_available=false` on tinf |

## 2. Verdict

Install and wire **live bpftime** on the ephemeral tinf session host so that
after daemon boot, probe MCP tools report:

- `bpftime_available=true`
- `live=true`
- `unavailable=false`
- `backend=bpftime_cli` (when the CLI path is used)

Keep the MCPOPS-3004 honesty fields for hosts where the CLI is absent.
Do **not** claim live probes on public Cloud Run.

## 3. Scope sentinel

- Live plane is **tinf**. Infra workflow mirror:
  `docs/project-files/09-tinf/n1.yml` → apply to the infra repo only.
- Product-repo CI (CircleCI) stays untouched — no bpftime job on every PR.
- Public `autonomy-edge` allowlist unchanged; never
  `SYMBOTREE_ALLOW_TOOLS=all` on the public edge.
- Does **not** reopen CIOPS-2600..2900 / cinf / `run_local_ci`.
- Does **not** weaken MCPOPS-3004 honesty when CLI is missing.
- Rootless / dry-run attach is acceptable where GHA privileges block inject;
  **DoD requires CLI detection + live honesty fields**, not kernel uprobe parity.

## 4. Tickets

| ID | Status | Concern |
|----|--------|---------|
| **TINF-3101** | implemented | Host deps + bpftime bootstrap in `n1.yml` |
| **TINF-3102** | implemented | Daemon env (`PATH`, `SYMBOTREE_BPFTIME_HOME`) + boot smoke |
| **TINF-3103** | implemented | MCP-attested live probes on tinf (evidence JSON) |
| **TINF-3104** | implemented | Catalog + LangGraph evidence gate / epic close |

## 5. Architecture notes

### 5.1 Install path (reuse SETUP-004)

Prefer the existing product scripts rather than a one-off recipe:

1. Checkout source with `third_party/bpftime` submodule (depth 1).
2. Install build deps on the runner (`cmake`, `g++`, `libelf-dev`,
   `libboost-all-dev`, LLVM/Clang as required by upstream).
3. Run `scripts/bootstrap_bpftime.sh` → artifacts under
   `${SYMBOTREE_BPFTIME_HOME:-$HOME/.bpftime}` (`bpftime` CLI +
   `libbpftime-agent.so`).
4. Cache aggressively (bpftime build tree + `~/.bpftime`) — full cmake on every
   dispatch is too slow for a 360m hold session.

### 5.2 Detection contract (already landed)

`locate_bpftime` checks `SYMBOTREE_BPFTIME_HOME`, then `PATH`. Daemon must inherit
both before listen. MCPOPS-3004 honesty fields flip automatically when the CLI
is present.

### 5.3 Attestation

DoD for the epic is **MCP-attested on tinf**, same discipline as MCPOPS-3003/3004:

1. `list_probe_targets` → `live=true`, `bpftime_available=true`
2. `attach_bpftime_probes` (fixture / high-risk sample) → non-false-live reply
3. Redacted evidence JSON under this folder

## 6. Definition of Done (epic)

1. tinf `n1.yml` bootstraps bpftime before daemon start (TINF-3101/3102).
2. Live MCP session reports `bpftime_available=true` / `live=true` (TINF-3103).
3. Catalog marks TINF-3101..3104 done; `catalog.next_open(20)` is `None`
   (TINF-3104). Phase 19 / MCPOPS-3000 remains closed.

## 7. Out of scope

- Shipping bpftime inside the public Cloud Run image.
- Replacing userspace engine fallbacks in unit tests.
- Kernel-level uprobe / privileged attach guarantees on GitHub-hosted runners.
- Opening CTXPACK-2300/2400.
