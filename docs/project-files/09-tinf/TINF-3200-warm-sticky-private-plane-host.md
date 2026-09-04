# TINF-3200 | Warm sticky private-plane host (git-fetch refresh)

**Type:** Epic  
**Status:** Complete (TINF-3201..3205 Implemented — Option A GCE sticky host; gate green; n1 cold hatch retained; public edge unchanged)  
**Depends on:** TINF-2500/2501 (ephemeral `n1.yml`), TINF-3100 (live bpftime on tinf), SELFOPT-1701/1702 (private plane + source mount), CLOUD-1607 (FS identity — complementary)  
**Owner role:** Principal Architect  
**Plane:** **private only** (`symbotree-private-plane` / Tailscale). Never public Cloud Run.

---

## 1. Verdict

**Today we do not have** “long-lived tinf that only `git pull` / rebuilds.”

Live tinf is an **ephemeral GitHub Actions session** (`n1.yml` on the public
infra repo): every dispatch cold-starts checkout → bpftime bootstrap → full
daemon release build → Tailscale → hold ≤360m → teardown. That is why
“redeploy after every main merge” hurts.

**Target:** a **warm sticky host** (GCE or self-hosted runner) where:

1. Host bootstrap (OS, Rust, bpftime) runs **once** (or rarely).  
2. Code refresh is `git fetch` + checkout ref + **incremental** `cargo build` + daemon restart.  
3. Ephemeral `n1.yml` remains the **cold / emergency** escape hatch (TINF-2500 invariant).

Day-to-day Cursor work that does not need live probes stays on
**agent-local** `symbotreed` (CLOUD-1607 Phase 1) — sticky tinf is for
**live bpftime / private `all`**, not for every pack_context call.

---

## 2. Where we are (as-of analysis)

| Layer | Current state | Sticky refresh? |
|-------|---------------|-----------------|
| **Live tinf MCP** | Infra-repo `n1.yml` (mirror: `docs/project-files/09-tinf/n1.yml`) | **No** — ephemeral GHA, concurrency cancels prior session |
| **bpftime** | Bootstrapped every n1 job; Actions cache + script skip-if-present | Cache ≠ warm host |
| **Daemon** | `cargo build --release` every dispatch | No incremental host-local rebuild path |
| **Tailscale** | Manual login each session; new node/IP | Unstable MCP URL |
| **SELFOPT GCE** | Documented operator clone + start (SELFOPT-1701/1702) | Manual only — **no** refresh script / systemd / IaC |
| **Product soak** | `soak-deploy.yml` (separate) | Not tinf |
| **CLOUD-1607** | ADR for agent↔plane FS | Complementary; does not replace sticky refresh |

Sources: `TINF-2500-ephemeral-private-plane-mcp-sessions.md`,
`TINF-3100-live-bpftime-on-tinf.md`, `CLOUD-1607-workspace-fs-bridge-adr.md`,
`agents/tickets.yaml` phase 14 / 20.

---

## 3. Goals

1. Cut merge→live-MCP wall time from “full n1 redeploy” to “fetch + incremental build + restart.”  
2. Keep bpftime install durable across days on the sticky host.  
3. Stable enough Tailscale identity / URL for Cursor Desktop/cloud attach.  
4. Preserve ephemeral `n1.yml` as cold fallback.  
5. Keep public Cloud Run `autonomy-edge` unchanged; no product-repo CI widen.

---

## 4. Non-goals

- Do **not** widen public Cloud Run allowlists / `SYMBOTREE_ALLOW_TOOLS=all` on edge.  
- Do **not** move sticky/Tailscale long-hold workflows into the **product** repo push/PR CI. TINF-3206 `cursor-env.yml` is dispatch-only.  
- Do **not** delete or replace TINF-2500 ephemeral sessions.  
- Do **not** reopen cinf / CIOPS-act.  
- Do **not** treat sticky refresh as agent↔plane live FS sync (that is CLOUD-1607).  
- Do **not** replace AUTONOMY-1501 soak with sticky tinf.  
- Uncommitted Cloud Agent edits still need local MCP or CLOUD-1607 session — sticky tinf tracks **git refs** only.

---

## 5. Topology (target)

