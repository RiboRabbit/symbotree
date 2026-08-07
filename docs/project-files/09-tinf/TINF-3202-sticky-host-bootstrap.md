# TINF-3202 | One-time sticky host bootstrap

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Implemented  
**Depends on:** TINF-3201 (Option A — long-lived GCE VM)  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public
Cloud Run.

---

## 1. Intent

Idempotent first-boot (or image) bootstrap on the **TINF-3201 Option A GCE
sticky host**:

1. OS packages (cmake / LLVM / libelf / boost — same family as n1 TINF-3101)
2. Rust stable via rustup (skip if present)
3. bpftime via `scripts/bootstrap_bpftime.sh` (**skip-if-present**)
4. `SYMBOTREE_WORKSPACE` checkout layout + release `symbotreed` build
5. systemd unit for `symbotreed --allow-tools all` (operator-gated) with
   `PATH` / `SYMBOTREE_BPFTIME_HOME` inheriting bpftime (**TINF-3102**)
6. Token-file (`rpc.token` chmod 600) and/or GCP Secret Manager
7. Tailscale install + join (tagged auth key file / SM, or manual login)

**Out of scope (deferred):**

| Ticket | Concern |
|--------|---------|
| **TINF-3203** | `scripts/refresh_private_plane_host.sh` (git fetch + incremental build) — Implemented |
| **TINF-3204** | Operator runbook + MagicDNS URL stability |
| **TINF-3205** | Catalog / validate gate / epic close |

---

## 2. Deliverables

| Path | Role |
|------|------|
| `scripts/bootstrap_sticky_private_plane_host.sh` | Idempotent host bootstrap |
| `deploy/private-plane/symbotreed.service.in` | systemd unit template (`@PLACEHOLDER@`) |
| `scripts/validate_sticky_host_bootstrap.sh` | Structural CI validation (no GCE required) |
| This doc | Operator contract + DoD |

Ephemeral `docs/project-files/09-tinf/n1.yml` is **unchanged** (cold hatch).

---

## 3. Operator usage (GCE)

```bash
# On a fresh Ubuntu GCE VM (private plane only):
git clone <source-repo> /opt/symbotree
cd /opt/symbotree

# Optional secrets (values never committed):
#   export SYMBOTREE_RPC_TOKEN_FILE=/root/secrets/rpc.token
#   export SYMBOTREE_TS_AUTHKEY_FILE=/root/secrets/ts.authkey
# Or GCP SM ids:
#   export SYMBOTREE_SM_RPC_TOKEN_SECRET=symbotree-mcp-rpc-token
#   export SYMBOTREE_SM_TS_AUTHKEY_SECRET=symbotree-ts-authkey

bash scripts/bootstrap_sticky_private_plane_host.sh \
  --workspace /opt/symbotree \
  --i-accept-private-all \
  --enable-systemd \
  --start
```

### Flags / env

| Flag / env | Purpose |
|------------|---------|
| `--i-accept-private-all` | **Required** for `--allow-tools all` unit (threat gate) |
| `--enable-systemd` / `--start` | Install + optionally start `symbotreed.service` |
| `--skip-tailscale` | Defer Tailscale join |
| `--check` | Structural contracts only (product CI safe) |
| `--smoke-only` | Re-run live bpftime smoke against existing build |
| `SYMBOTREE_WORKSPACE` | Checkout root (default: repo containing the script) |
| `SYMBOTREE_BPFTIME_HOME` | Default `~/.bpftime` |
| `SYMBOTREE_STICKY_LISTEN` | Override listen (`TS_IP:8741` or `0.0.0.0:8741`) |
| `SYMBOTREE_TS_HOSTNAME` | Default `symbotree-sticky` |
| `SYMBOTREE_STICKY_SKIP_*` | Skip apt / rust / bpftime / build / Tailscale |

### Artifacts

Under `${SYMBOTREE_STICKY_ARTIFACT_DIR:-$WORKSPACE/artifacts/sticky-plane}/`:

- `rpc.token` (chmod 600) — Bearer; **never print / commit**
- `symbotreed.service` — rendered unit copy
- `sticky_bootstrap.json` — meta (sha, listen, `bpftime_rebuilt`)
- `sticky_bpftime_smoke.json` — live probe honesty fields
- `.sticky-bootstrap-complete` — idempotency marker

