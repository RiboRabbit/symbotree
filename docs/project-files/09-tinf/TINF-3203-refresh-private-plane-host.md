# TINF-3203 | Refresh script (git fetch + incremental build + restart)

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Implemented  
**Depends on:** TINF-3202 (Option A sticky host bootstrap)  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public
Cloud Run.

---

## 1. Intent

Ship `scripts/refresh_private_plane_host.sh` — the everyday merge→live MCP path
on the TINF-3201 Option A GCE sticky host:

1. `git fetch` → checkout/reset to `--ref` (default `origin/main`)
2. Submodule sync
3. Skip bpftime rebuild unless pin/SHA changed (`bpftime_rebuilt=false` on
   normal main merges)
4. Incremental `cargo build --release -p <daemon>` (reuse `target/`)
5. Optional `systemctl restart symbotreed` (`--restart-daemon`)
6. `/health` + `/mcp/tools` assert private-`all` catalog
7. Evidence JSON under `artifacts/sticky-plane/sticky_refresh.json`

**Out of scope (deferred):**

| Ticket | Concern |
|--------|---------|
| **TINF-3202** | One-time bootstrap (already Implemented — do not rewrite here) |
| **TINF-3204** | Operator runbook + MagicDNS URL stability |
| **TINF-3205** | Catalog / validate gate / epic close |

---

## 2. Deliverables

| Path | Role |
|------|------|
| `scripts/refresh_private_plane_host.sh` | Host-local refresh |
| `scripts/validate_refresh_private_plane_host.sh` | Structural CI validation (no GCE) |
| `docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json` | Evidence schema example |
| This doc | Operator contract + DoD |

Ephemeral `docs/project-files/09-tinf/n1.yml` is **unchanged** (cold hatch).

---

## 3. Operator usage (sticky GCE)

```bash
# After TINF-3202 bootstrap, on each main (or feature) merge:
bash scripts/refresh_private_plane_host.sh \
  --workspace "${SYMBOTREE_WORKSPACE:-/opt/symbotree}" \
  --ref origin/main \
  --restart-daemon
```

### Flags / env

| Flag / env | Purpose |
|------------|---------|
| `--workspace` / `SYMBOTREE_WORKSPACE` | Checkout root |
| `--ref` | Git ref after fetch (default `origin/main`) |
| `--restart-daemon` | `systemctl restart symbotreed` + health/tools |
| `--dry-run` | Log intended steps; no git/build/restart mutation |
| `--check` | Structural contracts only (product CI safe) |
| `--skip-build` / `--skip-health` / `--skip-fetch` | Narrow scopes for ops |
| `SYMBOTREE_COLD_N1_MINUTES` | Cold baseline minutes (default **25** from n1.yml cold path) |
| `SYMBOTREE_BPFTIME_FORCE_REBUILD=1` | Force bpftime rebuild |
| `SYMBOTREE_STICKY_ARTIFACT_DIR` | Evidence + pin + token dir |
| `SYMBOTREE_RPC_TOKEN_FILE` | Bearer file (chmod 600; never commit) |

### Artifacts

Under `${SYMBOTREE_STICKY_ARTIFACT_DIR:-$WORKSPACE/artifacts/sticky-plane}/`
(gitignored runtime dir):

- `sticky_refresh.json` — evidence (before/after SHA, minutes, flags)
- `.sticky-bpftime-pin` — last bpftime ref + submodule SHA
- `rpc.token` — reused from bootstrap (chmod 600)

Committed schema example:
`docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json`.

---

## 4. Evidence contract

| Field | Meaning |
|-------|---------|
| `before_sha` / `after_sha` | HEAD before/after refresh |
| `refresh_minutes` | Wall time of this refresh |
| `cold_n1_minutes` | Baseline cold n1 setup (apt+bpftime+cargo+Tailscale; excludes hold) |
| `refresh_faster_than_cold_n1` | `refresh_minutes < cold_n1_minutes` |
| `bpftime_rebuilt` | `false` unless pin/SHA changed or force |
| `daemon_restarted` | `true` when `--restart-daemon` succeeded |
| `health_ok` / `tools_ok` | `/health` + private-`all` `/mcp/tools` |

**Target:** `refresh_minutes ≪ cold_n1_minutes` (order-of-magnitude win).

---

## 5. Secrets model (names only)

| Secret | Sticky host | Notes |
|--------|-------------|-------|
| MCP Bearer | Existing `rpc.token` / `SYMBOTREE_RPC_TOKEN_FILE` / SM | No new tinf Actions secrets |
| Source fetch | Deploy key / SM PAT already on the VM | Not in product-repo CI |

**Never** commit token values. Public Cloud Run stays `autonomy-edge`.

---

## 6. Relationship to n1 / bootstrap / agent-local

| Need | Surface |
|------|---------|
| Everyday pack/queue/closed-loop vs `/workspace` | Agent-local `symbotree-local` |
| Pick up a **main (or branch) merge** on live probes | **This refresh script** |
| First boot / dead host / clean bpftime | TINF-3202 bootstrap or ephemeral `n1.yml` |

Sticky tracks **git refs** only — uncommitted Cloud Agent FS remains CLOUD-1607.

---

## 7. Validation (no GCE required)

```bash
bash scripts/validate_refresh_private_plane_host.sh
bash scripts/refresh_private_plane_host.sh --check
# Bootstrap validator still passes and delegates refresh checks:
bash scripts/validate_sticky_host_bootstrap.sh
```

Live DoD on a sticky host:

```bash
bash scripts/refresh_private_plane_host.sh \
  --workspace /opt/symbotree \
  --ref origin/main \
  --restart-daemon
# evidence: artifacts/sticky-plane/sticky_refresh.json
#   bpftime_rebuilt=false, refresh_faster_than_cold_n1=true,
#   health_ok=true, tools_ok=true
```

---

## 8. Invariants

1. Public Cloud Run `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` — **no widen**.
2. Ephemeral `n1.yml` retained forever as cold escape hatch.
3. No sticky/Tailscale/long-hold workflows in **product-repo** CI.
4. Do **not** re-implement full bootstrap here (TINF-3202).
5. Do **not** ship MagicDNS/runbook here (TINF-3204).
6. Sticky host tracks git refs — uncommitted `/workspace` is CLOUD-1607.

---

## 9. Definition of Done

- [x] Scripted refresh: fetch → incremental build → restart  
- [x] Evidence JSON: before/after SHA, `bpftime_rebuilt`, `refresh_minutes` vs cold n1  
- [x] Normal main-merge refresh does not re-bootstrap bpftime  
- [x] Ephemeral n1 untouched as escape hatch  
- [x] Structural validator + `--check` for product CI  
- [x] Ticket doc Status → Implemented; catalog notes; 3204..3205 pending  
- [x] `next_open(26)` → TINF-3204; global `next_open` stays Phase 25 (PLATOPT-3205)

---

## 10. References

- `docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md`  
- `docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md`  
- `docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md`  
- `docs/project-files/09-tinf/n1.yml`  
- `scripts/bootstrap_sticky_private_plane_host.sh`  
- `deploy/private-plane/symbotreed.service.in`
