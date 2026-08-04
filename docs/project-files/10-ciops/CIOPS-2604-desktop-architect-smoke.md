# CIOPS-2604 | Desktop architect smoke (multi-repo CI)

**Type:** Validation  
**Status:** Pending  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2603  
**Owner role:** Principal Architect  

---

## 1. Goal

Prove Cursor Desktop on the same tailnet can:

1. Connect as `symbotree-ci-ops` to the `cinf` session URL + bearer.
2. `list_workflow_runs` / `dispatch_workflow` / `cancel_workflow_run` against
   allowlisted repos (e.g. infra + product) without using shell `gh`.
3. Keep `symbotree-private-plane` (`tinf`) for code tools only.

Record evidence (run URLs, tool names) in the ticket notes — never tokens.
