# TINF-3103 | MCP-attested live probes on tinf

**Type:** Implementation + validation  
**Status:** Pending  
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

| Field | Required |
|-------|----------|
| `bpftime_available` | `true` |
| `live` | `true` |
| `unavailable` | `false` |
| `backend` | `bpftime_cli` (preferred) or documented live userspace path if CLI-backed engine still labels differently — must not be the unavailable honesty string |

Covered tools (sample + attach path):

- `list_probe_targets`
- `attach_bpftime_probes` / `detach_bpftime_probes` (fixture or high-risk sample)
- Optionally `list_telemetry_events` / `drain_probe_telemetry` if attach emits

Rootless / dry-run attach limitations on GitHub-hosted runners are acceptable
**only if** honesty fields stay live and attach replies are not the
MCPOPS-3004 unavailable shape.

## 3. Evidence

Write redacted MCP attestation to:

[`TINF-3103-tinf-evidence.json`](./TINF-3103-tinf-evidence.json)

(no tokens, no Tailscale IPs beyond redaction, no secret names with values).

## 4. Invariants

- Do not weaken MCPOPS-3004 for CLI-absent hosts.
- Do not reopen cinf / local act CI.
- Public edge allowlist unchanged.

## 5. Definition of Done

- [ ] tinf MCP measurement shows `live=true` / `bpftime_available=true`
- [ ] Evidence JSON landed under `12-livebpf/`
- [ ] Catalog marks TINF-3103 `implemented`; `next_open` → TINF-3104
