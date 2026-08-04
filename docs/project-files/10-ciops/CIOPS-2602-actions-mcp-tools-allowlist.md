# CIOPS-2602 | GitHub Actions MCP tools + `ci-ops` allowlist

**Type:** Implementation  
**Status:** Pending  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2601, AUTONOMY-1502, CLOUD-1604  
**Owner role:** Principal Architect  

---

## 1. Goal

Extend `symbotreed` with MCP tools that manage GitHub Actions **across
allowlisted repos**, gated by a new `--allow-tools ci-ops` preset. Never add
these tools to public `autonomy-edge`.

---

## 2. Tools (v1)

| Tool | Purpose |
|------|---------|
| `dispatch_workflow` | `workflow_dispatch` on `owner/name` + workflow file + inputs |
| `list_workflow_runs` | Recent runs for a workflow / repo |
| `get_workflow_run` | One run’s status / conclusion / URLs |
| `get_workflow_logs` | Bounded, redacted log excerpt |
| `cancel_workflow_run` | Cancel an in-progress run |

Auth: daemon reads a GitHub token from env / token-file (Actions + contents
scopes as needed). Repo allowlist from env (CSV of `owner/name`). Refuse
out-of-allowlist targets.

---

## 3. Allowlist

| Preset | Use |
|--------|-----|
| `ci-ops` | CIOPS `cinf` private Tailscale session |
| `autonomy` / `all` | Unchanged for `tinf` code plane |
| `autonomy-edge` | Unchanged; **no** CIOPS tools |

Follow CTXPACK/CLOUD pattern: register schemas in `mcp.rs`, dispatch handlers
(new `ci_ops` module or `platform.rs`), entries in `allowlist.rs`, tests that
lock the edge denylist.

---

## 4. Out of scope here

- Secret/variable **write** APIs (later ticket if needed).
- Changing `cinf` YAML (CIOPS-2603).
- Public HTTPS exposure of CI tokens.
