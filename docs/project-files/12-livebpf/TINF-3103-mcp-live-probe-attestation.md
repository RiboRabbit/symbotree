# TINF-3103 | MCP-attested live probes on tinf

**Type:** Implementation + validation  
**Status:** Implemented  
**Epic:** TINF-3100  
**Depends on:** TINF-3102, MCPOPS-3004  
**Owner role:** Principal Architect  
**Plane:** **tinf only** (`symbotree-private-plane`)

---

## 1. Goal

Prove on a live tinf session that probe/telemetry MCP tools are **live**, not
merely honest-unavailable.

This is the inverse measurement of MCPOPS-3004: same tools, opposite contract
shape when the CLI is installed.

## 2. Acceptable live contract

| Field | Required | Measured |
|-------|----------|----------|
| `bpftime_available` | `true` | `true` |
| `live` | `true` | `true` |
| `unavailable` | `false` | `false` |
| `backend` | live path (not unavailable honesty) | `userspace_engine` with detail *"bpftime CLI available; probe plane live"* |

## 3. Evidence

[`TINF-3103-tinf-evidence.json`](./TINF-3103-tinf-evidence.json)

Sources:

1. **Desktop/Cloud MCP** (`symbotree-private-plane`): `list_probe_targets`,
   `attach_bpftime_probes` (2 selective malloc/free probes on
   `samples/bpftime/victim`), `list_telemetry_events`, `detach_bpftime_probes`.
2. **tinf GHA runner** pre-Tailscale localhost MCP (workflow step + artifact),
   run https://github.com/RiboRabbit/tinf/actions/runs/31043216528
   (infra commit `24d8630`).

## 4. Workflow change

`n1.yml` adds **MCP live probe attestation (TINF-3103)** after daemon release
build and before Tailscale: short-lived `127.0.0.1` MCP, assert `live=true`,
upload `tinf-3103-tinf-evidence` artifact. Applied to tinf.

## 5. Invariants

- Do not weaken MCPOPS-3004 for CLI-absent hosts.
- Do not reopen cinf / local act CI.
- Public edge allowlist unchanged.

## 6. Definition of Done

- [x] tinf MCP measurement shows `live=true` / `bpftime_available=true`
- [x] Evidence JSON landed under `12-livebpf/`
- [x] Catalog marks TINF-3103 `implemented`; `next_open` → TINF-3104
