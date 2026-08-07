# TINF-3204 | Operator runbook + stable MCP URL

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Implemented  
**Depends on:** TINF-3203 (refresh script)  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public
Cloud Run.

---

## 1. Intent

Give operators a single runbook for the TINF-3201 **Option A** sticky GCE host:

1. First boot (TINF-3202 bootstrap)  
2. Everyday refresh (TINF-3203)  
3. Rollback to an older git ref  
4. When to fall back to ephemeral `n1.yml`  
5. Stable Cursor MCP attach via **Tailscale MagicDNS** (not raw Tailscale IP)

**Out of scope (do not steal):**

| Ticket | Concern |
|--------|---------|
| **TINF-3202** | Bootstrap script / systemd unit — already Implemented; do not rewrite |
| **TINF-3203** | Refresh script / evidence — already Implemented; do not rewrite |
| **TINF-3205** | Catalog gate / epic close — leave pending |

---

## 2. Decision matrix (short)

| Situation | Surface | Why |
|-----------|---------|-----|
| Pack / queue / closed-loop vs **agent-authored** `/workspace` | **Agent-local** `symbotree-local` | Sticky tracks **git refs** only (CLOUD-1607) |
| Campaigns that do **not** need live probes | **Agent-local** | PLATOPT-3200 prefers local MCP |
| Live bpftime / private `--allow-tools all` / multi-day probes | **Sticky GCE** | Durable CLI + stable MagicDNS URL |
| Pick up a main (or branch) merge on the live probe plane | **Sticky refresh** | `refresh_minutes ≪ cold n1` |
| Sticky host dead, disk lost, first-ever plane, or no GCE yet | **n1.yml** | Cold escape hatch (TINF-2500) — retained forever |
| Public Cursor inspection only | **Cloud Run `autonomy-edge`** | Never widen; no probes / no `all` |

---

## 3. First boot (TINF-3202)

On a fresh Ubuntu GCE VM (private plane only):

```bash
git clone <source-repo> /opt/symbotree
cd /opt/symbotree

# Secrets — names only; values never committed:
#   SYMBOTREE_RPC_TOKEN_FILE=/root/secrets/rpc.token
#   SYMBOTREE_TS_AUTHKEY_FILE=/root/secrets/ts.authkey
# Or GCP Secret Manager ids:
#   SYMBOTREE_SM_RPC_TOKEN_SECRET=symbotree-mcp-rpc-token
#   SYMBOTREE_SM_TS_AUTHKEY_SECRET=symbotree-ts-authkey

# Prefer stable Tailscale identity for Cursor attach:
export SYMBOTREE_TS_HOSTNAME="${SYMBOTREE_TS_HOSTNAME:-symbotree-sticky}"

bash scripts/bootstrap_sticky_private_plane_host.sh \
  --workspace /opt/symbotree \
  --ts-hostname "${SYMBOTREE_TS_HOSTNAME}" \
  --i-accept-private-all \
  --enable-systemd \
  --start
```

### Bootstrap flags / env (names only)

| Flag / env | Purpose |
|------------|---------|
| `--i-accept-private-all` | **Required** threat gate for `--allow-tools all` |
| `--enable-systemd` / `--start` | Install + start `symbotreed.service` |
| `--ts-hostname` / `SYMBOTREE_TS_HOSTNAME` | Default **`symbotree-sticky`** — MagicDNS short name |
| `SYMBOTREE_STICKY_LISTEN` | Override listen (`TS_IP:8741` or `0.0.0.0:8741`) |
| `SYMBOTREE_RPC_TOKEN_FILE` / `SYMBOTREE_SM_RPC_TOKEN_SECRET` | Bearer source |
| `SYMBOTREE_TS_AUTHKEY_FILE` / `TS_AUTHKEY` / SM id | Tailscale join |
| Tailscale SSH | Bootstrap runs `tailscale up … --ssh` (or `tailscale set --ssh` if already joined) |

### Live host (already joined) — enable Tailscale SSH now

On the sticky VM (console / existing access):

```bash
sudo tailscale up --ssh
# equivalent if already up and you only need SSH:
# sudo tailscale set --ssh
```

Confirm from another tailnet machine:

```bash
tailscale status | grep -E 'symbotree-sticky|offers exit node|ssh' || true
# then:
# ssh symbotree-sticky   # or MagicDNS FQDN
```

