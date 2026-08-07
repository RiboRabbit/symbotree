# CLOUD-1607 | Workspace FS Bridge ADR (agent ↔ remote MCP plane)

**Type:** Architecture Decision Record  
**Status:** Accepted  
**Epic:** CLOUD-1600 E4 (workspace FS identity) / WORLD ultimate epoch E4  
**Depends on:** CLOUD-1601 (D2/D3), SELFOPT-1701 (private plane), SELFOPT-1702 (source-mount verify), CTXPACK-1802 (local stdio bridge), WORLD-3300 E0 Complete  
**Owner role:** Principal Architect  
**Discovered by:** PLATOPT-3203 / PLATOPT-3204 (FS split in evidence)  
**Accepted:** WORLD-3306 close → explicit product ask to open E4 (Phase 28)

---

## 1. Problem (observed)

Cloud Agents talk to `symbotree-private-plane` over HTTP (`cursor_remote_mcp.py`).
That daemon runs on a **different host** than the agent VM:

| Actor | Typical root | Sees |
|-------|--------------|------|
| Cloud Agent shell / editor | `/workspace` | Agent checkout, agent-written files |
| Private-plane `symbotreed` | e.g. `/home/runner/work/…/work` | Plane checkout, plane `.symbotree/` |

**Same relative path ≠ same file.** PLATOPT evidence:

- Agent-built binaries / mid-session JSONL **not visible** on the plane (3203).
- Plane queue / sandbox / promote-status land under plane `.symbotree/`; agent must **snapshot** into `docs/` (3204).
- `root=/workspace` on MCP failed fixture lookups; `root="."` used the plane’s native tree.

SELFOPT-1702 “source mount” only **verifies** that the plane host has a checkout
(`prepare_private_plane_source_mount.sh`). It does **not** bind the agent’s
`/workspace` into the plane. CLOUD-1601 D2 keeps public Cloud Run slim; D3 keeps
probes off Cloud Run — neither defines an agent↔plane FS identity.

---

## 2. Goal

**Every MCP tool path argument (`path`, `paths`, `queue`, `root`, `binary`,
`sandbox_dir`, …) must resolve against the agent’s workspace files** — even when
the daemon process runs elsewhere — with:

1. Read of agent-local sources mid-session (no “commit so the plane can see it”).
2. Write-back of plane durable side effects (queues, promote-status, sandbox
   artifacts) into the agent workspace (gitignored `.symbotree/` OK).
3. **No** widening of public Cloud Run `autonomy-edge` / `SYMBOTREE_ALLOW_TOOLS=all`.
4. Explicit honesty when a capability cannot share FS (e.g. privileged bpftime
   only on a probe host).

Non-goal: putting the full monorepo + surgery surface on public Cloud Run.

---

## 3. Decision drivers

| Driver | Constraint |
|--------|------------|
| Security | Private plane may mutate (closed-loop / surgery under `all`); must not expose that on the public edge |
| Correctness | Surgery / heal / pack_context must hash the bytes the agent is editing |
| Latency | Interactive MCP; avoid multi-GB rsync on every tool call |
| Ops | Cloud Agent disks are ephemeral; plane hosts may be GCE / Actions / soak VMs |
| Honesty | Prefer co-located daemon when FS identity is required; never pretend remote saw local bytes |

---

## 4. Architecture options

### Option A — Co-locate daemon on the agent VM (preferred default)

```text
Cursor Cloud Agent (/workspace)
        │ stdio
        ▼
scripts/cursor_local_mcp.py  →  symbotreed (cwd=/workspace, --allow-tools autonomy|all)
        │
        └─ all path args → agent FS
```

- **Already built:** CTXPACK-1802 / `.cursor/mcp.json` `symbotree-local`.
- **Pros:** Perfect FS identity; zero sync; R1–R7 pack_context natural.
- **Cons:** Needs `symbotreed` binary in the environment image; privileged
  bpftime may still need a separate probe host (honesty split OK).
- **Fit:** Primary path for PLATOPT inventory / ingest / closed-loop when
  probes are not required, or when agent image includes bpftime.

### Option B — Workspace session bridge (remote daemon + agent-side FS proxy)

```text
Agent (/workspace)                         Plane host
  cursor_remote_mcp.py ──HTTPS RPC──►  symbotreed
         ▲                                │
         │  FS-RPC side channel           │ on path open:
         └──── get/put/list/stat ─────────┘ rewrite via session
```

