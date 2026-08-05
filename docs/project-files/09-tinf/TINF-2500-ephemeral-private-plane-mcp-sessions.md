# TINF-2500 | Ephemeral private-plane MCP sessions (public infra)

**Type:** Epic  
**Status:** Implemented (TINF-2501 delivered; **tinf is the live private-plane MCP**)  
**Depends on:** SELFOPT-1701 (private plane contract), AUTONOMY-1502 (remote MCP + Bearer), CLOUD-1604 (edge allowlist stays narrow)  
**Owner role:** Principal Architect  

---

## 1. Verdict

Run short-lived **private** MCP control-plane sessions from a **dedicated public
infra repo** (not the product repo). A single `workflow_dispatch` job builds the
workspace daemon from a configurable source checkout, joins Tailscale via
**manual** login, publishes an authenticated listener on the Tailscale IPv4, and
holds for up to 360 minutes so Cursor Desktop can attach over the tailnet with
the **full** private-plane MCP catalog (`--allow-tools all`).

Public Cloud Run remains `autonomy-edge`. Product-repo CI is untouched.

---

## 2. Why a separate infra repo

| Concern | Rule |
|---------|------|
| Product CI | Do not add session / Tailscale / long-hold workflows to the product repo |
| Hardcoded names | Workflow YAML must not embed product / org / repo names |
| Credentials | GitHub Actions **secrets** for fetch token + MCP bearer + optional default source `owner/name`; inputs for override / ref / hold / port |
| Network | Manual Tailscale login is required and accepted |
| Hold | Default 360 minutes (6h); clamp 1..=360; job `timeout-minutes: 360`; single-flight concurrency |

---

## 3. Tickets

| ID | Title | Role |
|----|-------|------|
| **TINF-2501** | Single workflow session (`n1.yml`) | First (and for now only) deliverable |

---

## 4. Definition of Done (epic, this slice)

1. Public infra repo contains **only** `.github/workflows/n1.yml` for this ticket
   (no README / scripts / MCP packages / docs in that repo).
2. Operator can dispatch, complete Tailscale login from the job log, and connect
   Cursor Desktop MCP to `http://<TS_IP>:<port>` with the bearer secret.
3. Symbotree catalog marks TINF-2501 `implemented` with secret **names**
   (never values) and a link to the infra commit.
4. Public Cloud Run allowlist unchanged; never `SYMBOTREE_ALLOW_TOOLS=all` on the
   public edge.

---

## 5. Out of scope

- `act` local runner packaging — **discontinued** with cinf (see
  `docs/project-files/10-ciops/DISCONTINUED.md`).
- Auth-key / OAuth Tailscale automation (manual login is the chosen path).
- Widening product CI or the hosted edge allowlist.
- GitHub Actions **management** MCP / cinf CI-ops plane — **discontinued**;
  do not reopen CIOPS-2600. Live private-plane MCP is this **tinf** epic.
