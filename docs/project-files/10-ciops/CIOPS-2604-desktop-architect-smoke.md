# CIOPS-2604 | Desktop architect smoke (multi-repo CI)

**Type:** Validation  
**Status:** Implemented  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2603  
**Owner role:** Principal Architect  

---

## 1. Goal

Prove an architect agent can manage GitHub Actions **only** through the
`ci-ops` MCP plane (no shell `gh`), and keep code tools on the `tinf` plane.

---

## 2. Automated evidence (landed)

Script: [`scripts/smoke_ciops_mcp.py`](../../scripts/smoke_ciops_mcp.py)

```bash
export GH_PAT=...   # or SYMBOTREE_GITHUB_TOKEN
export SYMBOTREE_GITHUB_REPO_ALLOWLIST='RiboRabbit/cinf,RiboRabbit/tinf,RiboRabbit/symbotree'
python3 scripts/smoke_ciops_mcp.py
```

Evidence (no tokens): [`CIOPS-2604-smoke-evidence.json`](./CIOPS-2604-smoke-evidence.json)
(also written under gitignored `artifacts/ciops/` when you re-run the script).

Verified:

1. `/mcp/tools` under `--allow-tools ci-ops` exposes exactly the five CIOPS tools
2. `list_workflow_runs` on allowlisted repos
3. `get_workflow_run` for a real run URL
4. Non-allowlisted repo rejected

Also slimmed CIOPS tool payloads (CIOPS-2602 follow-up in this ticket) so the
daemon response budget no longer clamps run listings.

---

## 3. Desktop procedure (operator)

1. Dispatch `cinf` `n1.yml` (secrets `NTG_FETCH` / `NTG_AUTH` / `NTG_ACT`, var
   `NTG_REPOS`; source ref = `main` with CIOPS-2602+).
2. Complete Tailscale login; note `URL=http://<TS_IP>:8741`.
3. Cursor MCP:

```json
{
  "mcpServers": {
    "symbotree-ci-ops": {
      "url": "http://<TS_IP>:8741",
      "headers": {
        "Authorization": "Bearer <NTG_AUTH>"
      }
    }
  }
}
```

4. Architect rule: **CI only via `symbotree-ci-ops`**; code/AST via
   `symbotree-private-plane` (`tinf`).
5. Optional attach smoke:

```bash
export SYMBOTREE_RPC_TOKEN=<NTG_AUTH>
python3 scripts/smoke_ciops_mcp.py --url http://<TS_IP>:8741
```

---

## 4. Invariants

- Never commit tokens.
- Public `autonomy-edge` unchanged.
- Do not use shell `gh` for the architect CI path once this plane is up.