New thin **workspace-fs** channel (not new heal tools):

| Call | Semantics |
|------|-----------|
| `ws_stat(path)` | Agent answers with size/mtime/hash |
| `ws_read(path, off, len)` | Agent streams bytes (budget-capped) |
| `ws_write(path, bytes)` | Agent writes only under allowlisted prefixes (`.symbotree/`, `samples/`, never `crates/` by default for writes from plane) |
| `ws_list(prefix)` | Directory listing |

Daemon `PathResolver` for MCP tools: if `SYMBOTREE_WORKSPACE_SESSION=…` is set,
relative paths go through the session instead of local `fs::read`.

- **Pros:** Keeps heavy / probe-capable plane remote; still correct bytes.
- **Cons:** New protocol surface; latency; must clamp budgets (align with
  platform response budget); write allowlist critical.
- **Fit:** When plane must stay on GCE/tinf for bpftime but agent edits live
  in Cursor Cloud.

### Option C — Bidirectional sync volume (operational)

Pre/post tool hook: `rsync` / snapshot sync of allowlisted trees between agent
`/workspace` and plane `SYMBOTREE_WORKSPACE`.

- **Pros:** Minimal daemon code change; reuses SELFOPT-1702 path contracts.
- **Cons:** Stale mid-session; races; large trees; write-back of sandbox messy.
- **Fit:** Stopgap only; not DoD for MCP-strict campaigns.

### Option D — Shared network FS (NFS/FUSE/bind across hosts)

Mount agent disk on plane (or reverse).

- **Pros:** Transparent `open(2)`.
- **Cons:** Cloud Agent ephemeral disks rarely exportable; ops/security hard;
  not portable across Cursor Cloud tenants.
- **Fit:** Reject for product default; optional for single-tenant soak lab.

---

## 5. Recommended plan (phased)

### Phase 0 — Make the split first-class (docs + honesty) — **this ADR**

1. Document: remote private plane ≠ agent FS; SELFOPT-1702 ≠ agent bridge.
2. Agent playbook: prefer `symbotree-local` when mutating or reading
   agent-authored files; use remote plane when probes/capabilities require it;
   **say so once** when FS identity is unavailable (same honesty as MCPOPS-3004).
3. Evidence convention (already used): plane-side artifacts → redacted snapshots
   under `docs/project-files/…` when write-back is missing.

### Phase 1 — Environment: local daemon always available on Cloud Agents

| Work | Detail |
|------|--------|
| Env image | Ship `symbotreed` (+ optional bpftime) in Cursor environment / `environment.json` install |
| MCP config | Default-on `symbotree-local` with `--workspace ${workspaceFolder}` and `--allow-tools autonomy` (gate `all` like start script) |
| Routing policy | Orchestrator / prompt packs: **local for pack/queue/closed-loop against workspace**; remote only when `list_probe_targets` / attach needs tinf |
| Smoke | `scripts/smoke_cursor_local_mcp.py` + LangGraph node asserting `cwd` files round-trip |

**Exit:** PLATOPT-style campaigns can run closed-loop with queues visible under
agent `.symbotree/` without plane FS gymnastics.

### Phase 2 — Workspace session bridge (for remote-capable plane)

| Work | Detail |
|------|--------|
| Protocol | JSON-RPC or MCP resource notifications: `workspace.fs.{stat,read,write,list}` with token + session id |
| Daemon | `WorkspaceFsBackend` behind existing `platform.rs` path opens; feature-flagged |
| Bridge | `cursor_remote_mcp.py` multiplexes tool calls + FS callbacks to the agent process (stdio side) |
| Allowlists | **Read:** repo-relative, secret-masked (CACHE-203). **Write:** `.symbotree/**`, optional `artifacts/**`; deny `crates/**`, `agents/**`, `.git/**` from plane-initiated writes unless explicit surgery intent already admitted |
| Budgets | Max bytes/call aligned with response budget clamp; refuse whole-tree lists |
| Tests | Unit: path rewrite; integration: agent writes file → remote `pack_context` sees it; remote closed-loop writes queue → agent lists `.symbotree/` |

**Exit:** Remote `all` plane (probes) can still operate on agent-local sources
without committing mid-session artifacts.

### Phase 3 — Policy + catalog gate (CLOUD-1610 done)

