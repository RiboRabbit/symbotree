# TINF-2500 | Ephemeral private-plane MCP sessions (infra control plane)

**Type:** Epic  
**Status:** Open  
**Control plane:** dedicated public infra repo (workflow-only)  
**Depends on:** none (orthogonal to product CI / CTXPACK)

---

## 1. Problem

Product development wants a **temporary Linux lab** reachable from a developer
machine over a private mesh (Tailscale), exposing an MCP HTTP endpoint for up to
**6 hours**, without running heavy CI on the developer’s Windows host and without
keeping always-on cloud VMs.

GitHub Actions on a small public infra repo can host that session. The product
repo is not the place for this launcher.

## 2. Scope sentinel

This epic delivers **one** `workflow_dispatch` workflow YAML in the infra repo.

In scope:

- Secrets via GitHub Actions secrets (and optional repo variables)
- Checkout of a **caller-supplied** `owner/name` ref (no hardcoded product names)
- Build or start an MCP-capable daemon binary from that checkout
- Manual Tailscale join for the job
- MCP listen on the Tailscale IP for a bounded hold (≤ 360 minutes)
- Single-flight concurrency (one live session)

Out of scope:

- Extra README / scripts / MCP source trees in the infra repo
- Automating Tailscale OAuth (manual login is accepted)
- `act` wrappers (later ticket if needed)
- Changing product-repo CI triggers
- Public internet exposure, Cloud Run, or new gateways
- Standing public-edge `--allow-tools all` policy (session is private-plane via
  Tailscale; prefer an explicit tool allowlist when practical)

## 3. Tickets

| ID | Title | Status |
|----|-------|--------|
| TINF-2501 | Single workflow_dispatch session (Tailscale + MCP hold ≤6h) | pending |

## 4. Epic DoD

- Infra repo contains **only** the workflow file required to run a session
- Dispatch inputs configure source repo/ref/hold/port; secrets supply tokens
- Operator can join Tailscale once, point a Desktop MCP client at the printed URL,
  and use the session until hold/expiry
- Catalog marks TINF-2501 implemented when the infra workflow is live
