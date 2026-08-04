# CIOPS-2702 | Allowlisted workspace sync for local CI refs

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2701  
**Owner role:** Principal Architect  

---

## 1. Problem (measured)

Local CI needs an isolated checkout of an allowlisted `owner/name` at the
client-chosen ref (`main` or a feature branch) under a durable root. Without
this, `act` has nothing to run against.

## 2. Fix

Module `crates/symbotree-daemon/src/local_ci_workspace.rs`:

- `SYMBOTREE_LOCAL_CI_ROOT` (default `.symbotree/local-ci`)
- `sync_workspace(run_id, repo, ref)` → `{root}/runs/{run_id}/checkout`
- Reuses CIOPS-2602 allowlist + GitHub token for clone
- Pinning tests via local `git clone --local` for `main` and `feature/x`

## 3. Acceptance

- [x] `main` and feature branch sync to distinct commits under isolated run dirs
- [x] Non-allowlisted repos refused via `assert_repo_allowed`
- [x] Token never echoed in returned `SyncedWorkspace`

## 4. Out of scope

- `act` spawn (CIOPS-2703), MCP tools (CIOPS-2704), cinf YAML (CIOPS-2705)
