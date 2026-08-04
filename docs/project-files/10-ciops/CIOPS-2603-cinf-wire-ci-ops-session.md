# CIOPS-2603 | Wire `cinf` session to `ci-ops`

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2602  
**Owner role:** Principal Architect  

---

## 1. Goal

Update the obfuscated `cinf` workflow (and Symbotree mirror) so the held
daemon starts with `--allow-tools ci-ops`, receives the Actions token + repo
allowlist, and asserts `tools/list` includes the CIOPS v1 tools.

Keep UI obfuscation, 360m default hold, manual Tailscale login, sole-file
repo invariant.

---

## 2. Landed

1. Mirror `docs/project-files/10-ciops/n1.yml` matches `cinf`
   `.github/workflows/n1.yml`.
2. Daemon: `--allow-tools ci-ops` with
   `SYMBOTREE_GITHUB_TOKEN_FILE` + `SYMBOTREE_GITHUB_REPO_ALLOWLIST`.
3. Assert `/mcp/tools` includes
   `dispatch_workflow` / `list_workflow_runs` / `get_workflow_run` /
   `get_workflow_logs` / `cancel_workflow_run` and does **not** include
   `execute_ast_surgery` / `pack_context`.
4. Public edge untouched.

### Secrets / vars (names on `cinf`)

| Kind | Name | Purpose |
|------|------|---------|
| Secret | `NTG_FETCH` | Checkout source `owner/name` |
| Secret | `NTG_AUTH` | MCP Bearer for Desktop |
| Secret | `NTG_ACT` | GitHub token for Actions MCP tools |
| Variable | `NTG_REPOS` | CSV allowlist of `owner/name` |
| Variable (optional) | `NTG_SRC` | Default source repo when `p1` empty |

### Desktop

```json
{
  "mcpServers": {
    "symbotree-ci-ops": {
      "url": "http://<TS_IP>:8741",
      "headers": {
        "Authorization": "Bearer <NTG_AUTH value>"
      }
    }
  }
}
```

Build ref must include CIOPS-2602 (`symbotreed` with `ci-ops` tools) — typically
`main` after that merge.
