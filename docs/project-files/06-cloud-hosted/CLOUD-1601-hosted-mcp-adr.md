# CLOUD-1601 | Hosted MCP Architecture, Threat Model & Free-Tier Decision Record

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted  
**Epic:** CLOUD-1600  
**Depends on:** CI-1004 (GHCR image), AUTONOMY-1501 (soak patterns), AUTONOMY-1502 (remote MCP + Cursor bridge), CLOUD-1600 epic brief  
**Owner role:** Principal Architect  

---

## 1. Context

Symbotree already ships:

- a multi-arch production runtime image published to `ghcr.io` (CI-1004 / `release.yml` + `Dockerfile`)
- an authenticated remote MCP/HTTP gateway (`symbotreed --listen`, AUTONOMY-1502)
- a Cursor stdio bridge (`scripts/cursor_remote_mcp.py`)
- least-privilege autonomy tool allowlists + Bearer / `X-Symbotree-Token` auth
- a multi-hour Actions soak deploy (AUTONOMY-1501 / `soak-deploy.yml`)

CLOUD-1600 productizes the **Cursor-facing** MCP edge as a durable HTTPS service on Google Cloud Run, with an optional Docker Hub private pull mirror. This ADR freezes topology, free-tier envelope, threat model, secret rules, and ticket boundaries before any registry/GCP wiring (CLOUD-1602+).

---

## 2. Decisions

### D1 — Registry: GHCR primary; Docker Hub optional private mirror

| Role | Registry | Image | Notes |
|------|----------|-------|-------|
| **Primary / canonical** | `ghcr.io` | `ghcr.io/<owner>/symbotree:{tag,latest}` | Already published by CI-1004. Remains source of truth. |
| **Optional pull mirror** | Docker Hub (private) | `docker.io/riborabbit/symbotree:{tag,latest}` | CLOUD-1602 only when `DOCKERHUB_USERNAME` + `DOCKERHUB_TOKEN` Actions secrets exist. Hub failure must not break GHCR release. |

**Rationale:** GHCR is already wired, private-by-default with the private repo, and avoids interactive `docker login` in agents. Docker Hub free private repo is useful for external consumers / Cloud Run pull convenience, but rate limits and optional secrets make it a mirror, not the primary.

**Pull preference for Cloud Run (CLOUD-1603+):** Prefer GHCR (or Artifact Registry import) if Hub throttles; Hub remains optional.

### D2 — Topology: Cloud Run hosts Cursor MCP/API edge only

```text
GitHub Actions (CI-1004 release.yml)
        │
        ├─► ghcr.io/<owner>/symbotree:<tag>          (primary)
        └─► docker.io/riborabbit/symbotree:<tag>     (optional private mirror; CLOUD-1602)
                    │
                    ▼
         Google Cloud Run (service: symbotreed MCP edge)
                    │  HTTPS + mandatory Bearer / X-Symbotree-Token
                    ▼
         Cursor ←── scripts/cursor_remote_mcp.py (stdio bridge; CLOUD-1605)
```

**Cloud Run owns:** `/health` (liveness), `/mcp/tools`, `/rpc` (AUTONOMY-1502 contract) for interactive Cursor use.

**Cloud Run does not own:** the AUTONOMY-1501 multi-hour soak, eBPF/bpftime attach, USDT inject, or long-lived INSTRUMENT workloads.

### D3 — Actions soak stays on Actions / dedicated VM

| Surface | Where | Why |
|---------|-------|-----|
| 5-hour soak + crash/recover | `.github/workflows/soak-deploy.yml` + `scripts/soak_runtime.sh` | Needs long wall-clock, restart loops, optional GHCR image pull; GitHub-hosted runners support up to 6h. |
| Hosted MCP edge smoke | Cloud Run (CLOUD-1606) | Short `tools/list` → `query_ast_node` → `run_sast_scan` only. |
| eBPF / bpftime / USDT | Actions soak / local / privileged hosts | Cloud Run free tier cannot host privileged or host-eBPF attach. |

**Invariant:** Replacing AUTONOMY-1501 soak with Cloud Run is **out of scope** for CLOUD-1600 and this ADR.

### D4 — Free-tier envelope (Cloud Run)

Design the hosted edge for Google Cloud Run free-tier / always-free-friendly knobs. Exact quotas change over time; operators treat the following as the **initial envelope**:

| Knob | Initial target | Constraint / behavior |
|------|----------------|----------------------|
| **min instances** | `0` (scale-to-zero) | Cold start on first Cursor call; bridge must tolerate multi-second latency (CLOUD-1605). |
| **CPU** | 1 vCPU | Bound MCP tool work; reject unbounded surgery on the public edge. |
| **Memory** | 512Mi default; raise to 1–2Gi if large-tree parse/SAST OOMs | Start lean; document bump path in CLOUD-1603/1606. |
| **Request timeout** | ≤ 60s (prefer 30–60s) | Keep tool calls bounded; no multi-hour jobs. |
| **Concurrency** | modest (e.g. 10–40) | Interactive Cursor, not soak fan-out. |
| **Privileged / eBPF** | **unavailable** | No bpftime attach, no host probes on Cloud Run. |
| **Ingress** | all + strong token entropy initially | Add Cloud Armor / IAP later if abuse appears (not CLOUD-1601). |

Cold starts are acceptable for interactive Cursor use. They are **not** acceptable as a substitute for soak health probing.

### D5 — Region

Default deploy region: **`us-central1`** (widely available free-tier / low-friction). Operators may change region for latency or compliance; document the chosen region in CLOUD-1603 service skeleton. Region choice does not alter auth or allowlist decisions.

### D6 — Edge allowlist (least privilege)

Reuse AUTONOMY-1502 remote MCP semantics; hosted public edge starts **stricter** than soak `autonomy`:

**Allow on public Cloud Run edge (planned `autonomy-edge` preset — CLOUD-1604):**

- `query_ast_node`
- `run_sast_scan`
- read-only `list_*` telemetry / queue / promote-status tools as needed for Cursor inspection

**Deny on public Cloud Run edge (JSON-RPC `-32003`):**

- `execute_ast_surgery`
- probe attach / detach / USDT inject / bpftime attach
- closed-loop **apply** / promote mutators (dry-run analyze may stay gated off-edge until explicitly approved)
- `--allow-tools all` on the public URL

Soak deployments may continue using the broader `autonomy` preset on private Actions runners; that does **not** authorize the same surface on the public HTTPS edge.

### D7 — Auth contract (non-negotiable)

Mandatory on `/mcp/tools` and `/rpc` (also `/`):

- `Authorization: Bearer <token>` **or**
- `X-Symbotree-Token: <token>`

`/health` remains unauthenticated liveness only (AUTONOMY-1502). Missing/invalid tokens → HTTP `401`, JSON-RPC `-32001`. **No unauthenticated public MCP.**

### D8 — Secrets handling

| Secret | Storage | Never |
|--------|---------|-------|
| MCP bearer token | GCP Secret Manager (runtime) + generation offline | git, tickets, chat, PR bodies, workflow logs as plaintext |
| `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN` | GitHub Actions secrets only | interactive `docker login` in agents; committed files |
| GCP deploy credentials | Prefer Workload Identity Federation from Actions; else short-lived SA | committed JSON keys |
| Registry pull creds for Cloud Run | Secret Manager / Cloud Run image pull secrets | repo files |

**Rules:**

1. Never put Docker Hub / GCP / MCP tokens in git, tickets, chat, or PR bodies.
2. Rotate any token that has ever been pasted into chat or logs.
3. CLOUD-1601–1606 docs and workflows must not embed plaintext credentials.
4. Agents must not run interactive `docker login` or store registry credentials in the workspace.

---

## 3. Threat model

### Assets

- Authenticated MCP tool surface (AST query, SAST, queue visibility)
- Private container images (GHCR / optional Hub)
- MCP bearer token, registry PATs, GCP project identity
- Symbotree source / promote path integrity (`main` must not be silently mutated)

### Adversaries / misuse

| Threat | Mitigation |
|--------|------------|
| Unauthenticated internet scrape of `/mcp/tools` or `/rpc` | Mandatory Bearer; AUTONOMY-1502 already refuses public exposure |
| Stolen/weak MCP token | High-entropy token in Secret Manager; rotate on leak; constant-time compare (CLI-1102) |
| Tool abuse → AST surgery / eBPF attach from public URL | Edge denylist for mutators; no eBPF on Cloud Run |
| Secret leakage via git/chat/CI logs | Secret-handling rules (D8); no PATs in docs |
| Image supply-chain swap | GHCR private package; authenticated pulls; CI-1004 release tags |
| Cost / DoS via cold-start spam | Free-tier budget alarms (CLOUD-1606); optional Armor/IAP later; scale-to-zero + short timeouts |
| Silent `main` promote from Cloud Run | Closed-loop apply off public edge; AUTONOMY-1506 sandbox/PR-only discipline preserved |