```text
                    ┌─────────────────────────────────────┐
 Cloud Agent        │  Prefer: symbotree-local (/workspace)│  ← everyday pack/queue/loop
                    └─────────────────────────────────────┘
                                      │ need live probes?
                                      ▼
                    ┌─────────────────────────────────────┐
 Sticky tinf host   │  once: OS + bpftime + checkout layout │
 (GCE VM — ADR A)   │  often: git fetch REF                │
                    │         cargo build -p *-daemon      │
                    │         systemctl restart symbotreed │
                    │  MCP: Tailscale IP + Bearer (all)    │
                    └─────────────────────────────────────┘
                                      │ cold / emergency
                                      ▼
                    ┌─────────────────────────────────────┐
 Ephemeral n1.yml   │  Full bootstrap (TINF-2500) — keep   │
                    └─────────────────────────────────────┘
```

---

## 6. Tickets

| ID | Title | Priority | Intent |
|----|-------|----------|--------|
| **TINF-3201** | ADR: sticky host topology | 130 | **Implemented** — Option A GCE VM; keep n1 as cold fallback |
| **TINF-3202** | One-time host bootstrap | 131 | **Implemented** — idempotent image/first-boot: Rust, bpftime, checkout, systemd unit |
| **TINF-3203** | Refresh script (git fetch + incremental build + restart) | 132 | **Implemented** — `scripts/refresh_private_plane_host.sh`; evidence JSON with before/after SHA + wall-time vs cold n1 |
| **TINF-3204** | Operator runbook + stable MCP URL | 133 | **Implemented** — runbook + MagicDNS / Cursor snippet (secret names only); honesty-attested URL stability |
| **TINF-3205** | Catalog / validate gate + n1 escape hatch | 134 | **Implemented** — structural + LangGraph gate; n1 retained; next_open(26) None; epic Complete |

### Dependencies

```text
TINF-3201 (ADR)
      │
      ▼
TINF-3202 (bootstrap once) ──► TINF-3203 (refresh path) ──► TINF-3204 (runbook/URL)
                                      │
                                      └──────────────► TINF-3205 (gate / close)
```

CLOUD-1607 Phase 1 (agent-local daemon) can proceed **in parallel** — different
pain (FS identity) than this epic (host refresh cost).

---

## 7. Ticket briefs

### TINF-3201 — ADR — **Implemented**

- **Decision: Option A** — long-lived GCE VM (systemd `symbotreed` + Tailscale).  
- Rejected B (infra self-hosted runner) and C (hybrid publish path); see
  `TINF-3201-sticky-host-topology-adr.md`.  
- Secret model: host `rpc.token` / GCP SM + Tailscale auth key; never commit tokens.  
- Matrix: sticky vs n1 vs agent-local recorded in ADR.  
- **DoD:** ADR merged; decision table; no implementation beyond docs (done).

### TINF-3202 — Bootstrap once — **Implemented**

- Idempotent bootstrap: `scripts/bootstrap_sticky_private_plane_host.sh`
  reuses `scripts/bootstrap_bpftime.sh` skip-if-present.
- Layout: `SYMBOTREE_WORKSPACE` checkout; systemd unit template
  `deploy/private-plane/symbotreed.service.in` with PATH inheriting bpftime
  (TINF-3102 lessons); `--allow-tools all` gated by `--i-accept-private-all`.
- Secrets: host `rpc.token` / GCP SM + Tailscale auth key file/SM — never git.
- Structural CI: `scripts/validate_sticky_host_bootstrap.sh` + `--check`.
- **DoD:** Fresh host → bootstrap → live bpftime smoke; second bootstrap is
  no-op / minutes not hours. Refresh script deferred to TINF-3203.

### TINF-3203 — Refresh path (core DoD of the epic) — **Implemented**

```bash
bash scripts/refresh_private_plane_host.sh \
  --workspace "$SYMBOTREE_WORKSPACE" \
  --ref origin/main \
  --restart-daemon
```

- `git fetch` + checkout/reset to ref + submodule sync.  
- Incremental `cargo build --release -p <daemon>` (reuse `target/`).  
- Restart systemd unit; `/health` + `/mcp/tools` assert `all` catalog.  
- Skip bpftime rebuild unless pin/SHA changed (`bpftime_rebuilt=false` on
  normal main merges).  
