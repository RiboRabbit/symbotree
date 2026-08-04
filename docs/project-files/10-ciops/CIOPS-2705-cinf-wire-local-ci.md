# CIOPS-2705 | Wire cinf session for local CI (act + env)

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2704  

## Problem
cinf session must install `act` and export local CI env so MCP tools work on the instance.

## Fix
Update obfuscated mirror `docs/project-files/10-ciops/n1.yml`:
- Step `s6b`: install nektos/act to `/usr/local/bin`
- Step `s10`: export `SYMBOTREE_LOCAL_CI_ROOT`, `SYMBOTREE_ACT_BIN`
- Step `s11`: assert local CI tools present on `/mcp/tools`

Apply the same file to the `cinf` infra repo (sole workflow).

## Acceptance
- [x] Mirror contains act install + LOCAL_CI_ROOT
- [x] Tools assert includes the six local CI tools
- [x] Still `--allow-tools ci-ops`

## Out of scope
Smoke evidence (CIOPS-2706)