### Trust boundaries

1. **Cursor laptop** → HTTPS → Cloud Run edge (untrusted network; token required).
2. **Cloud Run service account** → pull image / read MCP secret (least privilege).
3. **GitHub Actions** → publish GHCR (+ optional Hub) using Actions secrets / `GITHUB_TOKEN`.
4. **Actions soak runner** → separate from public edge; may use broader autonomy allowlist locally.

---

## 4. In-scope vs out-of-scope

### In scope for CLOUD-1601 (this ADR)

- Registry primary/mirror decision
- Cloud Run vs Actions soak split
- Free-tier CPU/mem/timeout/cold-start/no-eBPF envelope
- Threat model + edge allowlist principles
- Secret-handling rules
- Ticket boundary for CLOUD-1602..1606
- Operator checklist (human; no credentials in repo)

### Deferred to later tickets (do not implement here)

| Ticket | Work |
|--------|------|
| **CLOUD-1602** | Multi-registry publish (optional Docker Hub mirror via Actions secrets; dry-run) — see [`CLOUD-1602-multi-registry-publish.md`](./CLOUD-1602-multi-registry-publish.md) |
| **CLOUD-1603** | Cloud Run service (`symbotreed` on `$PORT`, health, Terraform/gcloud skeleton) |
| **CLOUD-1604** | Secret Manager wiring + `autonomy-edge` allowlist enforcement |
| **CLOUD-1605** | Cursor HTTPS MCP pack + bridge cold-start/401 retries |
| **CLOUD-1606** | Live dress rehearsal + free-tier ops runbook |

### Explicitly out of scope for CLOUD-1600 / this ADR

- Replacing AUTONOMY-1501 5-hour soak with Cloud Run
- Public unauthenticated MCP
- Force-push / silent promote to `main` from Cloud Run
- Full INSTRUMENT-60x / bpftime attach inside Cloud Run
- BOOTSTRAP-702 PGO rework; disabling Z3/BMC/decoder gates
- Storing DOCKERHUB/GCP/MCP secrets in the repository
- Interactive `docker login` in agents
- OVERSEER-1400 compliance ticket replacement

---

## 5. Operator checklist (human)

Complete before/during CLOUD-1602..1606. **Do not paste secrets into chat or PRs.**

1. **Revoke** any Docker Hub PAT that was ever pasted into chat; create a new least-privilege PAT (single private repo Read/Write/Delete only).
2. Store Hub credentials only as GitHub Actions secrets `DOCKERHUB_USERNAME` + `DOCKERHUB_TOKEN`.
3. Create/select a GCP project; enable Cloud Run + Secret Manager APIs.
4. Prefer **Workload Identity Federation** from GitHub Actions over long-lived service-account JSON keys.
5. Generate a high-entropy MCP bearer token; store in Secret Manager; inject at Cloud Run runtime (CLOUD-1604).
6. Confirm GHCR package remains private; treat Hub mirror as private.
7. After CLOUD-1606, point Cursor MCP config at the HTTPS Cloud Run URL (never commit the live token).
8. Keep AUTONOMY-1501 soak on Actions for long-running / restart / probe validation.

---

## 6. Acceptance (CLOUD-1601 DoD)

- [x] ADR exists under `docs/project-files/06-cloud-hosted/` with registry, topology, free-tier envelope, threat model, secrets rules, and operator checklist.
- [x] GHCR primary + optional Docker Hub mirror decision recorded.
- [x] Cloud Run = Cursor MCP edge; Actions soak remains AUTONOMY-1501.
- [x] Edge allowlist vs mutator denylist principles recorded.
- [x] In-scope / out-of-scope for CLOUD-1602..1606 explicit.
- [x] No Docker Hub login, GCP deploy, registry credentials, or plaintext tokens in repo.
- [x] Catalog marks CLOUD-1601 implemented; next open advances to CLOUD-1602.

---

## 7. References

- Epic brief: [`CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md`](./CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md)
- Remote MCP auth / allowlist: [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- CI-1004 publish: `.github/workflows/release.yml`, `Dockerfile`
- AUTONOMY-1501 soak: `.github/workflows/soak-deploy.yml`, `scripts/soak_runtime.sh`
- Catalog: `agents/tickets.yaml` (phase 7 / CLOUD-1600)