- Evidence: `artifacts/sticky-plane/sticky_refresh.json` (+ committed example
  under `TINF-3203-refresh-evidence.example.json`).  
- Structural CI: `scripts/validate_refresh_private_plane_host.sh` + `--check`.  
- **DoD:** Evidence JSON: `cold_n1_minutes` (baseline, default 25 from n1 cold
  path) vs `refresh_minutes`; `before_sha` / `after_sha`;
  `bpftime_rebuilt=false` on normal main merge; `daemon_restarted=true`.

### TINF-3204 — Runbook + URL stability — **Implemented**

- Operator steps: first boot, refresh, rollback ref, when to fall back to n1.  
- Prefer stable Tailscale hostname / MagicDNS (`SYMBOTREE_TS_HOSTNAME` /
  `symbotree-sticky`, port **8741**) over raw ephemeral IP.  
- Cursor MCP snippet + committed example (secret **names** only).  
- Live MagicDNS measurement honesty-attested when no sticky host in-session.  
- Structural CI: `scripts/validate_sticky_host_runbook.sh`.

### TINF-3205 — Gate — **Implemented**

- Catalog tickets TINF-3201..3205 implemented; epic **Complete**.
- Structural gate: `scripts/validate_warm_sticky_private_plane_host.sh`
  (delegates to 3202/3203/3204 validators; asserts ADR + n1 + edge;
  Phase 26 stays closed — Phase 25 later emptied by PLATOPT-3206).
- LangGraph: `warm_sticky_validate` chunks
  (`adr_option_a`, `bootstrap_once`, `refresh_path`, `runbook_url`,
  `n1_escape_hatch`, `edge_unchanged`, `epic_closed`).
- `catalog.next_open(26)` → **None**; at TINF close global `next_open` stayed
  Phase 25 (**PLATOPT-3206**); after PLATOPT-3206 both Phase 25 and global
  `next_open` are **None**.
- No product-CI Tailscale / long-hold widen; n1 mirror retained forever.

---

## 8. Success metrics

| Metric | Target |
|--------|--------|
| Refresh after main merge (warm host) | ≪ cold n1 wall time (order-of-magnitude win; measure in 3203 evidence) |
| bpftime rebuild on normal refresh | `false` unless pin changed |
| MCP URL churn | Stable across refreshes (3204) |
| Public edge allowlist diff | Empty |

---

## 9. Relationship to other work

| Epic / ADR | Relationship |
|------------|--------------|
| **TINF-2500** | Keep ephemeral n1; sticky is additive |
| **TINF-3100** | Sticky host **preserves** live bpftime; refresh must not break PATH/attest |
| **PLATOPT-3200** | Campaigns prefer local MCP; use sticky tinf only when probes/live `all` needed |
| **CLOUD-1607** | FS identity for agent↔remote; sticky tinf still tracks **git**, not uncommitted `/workspace` |

---

## 10. Immediate operator guidance

1. After sticky bootstrap (TINF-3202), pick up merges with
   `bash scripts/refresh_private_plane_host.sh --ref origin/main --restart-daemon`
   — do **not** dispatch full n1 solely for a main merge.  
2. Use agent-local MCP for closed-loop / pack when probes are not required.  
3. Reserve full n1 for cold start, bpftime bootstrap changes, or dead sticky host.  
4. MagicDNS / Cursor attach: see `TINF-3204-sticky-host-runbook.md`
   (`http://symbotree-sticky.<tailnet>.ts.net:8741` + Bearer from `rpc.token`).

---

## 11. References

- `docs/project-files/09-tinf/TINF-2500-ephemeral-private-plane-mcp-sessions.md`  
- `docs/project-files/09-tinf/n1.yml`  
- `docs/project-files/12-livebpf/TINF-3100-live-bpftime-on-tinf.md`  
- `docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md`  
- `docs/project-files/06-cloud-hosted/CLOUD-1607-workspace-fs-bridge-adr.md`  
- `scripts/bootstrap_bpftime.sh`  
- `scripts/start_private_mcp_plane.sh`
