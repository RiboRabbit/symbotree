# TINF-3205 | Catalog / validate gate + n1 escape hatch

**Type:** Validation / epic close  
**Epic:** TINF-3200  
**Status:** Implemented  
**Depends on:** TINF-3201, TINF-3202, TINF-3203, TINF-3204  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public Cloud Run.

---

## 1. Goal

Close **TINF-3200** (Warm sticky private-plane host — git-fetch refresh) once
ADR + bootstrap + refresh + runbook are implemented and the structural gate
proves:

1. Refresh path + ADR + bootstrap + runbook artifacts exist.
2. Ephemeral `n1.yml` mirror remains the cold / emergency escape hatch.
3. Public Cloud Run `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` unchanged.
4. Phase 26 `catalog.next_open(26)` is **None**; epic Complete.
5. At TINF-3205 close, global `catalog.next_open()` stayed Phase 25
   (**PLATOPT-3206**). **PLATOPT-3206** later emptied Phase 25 — this gate
   must not reopen Phase 25 or Phase 26.

This ticket does **not** rewrite ADR / bootstrap / refresh / runbook bodies.

---

## 2. Preconditions

| Ticket | Required status | Artifact surface |
|--------|-----------------|------------------|
| **TINF-3201** | Implemented | `TINF-3201-sticky-host-topology-adr.md` (Option A) |
| **TINF-3202** | Implemented | `bootstrap_sticky_private_plane_host.sh` + unit + validate |
| **TINF-3203** | Implemented | `refresh_private_plane_host.sh` + evidence example + validate |
| **TINF-3204** | Implemented | runbook + Cursor MCP example + validate |

---

## 3. Structural validate surface

### Shell gate

```bash
bash scripts/validate_warm_sticky_private_plane_host.sh
```

Delegates to (does not re-implement):

| Validator | Proves |
|-----------|--------|
| `validate_sticky_host_bootstrap.sh` | TINF-3202 bootstrap + unit + `--check` |
| `validate_refresh_private_plane_host.sh` | TINF-3203 refresh contracts + evidence schema |
| `validate_sticky_host_runbook.sh` | TINF-3204 runbook + MagicDNS + Cursor snippet |

Plus gate-owned assertions:

| Check | Proves |
|-------|--------|
| ADR Option A present | TINF-3201 decision ratified |
| `docs/project-files/09-tinf/n1.yml` | Cold escape hatch retained (Tailscale + bpftime + 8741) |
| `cloud_run_entrypoint.sh` + `allowlist.rs` | Public edge / `AUTONOMY_EDGE_TOOLS` unchanged |
| Catalog statuses | TINF-3201..3205 `implemented` |
| Epic brief | Status **Complete** |
| Phase 25 | May be empty after PLATOPT-3206; do not reopen TINF work there |
| Product CI | No Tailscale / long-hold / sticky host workflows under `.github/workflows/` except TINF-3206 `cursor-env.yml` (`workflow_dispatch` only; no `push` / `pull_request`) |

### LangGraph chunks

Module: `python/symbotree_orchestrator/symbotree_orchestrator/warm_sticky_validate.py`  
Graph node: `warm_sticky_validate` (after `livebpf_validate`).

`verify_warm_sticky(..., ticket_id="TINF-3205")` runs:

| Chunk | Proves |
|-------|--------|
| `adr_option_a` | TINF-3201 ADR Option A + Implemented |
| `bootstrap_once` | TINF-3202 bootstrap script + unit + validate |
| `refresh_path` | TINF-3203 refresh script + evidence example + validate |
| `runbook_url` | TINF-3204 runbook + MagicDNS + Cursor example |
| `n1_escape_hatch` | `n1.yml` mirror retained |
| `edge_unchanged` | autonomy-edge + AUTONOMY_EDGE_TOOLS markers |
| `epic_closed` | TINF-3201..3205 done; `catalog.next_open(26)` None (Phase 25 may be empty after PLATOPT-3206) |

---

## 4. Catalog outcome

| ID | Status |
|----|--------|
| TINF-3201 | implemented |
| TINF-3202 | implemented |
| TINF-3203 | implemented |
| TINF-3204 | implemented |
| TINF-3205 | implemented |

- Epic **TINF-3200** → **Complete**
- `catalog.next_open(26)` → **None**
- At TINF-3205 close: global / Phase 25 next_open stayed **PLATOPT-3206**;
  after PLATOPT-3206: `next_open(25)` / global `next_open()` → **None**

---

## 5. Invariants

- Private plane only for `--allow-tools all` / Tailscale / bpftime.
- Do **not** delete or replace ephemeral `n1.yml`.
- Do **not** move sticky / Tailscale / long-hold workflows into product-repo **push/PR** CI. TINF-3206 `cursor-env.yml` is the one allowed harbor: `workflow_dispatch` only.
- Do **not** re-implement bootstrap (3202), refresh (3203), or runbook (3204).
- Sticky host tracks git refs — uncommitted `/workspace` remains CLOUD-1607.
- Never commit tokens / Tailscale auth keys; docs name ids only.
- Do **not** reopen Phase 25/26 sticky-host work after PLATOPT-3206.

---

## 6. Definition of Done

- [x] TINF-3201..3204 implemented (preconditions met)
- [x] Gate validate script green (`validate_warm_sticky_private_plane_host.sh`)
- [x] LangGraph `warm_sticky_validate` chunks green for TINF-3205
- [x] `n1.yml` mirror present as cold escape hatch
- [x] Public edge / `AUTONOMY_EDGE_TOOLS` unchanged
- [x] Phase `next_open(26)` empty; epic TINF-3200 Complete
- [x] At close, global `next_open` stayed Phase 25 (PLATOPT-3206); Phase 25
      later emptied by PLATOPT-3206 without reopening TINF
- [x] No product-CI Tailscale / long-hold widen (TINF-3206 `cursor-env.yml` stays dispatch-only)
