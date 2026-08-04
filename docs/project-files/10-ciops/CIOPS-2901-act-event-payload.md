# CIOPS-2901 | Synthetic act event payload for paths-filter

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2900  
**Depends on:** CIOPS-2801  

---

## 1. Problem (measured)

Live run `lci-1785871828012`: act image survey fixed, but
`dorny/paths-filter@v3` failed — missing `repository.default_branch` / base.

## 2. Fix

- `build_act_event_json` + write `*.event.json` beside the act log
- Invoke `act <event> -e <file>` with default event `workflow_dispatch`
  (`SYMBOTREE_ACT_EVENT` / `SYMBOTREE_ACT_DEFAULT_BRANCH` overrides)
- Detect repo full_name + HEAD ref from the checkout when possible

## 3. Acceptance

- [x] Event JSON includes `repository.default_branch`
- [x] Act CLI gets `-e` + event name
- [x] LangGraph / catalog phase 18
- [x] Live MCP re-run: default_branch error gone; follow-on path ENOENT → CIOPS-2902

## 4. Out of scope

Changing `ci.yml` filter definitions; capacity; MCP schema; event file placement
(CIOPS-2902).
