# MCPOPS-3004 | Probe and telemetry honesty on tinf

**Type:** Implementation + validation  
**Status:** Implemented  
**Epic:** MCPOPS-3000  
**Depends on:** TINF-2501  
**Owner role:** Principal Architect  
**Plane:** **tinf only** (`symbotree-private-plane`)

---

## 1. Goal

When `bpftime_available` is false, probe/telemetry MCP tools must **hard-declare**
that they are not a live probe plane — no false-live empty ring / healthy session
that agents could mistake for real bpftime attach.

Acceptable outcomes:

1. Real bpftime CLI path is live (`live=true`), **or**
2. Hard unavailable contract: top-level `live=false`, `unavailable=true`,
   `bpftime_available=false`, and an explicit `detail` string.

Structural discovery and userspace attach **plans** may still succeed with
`live=false`.

---

## 2. Code contract (landed)

Probe/telemetry MCP replies from `platform.rs` merge honesty fields via
`with_probe_honesty`:

| Field | Meaning |
|-------|---------|
| `bpftime_available` | bpftime CLI detected |
| `live` | same as `bpftime_available` (live eBPF/bpftime plane) |
| `unavailable` | `!live` |
| `backend` | `userspace_engine` or `bpftime_cli` |
| `detail` | human-readable contract string |

`ProbeSessionSnapshot` also carries `live` / `unavailable` so nested `session`
cannot look live when bpftime is absent.

Covered tools: `list_probe_targets`, `attach_bpftime_probes`,
`detach_bpftime_probes`, `trace_object_staleness`, `list_stale_objects`,
`drain_probe_telemetry`, `list_telemetry_events`, `attach_usdt_probes`.

Daemon proof: `mcpops_3004_probe_telemetry_honesty_when_bpftime_unavailable`
in `crates/symbotree-daemon/tests/daemon_rpc.rs`.

---

## 3. MCP attestation on tinf (measured)

Server: `symbotree-private-plane`. Workdir `root: "."`.

| Tool | Measured |
|------|----------|
| `list_probe_targets` | `session.bpftime_available=false`, empty attachments |
| `list_telemetry_events` | empty ring, `ok=true` |

Pre-redeploy tinf daemon (before this ticket’s binary) nested
`bpftime_available` only under `session` and lacked top-level `live` /
`unavailable` — that false-live shape is what this ticket fixes. After tinf
rebuilds from this commit, the same calls emit the honesty fields.

Redacted evidence:
[`MCPOPS-3004-tinf-evidence.json`](./MCPOPS-3004-tinf-evidence.json)

---

## 4. Invariants

- Live plane is **tinf**; cinf / local act CI remains discontinued.
- Public `autonomy-edge` allowlist unchanged.
- Do not claim live probes when `bpftime_available=false`.
- Installing live bpftime on the tinf host is **out of scope** here — tracked
  as epic **TINF-3100** (`docs/project-files/12-livebpf/`).

---

## 5. Definition of Done

- [x] Honesty fields on probe/telemetry MCP replies
- [x] Session snapshot carries `live` / `unavailable`
- [x] Daemon test covers unavailable contract
- [x] tinf measured `bpftime_available=false` documented
- [x] Catalog marks MCPOPS-3004 implemented; `next_open` → MCPOPS-3005
- [x] Successor epic TINF-3100 opened for host install (not this ticket)
