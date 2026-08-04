# CIOPS-2603 | Wire `cinf` session to `ci-ops`

**Type:** Implementation  
**Status:** Pending  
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

## 2. Acceptance

1. Mirror bytes in `docs/project-files/10-ciops/n1.yml` match `cinf`.
2. Authenticated `/mcp/tools` includes `dispatch_workflow` and
   `list_workflow_runs` (and v1 set).
3. AST mutators are **not** required on this plane (code plane stays `tinf`).
4. Public edge untouched.
