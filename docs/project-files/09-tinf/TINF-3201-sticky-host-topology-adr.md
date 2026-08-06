# TINF-3201 | ADR: sticky host topology

**Type:** Architecture Decision Record (ADR)  
**Epic:** TINF-3200  
**Status:** Implemented  
**Depends on:** TINF-3200 epic brief, TINF-2500/2501 (ephemeral `n1.yml`),
TINF-3100 (live bpftime on tinf), SELFOPT-1701 (private plane), CLOUD-1607
(FS identity — complementary, not this epic)  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public
Cloud Run.

---

## 1. Context

Live tinf today is **ephemeral** infra-repo `n1.yml` only (TINF-2500/3100): every
`workflow_dispatch` cold-starts checkout → bpftime bootstrap → full daemon
release build → manual Tailscale login → hold ≤360m → teardown. Concurrency
cancels the prior session. That makes “redeploy after every main merge”
expensive and churns MCP URL / Tailscale node identity.

Desired ops model (TINF-3200 epic verdict):

| Workload | Surface |
|----------|---------|
| Everyday pack / queue / closed-loop vs `/workspace` | Agent-local `symbotreed` (CLOUD-1607 Phase 1 / `symbotree-local`) |
| Live probes / private `--allow-tools all` | **Warm sticky host:** `git fetch` + incremental `cargo build` + restart |
| Cold / emergency | Keep `n1.yml` as escape hatch forever |

This ticket is **architecture only**. Bootstrap automation is TINF-3202; the
refresh script is TINF-3203; runbook/URL stability is TINF-3204; catalog gate is
TINF-3205.

**Non-goals (inherited):** do not widen public Cloud Run `autonomy-edge` / never
`SYMBOTREE_ALLOW_TOOLS=all` on a public URL; do not delete `n1.yml`; do not move
sticky/Tailscale/long-hold workflows into product-repo CI; do not reopen cinf /
CIOPS-act / STREAM-302 / pack_context schema; sticky host tracks **git refs**
after fetch — uncommitted Cloud Agent FS remains CLOUD-1607 / local MCP.

---

## 2. Decision drivers

| Driver | Constraint |
|--------|------------|
| **Refresh wall time** | Merge → live MCP must be ≪ cold n1 (evidence in TINF-3203) |
| **bpftime durability** | Install once; normal main-merge refresh → `bpftime_rebuilt=false` |
| **MCP URL stability** | Cursor Desktop/cloud attach without daily Tailscale re-identity |
| **Secrets** | Never commit tokens; names only in docs/git |
| **Failback** | Ephemeral `n1.yml` always available |
| **CLOUD-1607 fit** | Sticky tracks committed refs — not uncommitted `/workspace` |
| **Plane isolation** | Private Tailscale + gated `all`; public edge unchanged |
| **Product CI** | No sticky/Tailscale/long-hold jobs in the product repo |

---

## 3. Options

### A — Long-lived GCE VM (systemd `symbotreed` + Tailscale)

```text
GCE VM (sticky)
  ├── once: OS, Rust, bpftime (~/.bpftime), checkout layout, systemd unit
  ├── often: refresh_private_plane_host.sh (fetch → incremental build → restart)
  ├── Tailscale: durable node + MagicDNS hostname (TINF-3204)
  └── MCP: http://<ts-hostname>:<port> + Bearer (allow-tools all, private)
```

Aligns with SELFOPT-1701 “GCE (recommended private host)” and the TINF-3200
topology sketch. Refresh is host-local (SSH / cron / optional remote trigger),
not a full GHA cold bootstrap.

### B — Infra self-hosted Actions runner (sticky disk, workflow-driven refresh)

```text
Self-hosted runner (sticky disk / Actions cache)
  └── workflow_dispatch job: fetch → build → Tailscale → hold → teardown?
```

Disk and `target/` can persist across jobs, but the **control plane stays
workflow-bound**: MCP availability is job-lifetime (or a side process that
effectively recreates option A on the runner box). Tailscale identity and URL
still tend to churn per session unless the operator already runs a persistent
daemon — at which point the Actions wrapper adds coupling without buying URL
stability. Reuses GH Actions secret names from `n1.yml`, but inherits GHA
concurrency / cancel / 360m hold semantics that caused the original pain.

### C — Hybrid (sticky build/probe host + separate publish path)

Sticky host builds and holds bpftime; a separate path “publishes” the MCP
endpoint (second VM, reverse proxy, or ephemeral Tailscale publish job).

Useful if publish/CDN or multi-tenant fronting were required. For a **single
private Tailscale listener** it doubles hosts and secret surfaces without
improving refresh_minutes or bpftime durability vs A alone.

---

## 4. Comparison