Artifacts under
`${SYMBOTREE_STICKY_ARTIFACT_DIR:-$WORKSPACE/artifacts/sticky-plane}/`:
`rpc.token` (chmod 600), `sticky_bootstrap.json`, smoke JSON,
`.sticky-bootstrap-complete`.

Full contract: `TINF-3202-sticky-host-bootstrap.md`.

---

## 4. Everyday refresh (TINF-3203)

After bootstrap, pick up merges on the sticky host — **do not** dispatch full
n1 solely for a main merge:

```bash
bash scripts/refresh_private_plane_host.sh \
  --workspace "${SYMBOTREE_WORKSPACE:-/opt/symbotree}" \
  --ref origin/main \
  --restart-daemon
```

Evidence path (gitignored runtime):

```text
artifacts/sticky-plane/sticky_refresh.json
```

Expect on a normal main merge: `bpftime_rebuilt=false`,
`refresh_faster_than_cold_n1=true`, `daemon_restarted=true`,
`health_ok=true`, `tools_ok=true`.

Committed schema example:
`docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json`.

Full contract: `TINF-3203-refresh-private-plane-host.md`.

---

## 5. Rollback ref

Refresh accepts any fetchable ref. To roll back the sticky checkout + daemon
to an older SHA or tag **without** re-bootstrapping:

```bash
bash scripts/refresh_private_plane_host.sh \
  --workspace "${SYMBOTREE_WORKSPACE:-/opt/symbotree}" \
  --ref <older-sha-or-tag> \
  --restart-daemon
```

Examples: `--ref v0.x.y`, `--ref origin/release/…`, `--ref abcdef012345`.

Notes:

- Same evidence JSON contract (`before_sha` / `after_sha`).  
- Tailscale identity and MagicDNS hostname are **unchanged** by rollback.  
- If the older ref requires a different bpftime pin, refresh may set
  `bpftime_rebuilt=true`; if the host is unhealthy after that, fall back to
  n1 or re-run TINF-3202 bootstrap (§6).

---

## 6. When to fall back to ephemeral n1.yml

Dispatch infra-repo `n1.yml` (product mirror:
`docs/project-files/09-tinf/n1.yml`) when:

| Condition | Action |
|-----------|--------|
| Sticky GCE VM dead / disk lost / unrecoverable | n1 cold session |
| First-ever private plane and no GCE yet | n1 |
| Clean bpftime / toolchain install needed and sticky is unhealthy | n1 **or** re-run TINF-3202 bootstrap |
| Operator needs a ≤360m hold without maintaining a VM | n1 |

**Never delete or replace** `n1.yml`. Sticky is additive.

n1 MCP URL still churns (ephemeral Tailscale node / IP). Prefer sticky +
MagicDNS for multi-day attach.

---

## 7. Stable MCP URL / Tailscale identity

### Why MagicDNS (not raw IP)

Refresh (`systemctl restart symbotreed`) must **not** force Cursor to re-point
at a new Tailscale IP. Bootstrap joins Tailscale with a durable hostname:

```text
SYMBOTREE_TS_HOSTNAME  default:  symbotree-sticky
Listen port:             8741
```

Prefer:

```text
http://symbotree-sticky.<tailnet>.ts.net:8741
```

or, when the Desktop client resolves short MagicDNS names on the same
tailnet:

```text
http://symbotree-sticky:8741
```

**Do not** hard-code a raw `100.x.y.z` IP in Cursor MCP config — that IP can
change across node re-join / re-image even when the hostname stays stable.

### Bearer (names only)

| Source | Id / path |
|--------|-----------|
| Host file | `artifacts/sticky-plane/rpc.token` (chmod 600) via `SYMBOTREE_RPC_TOKEN_FILE` |
| Env for Cursor bridge | `SYMBOTREE_RPC_TOKEN` (value from `rpc.token`; never commit) |
| GCP Secret Manager | `SYMBOTREE_SM_RPC_TOKEN_SECRET` (e.g. `symbotree-mcp-rpc-token`) |

Rotate any Bearer that appeared in chat, tickets, or unredacted logs.

### Cursor Desktop / remote MCP snippet (secret **names** only)

Stdio bridge (AUTONOMY-1502 / SELFOPT-1701 pattern) — split argv; never
concatenate `--url` into one string:

