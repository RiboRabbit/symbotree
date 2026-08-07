# CLOUD-1609 | Workspace FS session protocol + PathResolver (Option B)

**Type:** Implementation ticket (Phase 3 of E4 — closes Phase 28)  
**Status:** Implemented  
**Epic:** CLOUD-1600 E4 / WORLD ultimate epoch E4  
**Priority:** 144  
**Depends on:** CLOUD-1608, CLOUD-1610  

---

## 1. Intent

Activate `FsIdentity::Session` when `SYMBOTREE_WORKSPACE_SESSION` is set:
remote private-plane PathResolver opens agent `/workspace` bytes via a
`workspace.fs.{stat,read,write,list}` side channel multiplexed by
`scripts/cursor_remote_mcp.py`. Honest stamp only — never pretend-local on
`plane_split`. CLOUD-1610 refuse-on-split policy stays intact. Public edge
unchanged.

## 2. DoD

| # | Criterion | Status |
|---|-----------|--------|
| 1 | `workspace.fs.{stat,read,write,list}` RPC on daemon `/rpc` | Done |
| 2 | `PathResolver` when `SYMBOTREE_WORKSPACE_SESSION` set; stamp `fs_identity=session` | Done |
| 3 | Write allowlist `.symbotree/**` + `artifacts/**`; deny `crates/**`, `agents/**`, `.git/**` | Done |
| 4 | Byte budget = 32 000 (aligned with 8000-token clamp); refuse whole-tree lists | Done |
| 5 | Bridge multiplex: stage agent paths before `tools/call`, drain pending writes after | Done |
| 6 | Unit: path rewrite + allow/deny; smoke dry-run + local session round-trip | Done |
| 7 | Catalog: CLOUD-1609 implemented; `next_open(28)` → None (E4 closed) | Done |
| 8 | Edge unchanged; CLOUD-1610 policy untouched | Invariant |

## 3. Protocol

```text
Agent (/workspace)                         Plane host
  cursor_remote_mcp.py ──HTTPS /rpc──►  symbotreed
         │  workspace.fs.read (stage)        │
         │  tools/call (pack/heal/…)         │ PathResolver → session mirror
         │  workspace.fs.write drain=true    │
         └──── apply .symbotree/** ──────────┘
```

| Method | Bridge role |
|--------|-------------|
| `workspace.fs.stat` | Upsert metadata / query session cache |
| `workspace.fs.read` | Stage agent file bytes into session cache (or read cache) |
| `workspace.fs.write` | Plane-initiated allowlisted write; `drain=true` returns pending for agent apply |
| `workspace.fs.list` | Stage/list subdirectory; refuse `""` / `.` / `/`; `pending=true` drains writes |

Activation (both sides — **required**; session mode does not fall through to
plane OS paths for missing keys):

```bash
export SYMBOTREE_WORKSPACE_SESSION="agent-$(uuidgen)"
# Daemon: same env (n1 cold hatch sets n1-${GITHUB_RUN_ID} automatically).
# Bridge: scripts/cursor_remote_mcp.py multiplexes automatically when this env
# is set (see `.cursor/mcp.json` → symbotree-private-plane).
# Bare HTTP MCP URL configs skip staging — do not enable session on the daemon
# unless the client uses this bridge.
```

## 4. Operator usage

Prefer **Option A** (`symbotree-local`) for everyday pack/queue. Use Option B
only when sticky probes need live remote `/workspace` bytes.

```bash
# Structural / unit gate
bash scripts/validate_cloud_1609_session_fs.sh

# Dry-run smoke (no live remote)
python3 scripts/smoke_cloud_1609_session_fs.py --dry-run

# Local session round-trip (starts temporary symbotreed --listen)
python3 scripts/smoke_cloud_1609_session_fs.py --cold-path
```

## 5. Out of scope

- Widening `AUTONOMY_EDGE_TOOLS` / `pack_context` on autonomy-edge  
- NFS/sync Option C/D as product default  
- Sticky auto-git-pull of uncommitted `/workspace`  
- Reopening CLOUD-1610 / STREAM-302 / pack_context schema  

## 6. Evidence

See `CLOUD-1609-session-fs-evidence.json`.