| Criterion | A — GCE VM + systemd | B — Infra SH runner | C — Hybrid |
|-----------|----------------------|---------------------|------------|
| **Cost** | Small always-on (or stop/start) VM; no per-dispatch cold build bill | Runner VM + Actions minutes on every refresh; idle runner still billed | Two (or more) hosts — highest ops cost |
| **bpftime durability** | Install once on disk; survives days; pin-change only rebuilds | Sticky disk helps, but job images / cleaners can wipe; not first-class | Same as A on build half |
| **MCP URL stability** | Durable Tailscale node + MagicDNS across refreshes | Poor unless daemon escapes the job — then ≈ A with extra wrapper | Publish half can stabilize URL, but adds moving parts |
| **Secrets** | Host file (`rpc.token`) and/or GCP Secret Manager; git deploy key or SM for fetch | GitHub Actions secrets (n1-shaped); still need host/TS secrets if daemon persists | Split across SM + GH secrets — more rotation surface |
| **Failback to n1** | Unchanged: dispatch infra `n1.yml` | Same | Same |
| **CLOUD-1607 fit** | Checkout tracks git refs only; agent `/workspace` stays local MCP | Same FS honesty | Same |
| **Fit with TINF-3203** | Natural: host script + `systemctl restart` | Forces workflow orchestration around a script | Script on build host + extra publish step |
| **Ops familiarity** | SELFOPT-1701 already documents GCE private plane | Familiar dispatch UX from n1 | Novel split |

---

## 5. Decision

**Chosen: Option A — long-lived GCE VM with systemd `symbotreed` + Tailscale.**

### Why A

1. **Durable bpftime + `target/`** across days without re-paying n1 cold start.  
2. **Stable MCP URL** via a persistent Tailscale node / MagicDNS name (detailed
   in TINF-3204) — Cursor can stay pointed at one hostname across refreshes.  
3. **Refresh is a host script** (TINF-3203 contract), not a full workflow
   bootstrap — directly attacks merge→live wall time.  
4. **Matches existing private-plane guidance** (SELFOPT-1701 GCE path) and keeps
   product CI free of Tailscale/long-hold jobs.  
5. **n1 remains the cold hatch** — A is additive, not a replacement.

### Why not B

Self-hosted runner sticky disk alone does not deliver always-on MCP or stable
Tailscale identity; making the daemon persistent on the runner collapses to A
with an Actions-shaped control plane that reintroduces job cancel / hold
limits. Keep infra-repo Actions for **n1 only** (and optional remote *triggers*
that SSH to the GCE host — still topology A, not B).

### Why not C

Separate publish path is premature for a single private Tailscale listener. If
a future need appears (shared front door, multi-region), revisit as an additive
layer on top of A — do not block TINF-3202/3203 on it.

### Optional ops pattern (still A)

An infra-repo `workflow_dispatch` that **SSHes into the GCE sticky host** and
runs `refresh_private_plane_host.sh` is allowed as operator convenience
(TINF-3204). That does **not** reclassify the topology as B: the daemon, bpftime
install, and Tailscale identity live on the GCE VM continuously.

---

## 6. Topology (ratified)

```text
                    ┌─────────────────────────────────────┐
 Cloud Agent        │  Prefer: symbotree-local (/workspace)│  ← everyday pack/queue/loop
                    └─────────────────────────────────────┘
                                      │ need live probes / private all?
                                      ▼
                    ┌─────────────────────────────────────┐
 Sticky GCE host    │  once (TINF-3202): OS + Rust + bpftime│
 (Option A)         │         checkout + systemd unit       │
                    │  often (TINF-3203): git fetch REF      │
                    │         cargo build -p *-daemon       │
                    │         systemctl restart symbotreed  │
                    │  MCP: Tailscale MagicDNS + Bearer     │
                    │       (--allow-tools all, private)    │
                    └─────────────────────────────────────┘
                                      │ cold / dead host / clean bpftime
                                      ▼
                    ┌─────────────────────────────────────┐
 Ephemeral n1.yml   │  Full bootstrap (TINF-2500) — keep   │
 (infra repo only)  │                                      │
                    └─────────────────────────────────────┘

 Public Cloud Run   autonomy-edge only — never widened by this epic
```

---

## 7. When sticky vs n1 vs agent-local

| Situation | Use | Why |
|-----------|-----|-----|
| Pack / query / heal queue / closed-loop against **agent-authored** files | **Agent-local** `symbotree-local` | CLOUD-1607 FS identity; sticky sees git refs only |
| PLATOPT / SELFOPT campaigns that do **not** need live probes | **Agent-local** | Prefer local MCP (PLATOPT-3200 guidance) |
| Live bpftime attach / probe attestation / private `all` for multi-hour or multi-day work | **Sticky GCE (A)** | Durable CLI + agent; stable URL; incremental refresh |
| Pick up a **main (or branch) merge** on the live probe plane | **Sticky refresh** (TINF-3203) | `refresh_minutes ≪ cold n1`; `bpftime_rebuilt=false` when pin unchanged |
| Sticky host dead, disk lost, first-ever private plane, or operator has no GCE yet | **n1.yml** | Cold escape hatch; full bootstrap + ≤360m hold |
| bpftime pin / toolchain change that needs a clean install and sticky is unhealthy | **n1.yml** (or re-run TINF-3202 bootstrap on GCE) | Do not pretend incremental refresh covers clean-slate |
| Public Cursor inspection only | **Cloud Run `autonomy-edge`** | Unchanged; no probes / no `all` |

