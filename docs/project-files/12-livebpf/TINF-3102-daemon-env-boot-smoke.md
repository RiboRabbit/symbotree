# TINF-3102 | Daemon env wiring and boot smoke for live bpftime

**Type:** Implementation  
**Status:** Implemented (product mirror + infra apply on `tinf`)  
**Epic:** TINF-3100  
**Depends on:** TINF-3101  
**Owner role:** Principal Architect  
**Plane:** **tinf only**

---

## 1. Goal

Ensure the tinf daemon process **inherits** the bpftime install so
`BpftimeEngine::locate_bpftime` / `ProbeManager::bpftime_available` return true
at boot — not only that artifacts exist on disk.

## 2. Deliverable (landed)

In [`docs/project-files/09-tinf/n1.yml`](../09-tinf/n1.yml) (mirror + infra apply):

1. Step **Wire bpftime PATH + boot smoke (TINF-3102)** before daemon start:
   - Assert CLI + `libbpftime-agent` under `SYMBOTREE_BPFTIME_HOME`
   - Export `SYMBOTREE_BPFTIME_HOME` → `GITHUB_ENV`
   - Prepend install dir via `GITHUB_PATH`
   - Fail if `command -v bpftime` missing or `--help` lacks attach/load
   - Best-effort `scripts/verify_bpftime_env.sh` (`SYMBOTREE_BPFTIME_STRICT=0`)
2. **Start daemon** step re-exports `SYMBOTREE_BPFTIME_HOME` + `PATH` and launches
   the daemon with `env …` so the child inherits locate_bpftime inputs.
3. Existing `/health` + `/mcp/tools` asserts unchanged.

## 3. Infra apply

- Commit: https://github.com/RiboRabbit/tinf/commit/823562d605b858176c99fb70a422d889bd1d92e5
- SHA: `823562d605b858176c99fb70a422d889bd1d92e5`
- Path: `.github/workflows/n1.yml` (byte-identical to product mirror)

## 4. Invariants

- Honesty contract remains when CLI absent (MCPOPS-3004).
- `--allow-tools all` stays private-plane / Tailscale only.
- Never set `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run.

## 5. Definition of Done

- [x] Daemon start step exports `SYMBOTREE_BPFTIME_HOME` + PATH
- [x] Workflow fails if `bpftime --help` smoke fails
- [x] Catalog marks TINF-3102 `implemented`; `next_open` → TINF-3103
- [x] Infra apply landed on tinf (SHA in catalog notes)
