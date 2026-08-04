# TINF-2501 | Single workflow_dispatch session (Tailscale + MCP hold ≤6h)

**Type:** Ticket (epic TINF-2500)  
**Status:** Pending  
**Depends on:** none  

---

## 1. Problem

The infra control plane needs a **single** GitHub Actions workflow that:

1. Starts only on `workflow_dispatch`
2. Checks out a configurable source repository/ref using an Actions secret token
3. Builds the workspace daemon from that checkout
4. Starts Tailscale (manual `tailscale up` login is OK)
5. Serves MCP on `http://<tailscale-ip>:<port>` with a bearer from Actions secrets
6. Holds ≤ 6 hours, then tears down

No other files in the infra repo.

## 2. Fix

Add exactly one workflow file, e.g. `.github/workflows/n1.yml` (name flexible).

### Inputs (generic — no product names)

| Input | Meaning | Default |
|-------|---------|---------|
| source repo (`owner/name`) | empty → fall back to Actions variable, else fail | `""` |
| ref | git ref | `main` |
| hold minutes | clamp to `1..=360` | `360` |
| MCP port | clamp to valid TCP port | `8741` |

### Secrets

| Secret | Purpose |
|--------|---------|
| fetch token | `actions/checkout` for the source repo |
| MCP bearer | daemon token file / `Authorization: Bearer` |

Optional repo **variable** for default `owner/name` if input empty.

### Behavior

- `concurrency`: one active session; cancel in progress
- `timeout-minutes: 360`
- `permissions: contents: read`
- Cargo/toolchain + cache as needed to produce the daemon binary
- Tailscale: install → `tailscaled` → interactive `up` → publish IPv4
- Start daemon listening on Tailscale IP + port; health gate; require MCP tool list includes the session’s expected read tools
- Hold loop with periodic health; always cleanup daemon + token file

## 3. Acceptance

- [ ] Infra repo ships **only** this workflow YAML (no README/scripts/MCP packages)
- [ ] No hardcoded product/org/repo names in the workflow
- [ ] Secrets used for fetch + MCP auth; inputs/vars for repo/ref/hold/port
- [ ] Manual Tailscale login works; URL printed for Desktop MCP clients
- [ ] Session holds up to 6h then exits cleanly
- [ ] Single-flight concurrency enforced

## 4. Out of scope

- `act` integration
- Non-interactive Tailscale OAuth
- Product-repo CI skip changes
- Extra documentation files in the infra repo