**Sticky is mandatory** for multi-day probe campaigns that must keep
`bpftime_available=true` / `live=true` without daily n1 redeploy.

**Sticky is not** a substitute for agent↔plane live FS sync — that remains
CLOUD-1607.

---

## 8. Secret / Tailscale identity model

**Never commit token values.** Docs and tickets name ids only.

| Secret | Sticky GCE (A) | Ephemeral n1 (unchanged) |
|--------|----------------|---------------------------|
| MCP Bearer | Host file `rpc.token` (chmod 600) and/or GCP Secret Manager → `SYMBOTREE_RPC_TOKEN` / `--token-file`; generated offline (`openssl rand -hex 32`) | Actions secret `MCP_BEARER_TOKEN` |
| Source fetch (private clone/fetch) | Deploy key or GCP SM-backed PAT on the VM; git credential helper — **not** in the product repo | Actions secret `SOURCE_FETCH_TOKEN` (+ optional `DEFAULT_SOURCE_REPO`) |
| Tailscale | Prefer **tagged auth key** from Tailscale admin (stored in GCP SM or host-protected file) for durable node join; MagicDNS hostname is the Cursor URL (TINF-3204). Manual login acceptable for first boot. | Manual login each session (TINF-2500) |
| GCP deploy / SSH | Operator gcloud identity / OS Login; no JSON keys in git | N/A |

**Rules:**

1. Same threat note as SELFOPT-1701: `--allow-tools all` only on the private
   sticky (or n1) host — never on Cloud Run.  
2. Rotate any Bearer that has appeared in chat, tickets, or unredacted logs.  
3. Product-repo CI must not gain Tailscale auth-key or long-hold secrets for
   this epic.  
4. Infra-repo may keep n1 Actions secrets; sticky GCE secrets live in SM / host
   files, not in `agents/tickets.yaml` values.

**Proposed CLI contracts (sketch only — implement in 3202/3203):**

```bash
# TINF-3202 — once
bash scripts/bootstrap_sticky_private_plane_host.sh   # name TBD in 3202
# → Rust, bootstrap_bpftime.sh skip-if-present, checkout, systemd unit,
#   token-file path, Tailscale join

# TINF-3203 — often
bash scripts/refresh_private_plane_host.sh \
  --workspace "$SYMBOTREE_WORKSPACE" \
  --ref origin/main \
  --restart-daemon
# → evidence JSON: before_sha, after_sha, refresh_minutes, bpftime_rebuilt, …
```

No script bodies in this ADR beyond the contracts above.

---

## 9. Invariants (reaffirmed)

1. Public Cloud Run stays `autonomy-edge` — **empty** allowlist diff from this epic.  
2. Ephemeral `n1.yml` (infra + product mirror under `docs/project-files/09-tinf/`)
   is **retained** forever as cold escape hatch.  
3. Sticky/Tailscale/long-hold automation stays out of **product-repo** CI.  
4. Sticky checkout = **git refs** after fetch; uncommitted Cloud Agent FS is
   CLOUD-1607 / `symbotree-local`, not TINF-3200.  
5. Do not reopen cinf / CIOPS-act / STREAM-302 / pack_context schema.

---

## 10. Consequences for follow-on tickets

| Ticket | Implication of choosing A |
|--------|---------------------------|
| **TINF-3202** | Bootstrap targets a GCE VM image/first-boot: systemd unit for `symbotreed --allow-tools all` (gated), bpftime on `PATH`, token-file, Tailscale join |
| **TINF-3203** | `refresh_private_plane_host.sh` assumes durable `target/` + `~/.bpftime` on that VM; evidence vs cold n1 baseline |
| **TINF-3204** | Document MagicDNS hostname, refresh/rollback, when to fall back to n1; Cursor snippet with secret **names** only |
| **TINF-3205** | Gate: ADR present, n1 mirror present, edge allowlist unchanged, `next_open(26)` None |

---

## 11. Definition of Done

- [x] Decision table in ADR (cost, Tailscale, bpftime durability, MCP URL stability)  
- [x] Explicit: when sticky vs when n1 vs when agent-local  
- [x] Secret model named (no tokens in git)  
- [x] No public Cloud Run widen  
- [x] Option A ratified; B and C rejected with rationale  
- [x] Catalog marks TINF-3201 `implemented`; TINF-3202..3205 remain pending  

---

## 12. References

- `docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md`  
- `docs/project-files/09-tinf/TINF-2500-ephemeral-private-plane-mcp-sessions.md`  
- `docs/project-files/09-tinf/n1.yml`  
- `docs/project-files/12-livebpf/TINF-3100-live-bpftime-on-tinf.md`  
- `docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md`  
- `docs/project-files/06-cloud-hosted/CLOUD-1607-workspace-fs-bridge-adr.md`  
- `docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md` (D2/D3/D6/D7)  
- `scripts/bootstrap_bpftime.sh`, `scripts/start_private_mcp_plane.sh`