```json
{
  "mcpServers": {
    "symbotree-private-plane": {
      "command": "python3",
      "args": [
        "/absolute/path/to/symbotree/scripts/cursor_remote_mcp.py",
        "--url",
        "http://symbotree-sticky.<tailnet>.ts.net:8741"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "<from rpc.token / SYMBOTREE_SM_RPC_TOKEN_SECRET>"
      }
    }
  }
}
```

Committed example (placeholder URL + placeholder token string only):
[`cursor-mcp-sticky-private-plane.json.example`](./cursor-mcp-sticky-private-plane.json.example).

If the client speaks HTTP MCP directly:

```json
{
  "mcpServers": {
    "symbotree-private-plane": {
      "url": "http://symbotree-sticky.<tailnet>.ts.net:8741",
      "headers": {
        "Authorization": "Bearer <from rpc.token / SYMBOTREE_SM_RPC_TOKEN_SECRET>"
      }
    }
  }
}
```

Desktop must be on the same Tailscale tailnet. Smoke: `GET /health` and
authenticated `GET /mcp/tools` show the private-`all` catalog.

**Never** put Tailscale auth keys or Bearer values into product-repo CI or
git. Public Cloud Run stays `autonomy-edge` — never
`SYMBOTREE_ALLOW_TOOLS=all` on the edge.

### Honesty attest — live MagicDNS measurement

**This session could not measure a live MagicDNS resolution** for
`symbotree-sticky` (no sticky GCE host attached; cloud-agent workspace has no
Tailscale node for the Option A VM). URL stability is therefore
**honesty-attested from contracts**, not live-probed:

| Contract source | Claim |
|-----------------|-------|
| `scripts/bootstrap_sticky_private_plane_host.sh` | `SYMBOTREE_TS_HOSTNAME` default `symbotree-sticky`; `tailscale up --hostname=… --ssh` |
| `scripts/refresh_private_plane_host.sh` | No `tailscale up`; restart only — identity + SSH survive refresh |
| Listen port | **8741** (bootstrap / unit / n1 default) |

Operator live check (on a machine already on the tailnet):

```bash
tailscale status | grep -E 'symbotree-sticky|8741' || true
getent hosts symbotree-sticky || true
curl -fsS --max-time 5 \
  "http://symbotree-sticky.<tailnet>.ts.net:8741/health"
```

---

## 8. Validation (no GCE required)

```bash
bash scripts/validate_sticky_host_runbook.sh
bash scripts/validate_refresh_private_plane_host.sh
bash scripts/validate_sticky_host_bootstrap.sh
```

Structural checks assert runbook markers, MagicDNS / hostname guidance,
Cursor snippet present (names only), n1 retained, public edge unchanged, and
no plaintext secrets.

---

## 9. Invariants

1. Public Cloud Run `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` — **no widen**.  
2. Ephemeral `n1.yml` retained forever as cold escape hatch.  
3. No sticky/Tailscale/long-hold workflows in **product-repo** CI.  
4. Do **not** re-implement bootstrap (3202) or refresh (3203) here.  
5. Sticky host tracks git refs — uncommitted `/workspace` is CLOUD-1607.  
6. Never commit tokens / Tailscale auth keys; docs name ids only.  
7. Leave **TINF-3205** pending (epic gate owns that).

---

## 10. Definition of Done

- [x] Runbook: first boot / refresh / rollback / n1 fallback / decision matrix  
- [x] Cursor remote MCP snippet (secret names only) + committed example  
- [x] URL/identity stability notes — honesty-attested (no live sticky host this session)  
- [x] Structural validator `scripts/validate_sticky_host_runbook.sh`  
- [x] n1 untouched; public edge unchanged  
- [x] Ticket Status → Implemented; catalog notes; TINF-3205 left pending  
- [x] `next_open(26)` → TINF-3205; global `next_open` stays Phase 25 (PLATOPT-3205)

---

## 11. References

- `docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md`  
- `docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md`  
- `docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md`  
- `docs/project-files/09-tinf/TINF-3203-refresh-private-plane-host.md`  
- `docs/project-files/09-tinf/n1.yml`  
- `docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md`  
- `scripts/bootstrap_sticky_private_plane_host.sh`  
- `scripts/refresh_private_plane_host.sh`  
- `deploy/private-plane/symbotreed.service.in`
