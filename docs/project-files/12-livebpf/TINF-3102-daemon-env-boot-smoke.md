# TINF-3102 | Daemon env wiring and boot smoke for live bpftime

**Type:** Implementation  
**Status:** Pending  
**Epic:** TINF-3100  
**Depends on:** TINF-3101  
**Owner role:** Principal Architect  
**Plane:** **tinf only**

---

## 1. Goal

Ensure the tinf daemon process **inherits** the bpftime install so
`BpftimeEngine::locate_bpftime` / `ProbeManager::bpftime_available` return true
at boot — not only that artifacts exist on disk.

## 2. Deliverable

In `n1.yml` (mirror + infra apply):

1. Export before daemon start:
   - `SYMBOTREE_BPFTIME_HOME` (install prefix from TINF-3101)
   - `PATH="${SYMBOTREE_BPFTIME_HOME}:${PATH}"`
2. Boot smoke (fail session if either fails):
   - `"${SYMBOTREE_BPFTIME_HOME}/bpftime" --help` (or `-h`) mentions attach/load
   - Optional: `scripts/verify_bpftime_env.sh` with non-strict attach (CLI must
     be present; live attach may be best-effort on GHA)
3. Start daemon with the same env so MCP honesty fields flip to live.
4. Keep existing `/health` + `/mcp/tools` asserts; optionally assert a small
   helper that `command -v bpftime` resolves before listen.

No product-daemon API change is required if env wiring alone flips detection.
Only touch daemon code if a regression shows the child process drops PATH.

## 3. Invariants

- Honesty contract remains when CLI absent (MCPOPS-3004).
- `--allow-tools all` stays private-plane / Tailscale only.
- Never set `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run.

## 4. Definition of Done

- [ ] Daemon start step exports `SYMBOTREE_BPFTIME_HOME` + PATH
- [ ] Workflow fails if `bpftime --help` smoke fails
- [ ] Catalog marks TINF-3102 `implemented`; `next_open` → TINF-3103
