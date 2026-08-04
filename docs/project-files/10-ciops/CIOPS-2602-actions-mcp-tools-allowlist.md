# CIOPS-2602 | GitHub Actions MCP tools + `ci-ops` allowlist

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2601, AUTONOMY-1502, CLOUD-1604  
**Owner role:** Principal Architect  

---

## 1. Goal

Extend `symbotreed` with MCP tools that manage GitHub Actions **across
allowlisted repos**, gated by a new `--allow-tools ci-ops` preset. Never add
these tools to public `autonomy-edge`.

---

## 2. Tools (v1) — landed

| Tool | Purpose |
|------|---------|
| `dispatch_workflow` | `workflow_dispatch` on `owner/name` + workflow file + inputs |
| `list_workflow_runs` | Recent runs for a workflow / repo |
| `get_workflow_run` | One run’s status / conclusion / URLs |
| `get_workflow_logs` | Jobs summary + bounded, redacted log excerpt |
| `cancel_workflow_run` | Cancel an in-progress run |

Auth / allowlist (env only — never tool args):

| Env | Purpose |
|-----|---------|
| `SYMBOTREE_GITHUB_TOKEN` or `GITHUB_TOKEN` | PAT / token with Actions scope |
| `SYMBOTREE_GITHUB_TOKEN_FILE` | Optional token file |
| `SYMBOTREE_GITHUB_REPO_ALLOWLIST` | CSV of `owner/name` |
| `SYMBOTREE_GITHUB_API_BASE` | Optional API base (tests / GHES) |

Module: `crates/symbotree-daemon/src/ci_ops.rs`.

---

## 3. Allowlist

| Preset | Use |
|--------|-----|
| `ci-ops` | CIOPS `cinf` private Tailscale session |
| `autonomy` / `all` | Unchanged for `tinf` code plane (`all` still unrestricted) |
| `autonomy-edge` | Unchanged; **no** CIOPS tools (locked in denylist + tests) |

---

## 4. Out of scope here

- Secret/variable **write** APIs (later ticket if needed).
- Changing `cinf` YAML (CIOPS-2603).
- Public HTTPS exposure of CI tokens.
