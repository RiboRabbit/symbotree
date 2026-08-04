# CIOPS-2902 | Act event file inside checkout bind mount

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2900  
**Depends on:** CIOPS-2901  

---

## 1. Problem (measured)

Live run `lci-1785872564280` (post-2901 redeploy) failed immediately:

```text
Error: open .../checkout/artifacts/.../act.event.json: no such file or directory
```

2901 wrote `*.event.json` beside the act log (run root, sibling of
`checkout/`). With `act -b` and `current_dir(checkout)`, a relative `-e`
path is resolved under checkout — the file is invisible / path doubles.

## 2. Fix

- Write `.symbotree-act.event.json` **inside** the checkout workdir
- Pass `-e .symbotree-act.event.json` (checkout-relative)

## 3. Acceptance

- [x] Event path under checkout (`ACT_EVENT_FILE_NAME`)
- [x] LangGraph / catalog phase 18 includes 2902
- [ ] Live MCP `run_local_ci` opens the event file (past ENOENT)

## 4. Out of scope

Changing event JSON shape (2901); capacity; MCP schema; `ci.yml`.