| Work | Detail |
|------|--------|
| Policy artifact | Extend PLATOPT-3205 (blast-radius) with `fs_identity: local \| session \| split` and refuse campaign apply when required identity is `split` — **implemented** |
| Evidence field | Campaign JSON must record `fs_identity` + `plane_root_redacted` — **implemented** (`record_fs_identity_evidence`) |
| Catalog | CLOUD-1610 implemented; `next_open(28)` → CLOUD-1609 (then None after 1609); public edge unchanged |

---

## 6. Path resolution contract (normative)

```text
resolve(path, ctx):
  if path is absolute AND under ctx.workspace_root → ok
  if path is relative → join(ctx.workspace_root, path)
  if ctx.fs_backend == Local       → OS filesystem at workspace_root
  if ctx.fs_backend == Session     → workspace.fs.* RPC to agent session
  if ctx.fs_backend == PlaneOnly   → OS filesystem at plane checkout
       AND tool reply MUST set fs_identity="plane_split"
       AND agents MUST NOT claim agent-local bytes were read/written
```

`workspace_root` for Cloud Agents is `/workspace` (or `SYMBOTREE_WORKSPACE`).
MCP `root` / `queue` defaults must not silently pick plane CWD when a session
is attached.

---

## 7. Threat model (delta)

| Threat | Mitigation |
|--------|------------|
| Remote plane overwrites agent `crates/` | Write allowlist; surgery only via admitted intents; never wholesale tree write |
| Session token theft → FS read of secrets | Reuse RPC bearer; CACHE-203 mask; short-lived session id; no home-dir escape |
| Public edge gains FS bridge | Bridge only on private plane + local stdio; **never** on autonomy-edge |
| Agent believes plane saw local file | Require `fs_identity` in tool replies when backend ≠ Local |
| Large file DoS via ws_read | Byte budget + path denylist (`.git`, `target/`, binaries above cap) |

---

## 8. What we will not do

- Widen `AUTONOMY_EDGE_TOOLS` or set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run.
- Treat SELFOPT-1702 prepare script as an agent↔plane sync.
- Rely on “commit then re-ingest” as the primary bridge (PLATOPT workaround only).
- Mount agent home directories or absolute host paths into the plane.

---

## 9. Ticket sketch (implementation follow-ons)

| ID (proposed) | Title | Phase |
|---------------|-------|-------|
| **CLOUD-1607** | This ADR + honesty / playbook updates | 0 (done) |
| **CLOUD-1608** | Cloud Agent env: ship `symbotreed` + default `symbotree-local` | 1 (done) |
| **CLOUD-1610** | PLATOPT-3205 policy: refuse apply on `plane_split` when required | 2 (done) |
| **CLOUD-1609** | Workspace FS session protocol + remote PathResolver | 3 (done) |

Preferred sequence after Phase 0: **1608 → 1610 → 1609** (policy before session RPC).

PLATOPT-3205 (blast-radius governor) consumes `fs_identity` rather than
re-litigating mount topology (CLOUD-1610). Phase 28 / E4 is closed when 1609
lands (`next_open(28)` None).

---

## 10. Immediate operator guidance (until Phase 1 lands)

1. For **pack_context / queue / closed-loop** against files you just wrote: use
   **`symbotree-local`** (start private plane on the agent with
   `scripts/start_private_mcp_plane.sh` if needed), not the remote plane.
2. For **live bpftime** only available on tinf/GCE: keep remote plane; push
   required fixtures via committed `samples/` or explicit sync; snapshot plane
   `.symbotree/` outputs into docs evidence (PLATOPT pattern).
3. Always record in evidence: `plane_preset`, `fs_identity`
   (`local` \| `plane_split` \| `session`), and whether queues were
   agent-visible.

---

## 11. References

- CLOUD-1601 ADR D2/D3 — edge vs soak topology  
- SELFOPT-1701 — private Cursor MCP plane  
- SELFOPT-1702 — source-mount **verify** (not agent bridge)  
- SELFOPT-1703 — CLI gap bridge (tool surface, not FS)  
- CTXPACK-1802 — local stdio MCP / pack_context default-on  
- PLATOPT-3203-probe-evidence.json — agent-local bin / JSONL invisible on plane  
- PLATOPT-3204-campaign-evidence.json — plane FS root distinct; snapshot pattern  
- `scripts/cursor_local_mcp.py`, `scripts/cursor_remote_mcp.py`  
- `deploy/private-plane/source-mount.manifest.json`