---

## 4. Systemd / PATH contract (TINF-3102)

The unit template sets:

```text
Environment=SYMBOTREE_BPFTIME_HOME=@BPFTIME_HOME@
Environment=PATH=@BPFTIME_HOME@:@CARGO_BIN@:/usr/local/bin:/usr/bin:/bin
ExecStart=…/symbotreed --listen … --token-file … --allow-tools all
```

So `ProbeManager` / `locate_bpftime` see the CLI after `systemctl start`
without relying on interactive shell profile hooks.

---

## 5. Secrets model (names only)

| Secret | Sticky host | Notes |
|--------|-------------|-------|
| MCP Bearer | `rpc.token` and/or `SYMBOTREE_SM_RPC_TOKEN_SECRET` | chmod 600; rotate if leaked |
| Tailscale | `SYMBOTREE_TS_AUTHKEY_FILE` / `TS_AUTHKEY` / SM | Prefer tagged reusable key; join with `--ssh` |
| Source fetch | Deploy key / SM PAT on the VM | Not in product-repo CI |

**Never** commit token values. **Never** put Tailscale auth keys into
product-repo GitHub Actions for this epic. Public Cloud Run stays
`autonomy-edge` — never `SYMBOTREE_ALLOW_TOOLS=all` on the edge.

---

## 6. Idempotency

| Step | Second bootstrap |
|------|------------------|
| apt packages | apt no-op / already installed |
| rustup | skip when `rustc`+`cargo` present |
| bpftime | `bootstrap_bpftime.sh` skip-if-present → `bpftime_rebuilt=false` |
| cargo release | incremental `target/` reuse |
| systemd unit | re-render + `daemon-reload` when `--enable-systemd` |
| Tailscale | skip join when already up; ensure `tailscale set --ssh` / `up --ssh` |
| smoke | cheap localhost attest |

Fresh host pays cold cost once; re-runs are minutes, not hours.

---

## 7. Relationship to n1 / agent-local

| Need | Surface |
|------|---------|
| Everyday pack/queue/closed-loop vs `/workspace` | Agent-local `symbotree-local` |
| Live bpftime / private `all` / multi-day probes | **Sticky GCE** (this ticket bootstraps once) |
| Cold / dead host / clean bpftime | Ephemeral `n1.yml` (retained) |

Sticky tracks **git refs** only — uncommitted Cloud Agent FS remains CLOUD-1607.

---

## 8. Validation (no GCE required)

```bash
bash scripts/validate_sticky_host_bootstrap.sh
bash scripts/bootstrap_sticky_private_plane_host.sh --check
```

Live DoD on a sticky host:

```bash
bash scripts/bootstrap_sticky_private_plane_host.sh \
  --i-accept-private-all --enable-systemd --start
# evidence: artifacts/sticky-plane/sticky_bpftime_smoke.json
#   bpftime_available=true, live=true (or honesty-attested)
```

---

## 9. Invariants

1. Public Cloud Run `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` — **no widen**.
2. Ephemeral `n1.yml` retained forever as cold escape hatch.
3. No sticky/Tailscale/long-hold workflows in **product-repo** CI.
4. Refresh lives in `scripts/refresh_private_plane_host.sh` (TINF-3203) — not here.
5. `--allow-tools all` only behind `--i-accept-private-all` on private hosts.

---

## 10. Definition of Done

- [x] Idempotent bootstrap script + systemd unit template  
- [x] Reuses `bootstrap_bpftime.sh` skip-if-present  
- [x] Daemon unit inherits bpftime PATH/home (TINF-3102)  
- [x] Token-file + Tailscale join wiring (file/SM; no tokens in git)  
- [x] Structural validator + `--check` for product CI  
- [x] Ticket doc Status → Implemented; catalog notes; refresh deferred to 3203 (now Implemented)  
- [x] `next_open(26)` advanced past 3202; global `next_open` stays Phase 25  

---

## 11. References

- `docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md`  
- `docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md`  
- `docs/project-files/09-tinf/n1.yml`  
- `docs/project-files/12-livebpf/TINF-3100-live-bpftime-on-tinf.md`  
- `scripts/bootstrap_bpftime.sh`, `scripts/start_private_mcp_plane.sh`  
- `deploy/private-plane/symbotreed.service.in`
