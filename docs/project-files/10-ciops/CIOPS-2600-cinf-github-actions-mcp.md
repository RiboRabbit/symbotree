# CIOPS-2600 | CI-ops MCP over Tailscale (`cinf`)

**Type:** Epic  
**Status:** Implemented (CIOPS-2601..2604; first slice complete)  
**Depends on:** TINF-2500 / TINF-2501 (ephemeral Tailscale MCP session pattern), AUTONOMY-1502 (remote MCP + Bearer), CLOUD-1604 (public edge stays narrow)  
**Owner role:** Principal Architect  

---

## 1. Verdict

Use a **dedicated public infra repo** (`cinf`) that contains **only** one
obfuscated Actions workflow YAML. Dispatching it starts a ≤6h private MCP
session over Tailscale whose **job is GitHub Actions CI operations** across
allowed repos — not product AST/heal work (that remains `tinf` /
`symbotree-private-plane`).

Cursor Desktop (or an architect agent) attaches to that MCP over the tailnet
and **must** use it strictly for Actions CI (dispatch / list / logs / cancel).

Public Cloud Run remains `autonomy-edge`. Product-repo CI is not the home for
this session workflow.

---

## 2. Repo roles

| Repo | Role |
|------|------|
| Product (`symbotree`) | Catalog, daemon + `ci-ops` MCP tools, docs/mirrors |
| `tinf` | Private-plane **code** MCP session (`--allow-tools all`) |
| `cinf` | Private-plane **CI-ops** MCP session (obfuscated workflow only) |

`cinf` must contain **only** `.github/workflows/n1.yml` (no README / scripts /
extra files for this epic).

---

## 3. Session shape (same spine as TINF)

1. `workflow_dispatch` with scrubbed / obfuscated input labels.
2. Default hold **360 minutes** (6h); job `timeout-minutes: 360`; single-flight.
3. Manual Tailscale login from the job log.
4. Authenticated MCP listener on Tailscale IPv4:`port`.
5. Desktop MCP → `http://<TS_IP>:<port>` with bearer.

Difference vs TINF: allowlist preset **`ci-ops`** (Actions management tools),
plus a GitHub token scoped for Actions on an allowlisted set of repos.

---

## 4. Tickets

| ID | Title | Role |
|----|-------|------|
| **CIOPS-2601** | `cinf` obfuscated session workflow contract | Infra YAML + secret names + mirror |
| **CIOPS-2602** | MCP tools + `ci-ops` allowlist in `symbotreed` | `dispatch_workflow`, `list_workflow_runs`, … |
| **CIOPS-2603** | Wire `cinf` session to `ci-ops` + Actions token | Daemon flags / env; assert tools |
| **CIOPS-2604** | Desktop architect smoke across repos | Connect + dispatch/list/cancel |

---

## 5. Definition of Done (epic)

1. `cinf` contains only the obfuscated workflow file for this epic.
2. Session holds ≤6h on Tailscale with bearer auth.
3. Authenticated `tools/list` exposes CI-ops tools (not only AST/heal).
4. Architect agents use the `cinf` MCP **strictly** for GitHub Actions.
5. Public Cloud Run allowlist unchanged; never `SYMBOTREE_ALLOW_TOOLS=all` on
   the public edge.
6. Smoke evidence recorded (CIOPS-2604) without committing tokens.

**Status:** First slice complete (CIOPS-2601..2604 implemented).

---

## 6. Out of scope

- Putting the session workflow into the product repo’s `.github/workflows/`.
- Widening `autonomy-edge`.
- Tailscale auth-key / OAuth automation (manual login remains).
- Replacing `tinf` / full private-plane code MCP.
