# CLOUD-1600 / E4 — Workspace FS Identity (agent ↔ remote MCP plane)

**Type:** Epic (product-asked successor to WORLD-3300 E0; WORLD ultimate epoch **E4**)  
**Status:** Complete (CLOUD-1607..1610 closed; `next_open(28)` None)  
**Phase:** 28  
**Depends on:** CLOUD-1601..1606, SELFOPT-1701/1702, TINF-3200 (sticky git-ref), WORLD-3300 E0 Complete  
**Outcomes:** Make MCP path resolution honest: agent `/workspace` bytes are what
`pack_context` / heal / closed-loop hash when identity is required — without
widening public `autonomy-edge`.

> **Product ask:** Explicit architect request after WORLD-3300 close. Do **not**
> invent Phase 28 without this ask. E1/E2/E3/E5/E6 remain parked.

---

## 1. Problem

Remote private-plane daemon CWD ≠ Cloud Agent `/workspace`. Same relative path
is **not** the same file. SELFOPT-1702 only verifies the plane has *a* checkout;
TINF sticky refresh tracks **git refs**, not uncommitted agent edits.

## 2. Architecture (ADR)

Canonical ADR:
[`CLOUD-1607-workspace-fs-bridge-adr.md`](./CLOUD-1607-workspace-fs-bridge-adr.md)

| Option | Role |
|--------|------|
| **A Co-locate** (`symbotree-local`) | Preferred default — perfect identity (**CLOUD-1608 done**) |
| **B Session FS-RPC** | Remote plane + agent byte proxy (CLOUD-1609) |
| **C Sync / D NFS** | Stopgap / reject for product default |

## 3. Ticket plan

| ID | Title | Status | Phase |
|----|-------|--------|-------|
| **CLOUD-1607** | ADR Accepted + honesty playbook + `fs_identity` contract | implemented | 0 |
| **CLOUD-1608** | Co-locate: env/local daemon + `fs_identity=local` stamp | implemented | 1 |
| **CLOUD-1610** | Policy: refuse apply when required identity is `split` | implemented | 2 |
| **CLOUD-1609** | Workspace FS session protocol + PathResolver | implemented | 3 |

**Sequence note:** **1610 before 1609** (done). Policy pays off as soon as identity
is stamped; session RPC is only needed when sticky probes need live remote
`/workspace` bytes. E4 / Phase 28 is **closed** (`next_open(28)` None).

## 4. Wire contract (normative)

Every MCP tool reply (post-dispatch) carries:

```json
{
  "fs_identity": "local | plane_split | session",
  "plane_root_redacted": "…/tail/components",
  "agent_workspace_redacted": "…/optional",
  "fs_identity_detection": "env_override | …"
}
```

Override: `SYMBOTREE_FS_IDENTITY`. Agent marker: `SYMBOTREE_AGENT_WORKSPACE`.
Session: `SYMBOTREE_WORKSPACE_SESSION` → `fs_identity=session` (CLOUD-1609).

## 5. Hard denies

- No `AUTONOMY_EDGE_TOOLS` widen / `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run  
- No pretend remote saw local bytes  
- No sticky auto-git-pull of uncommitted `/workspace`  
- No E1 weight learning / E5 auto-clinic in this epic  

## 6. Operator guidance

1. Mutating or packing agent-authored files → prefer **`symbotree-local`** (env
   install: `bash scripts/cursor_cloud_install.sh`; start:
   `bash scripts/cursor_cloud_start.sh`) — Option A  

2. Live bpftime on sticky + live agent bytes → set
   `SYMBOTREE_WORKSPACE_SESSION` on bridge + daemon (Option B / CLOUD-1609)  
3. Always record `fs_identity` in campaign / world evidence JSON  
4. **CLOUD-1610:** before apply / closed-loop promote needing local bytes, pass
   MCP `fs_identity` into `evaluate_apply` / `run_closed_loop_preflight` — refuse
   on `plane_split` or missing; allow `local` \| `session`  
