# CIOPS-2900 | Local CI act event payload

**Type:** Epic  
**Status:** Complete (CIOPS-2901)  
**Depends on:** CIOPS-2800 (complete — do not reopen)  
**Owner role:** Principal Architect  

---

## 1. Problem / why now

After CIOPS-2801, live `run_local_ci` (`lci-1785871828012`) started act with the
medium image but failed in job **Detect changes**:

`dorny/paths-filter@v3` → *requires 'base' input or 'repository.default_branch'
in the event payload*.

Without a synthetic GitHub event, local CI cannot clear the first job of
`ci.yml` (and `workflow_dispatch` job gates never see the right `event_name`).

## 2. Scope sentinel

Does **not** reopen CIOPS-2700/2800; does **not** rewrite product `ci.yml`
paths-filter filters; does **not** widen `autonomy-edge`.

## 3. Tickets

| ID | Concern |
|----|---------|
| **CIOPS-2901** | Synthetic act `-e` event + `workflow_dispatch` event name |

## 4. Definition of Done

1. ActRunner writes event JSON with `repository.default_branch` and invokes
   `act workflow_dispatch -e <file> …`.
2. Unit pins for event JSON shape.
3. Live `run_local_ci` no longer fails on the paths-filter default_branch error.
