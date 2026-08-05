# CIOPS / cinf — DISCONTINUED

**Status:** Discontinued  
**Effective:** live private-plane MCP is **tinf only** (`TINF-2500` / `symbotree-private-plane`)

## What stopped

- The **cinf** infra plane (GitHub Actions CI-ops MCP over Tailscale)
- **Local act CI** on-instance (`run_local_ci` and related CIOPS-2700..2900 work)

Product CI remains **CircleCI** on the symbotree repo. Do **not** reopen cinf
sessions, extend `docs/project-files/10-ciops/n1.yml` for production use, or
treat local-act MCP tools as an active gate.

## Why the files remain

Ticket docs, the obfuscated `n1.yml` mirror, and historical smoke evidence stay
in-tree for provenance. Catalog phases 15–18 are marked **DISCONTINUED**; their
tickets stay `implemented` (historical) or are superseded by cancellation notes
on MCPOPS-3001/3002.

## Where to work instead

| Need | Plane |
|------|--------|
| Code / AST / heal / closed-loop / probes / `pack_context` | **tinf** (`09-tinf/`, MCPOPS-3000) |
| Product PR/push CI | **CircleCI** (`.circleci/config.yml`) |

## Code removal

Daemon modules `ci_ops.rs`, `local_ci*.rs`, related MCP tools, smoke scripts, and
local-CI heal-queue ingest helpers are **deleted** from the product tree.
Historical docs in this folder remain for provenance only.

