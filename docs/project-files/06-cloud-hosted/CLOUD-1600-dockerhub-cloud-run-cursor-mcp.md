# CLOUD-1600 | Hosted Cursor MCP Runtime (Docker Hub + Cloud Run)

**Type:** Epic (post–AUTONOMY-1500)  
**Status:** Complete (CLOUD-1601..1606 implemented; next-open = none)  
**Owner role:** Principal Architect  
**Depends on:** CI-1004 (GHCR image), AUTONOMY-1501 (soak deploy patterns), AUTONOMY-1502 (remote MCP/API + Cursor bridge), AUTONOMY-1506 (closed-loop promote discipline)

---

## 1. Verdict

**Yes — this is feasible**, and it is the natural next productization step after AUTONOMY-1500.

Symbotree already has:

- a production multi-arch runtime image (`Dockerfile`, CI-1004 → `ghcr.io`)
- an authenticated remote MCP/HTTP gateway (`symbotreed --listen`, AUTONOMY-1502)
- a Cursor stdio bridge (`scripts/cursor_remote_mcp.py`)
- least-privilege autonomy tool allowlists + token auth

What remains is **packaging that gateway as a durable hosted edge** that Cursor can reach over HTTPS, with free-tier cost/ops guardrails.

### Recommended target shape

```text
GitHub Actions (CI-1004)
        │
        ├─► ghcr.io/<owner>/symbotree:<tag>          (primary; already exists)
        └─► docker.io/riborabbit/symbotree:<tag>     (optional private mirror)
                    │
                    ▼
         Google Cloud Run (service: symbotreed MCP)
                    │  HTTPS + Bearer token
                    ▼
         Cursor ←── scripts/cursor_remote_mcp.py (stdio bridge)
```

**Do not** treat Cloud Run free tier as a replacement for the multi-hour AUTONOMY-1501 soak. Soak stays on Actions / dedicated VM. Cloud Run hosts the **Cursor-facing MCP/API edge**.

---

## 2. Why this fits (and where free tier bites)

| Surface | Fit | Notes |
|---------|-----|-------|
| Docker Hub free private repo | Good | One private repo is enough for `riborabbit/symbotree`. Prefer **GitHub Actions secrets** for login — never commit PATs. |
| Existing GHCR publish | Better primary | Already wired in `release.yml`. Keep GHCR canonical; Docker Hub is an optional pull mirror for Cloud Run / external consumers. |
| Cloud Run free tier | Good for MCP edge | Request/response JSON-RPC (`/health`, `/mcp/tools`, `/rpc`) maps cleanly. Cold starts are acceptable for interactive Cursor use. |
| Long-lived soak / eBPF probes | Poor on free Cloud Run | Keep AUTONOMY-1501 soak on Actions. Cloud Run will not substitute INSTRUMENT/bpftime rootless attach in production free tier. |
| Closed-loop promote (1506) | Optional later | Hosted MCP can expose analyze/queue/heal **dry-run**; apply/promote should remain gated and preferably off the public edge until threat model says otherwise. |

### Free-tier constraints to design for

1. **Cold starts** — scale-to-zero means first Cursor call may take several seconds; bridge must retry/timeout gracefully.
2. **CPU / memory** — start with 1 vCPU / 512Mi–1Gi; parse/SAST of large trees may need 1–2Gi.
3. **Request timeout** — keep MCP tool calls bounded; reject unbounded surgery on the public edge.
4. **No privileged / host eBPF** — Cloud Run cannot host bpftime attach; keep those tools off the hosted allowlist.
5. **Secrets** — MCP bearer token + registry credentials in Secret Manager / GitHub Actions secrets only.
6. **Egress / pull limits** — Docker Hub free pull rate limits; prefer Artifact Registry or GHCR→Cloud Run if Hub throttles.

---

## 3. Security posture (non-negotiable)

1. **Never** put Docker Hub / GCP / MCP tokens in git, tickets, chat, or PR bodies.
2. Hosted allowlist defaults to **autonomy-readonly edge**:
   - allow: `query_ast_node`, `run_sast_scan`, `list_*` telemetry/queue read tools
   - deny on public edge initially: `execute_ast_surgery`, probe attach/detach, USDT inject, and (until explicitly approved) `run_closed_loop` apply mode
3. Mandatory Bearer / `X-Symbotree-Token` (existing AUTONOMY-1502 contract).
4. Prefer Cloud Run **ingress = all** only with strong token entropy; later add Cloud Armor / IAP if abuse appears.
5. Rotate any token that has ever been pasted into chat or logs.
6. No unauthenticated `/mcp/tools` or `/rpc` (already enforced).

---

## 4. Ticket plan

| ID | Title | Priority | Intent |
|----|-------|----------|--------|
| **CLOUD-1601** | Hosted MCP Architecture, Threat Model & Free-Tier Decision Record | 54 | Architect ADR: GHCR vs Docker Hub, Cloud Run topology, allowlist, cost envelope |
| **CLOUD-1602** | Multi-Registry Publish (GHCR primary + Docker Hub private mirror) | 55 | CI publish path using Actions secrets; no interactive `docker login` in agents |
| **CLOUD-1603** | Cloud Run MCP Service (daemon entrypoint, health, PORT binding) | 56 | Image/cmd for `symbotreed --listen 0.0.0.0:$PORT`; Cloud Run service YAML/Terraform |
| **CLOUD-1604** | Secrets, Auth Hardening & Edge Allowlist | 57 | Secret Manager + autonomy edge allowlist; public-edge denylist for mutators |
| **CLOUD-1605** | Cursor Connectivity Pack (HTTPS MCP bridge + docs) | 58 | Production `cursor-mcp.json` against Cloud Run URL; bridge retries/timeouts |
| **CLOUD-1606** | Live Dress Rehearsal & Free-Tier Ops Runbook | 59 | E2E: Cursor/tools client hits live Cloud Run; budget alarms; rollback |

### Dependencies

```text
CLOUD-1601
   ├─► CLOUD-1602 (registry)
   └─► CLOUD-1603 (Cloud Run service)
            └─► CLOUD-1604 (secrets/allowlist)
                     └─► CLOUD-1605 (Cursor pack)
                              └─► CLOUD-1606 (live DoD)
```

CI-1004 + AUTONOMY-1502 are hard prerequisites (already implemented).

---

## 5. Per-ticket acceptance sketches

### CLOUD-1601 — ADR / threat model
- Written decision record covering registry choice, Cloud Run region, CPU/mem, allowlist, what stays on Actions soak.
- Explicit “out of scope”: replacing AUTONOMY-1501 5h soak; public unauthenticated MCP; force-push promote from Cloud Run.

### CLOUD-1602 — Multi-registry publish
- Extend release/publish workflow to optionally push `docker.io/<user>/symbotree:{tag,latest}` when `DOCKERHUB_USERNAME` + `DOCKERHUB_TOKEN` secrets exist.
- Dry-run validates tags/names without publishing.
- GHCR remains primary; Hub failure must not break GHCR release.

### CLOUD-1603 — Cloud Run MCP service
- Runtime image (or cmd override) starts `symbotreed` listening on `$PORT` (Cloud Run contract).
- `/health` returns 200 without auth; `/mcp/tools` and `/rpc` require auth.
- Deploy via `gcloud` or Terraform with documented free-tier knobs (`--min-instances=0`, concurrency, timeout).

### CLOUD-1604 — Secrets & edge allowlist
- MCP token in Secret Manager; mounted/env-injected at runtime.
- Hosted allowlist preset (e.g. `autonomy-edge`) documented; mutators rejected `-32003`.
- Rotation runbook (no plaintext tokens in repo).

### CLOUD-1605 — Cursor pack
- Example MCP config pointing at `https://<cloud-run-url>`.
- Bridge handles TLS + 401 vs cold-start retries.
- Local smoke script against staged URL.

### CLOUD-1606 — Live dress rehearsal (implemented)
- From a clean Cursor / client: `tools/list` → `query_ast_node` → `run_sast_scan` against live service.
- Cost/ops notes: expected cold start, monthly free-tier headroom, how to disable the service.
- Rollback = redeploy previous image revision / traffic split to 0.
- Delivered in [`CLOUD-1606-live-dress-rehearsal.md`](./CLOUD-1606-live-dress-rehearsal.md) +
  `scripts/smoke_live_dress_rehearsal.py` (operator live gate + `--dry-run` when credentials absent).

---

## 6. Suggested implementation order for agents

1. Land CLOUD-1601 ADR only (no cloud credentials required).
2. CLOUD-1602 with GitHub secrets `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN` (operator-provided; never in chat).
3. CLOUD-1603/1604 with GCP project + `gcloud auth` / WIF (preferred over long-lived JSON keys).
4. CLOUD-1605 docs + bridge hardening.
5. CLOUD-1606 live DoD with short smoke (not 5h soak).

---

## 7. Out of scope for CLOUD-1600

- Reworking BOOTSTRAP-702 PGO or AUTONOMY-1505 Shadow Graph internals
- Unattended force-push to `main` from Cloud Run
- Public unauthenticated MCP exposure
- Full INSTRUMENT-60x / bpftime attach inside Cloud Run
- Replacing OVERSEER-1400 compliance tickets
- Storing registry/GCP/MCP secrets in the repository or epic docs

---

## 8. Operator checklist (human)

1. **Revoke any Docker Hub PAT that was pasted into chat** and create a new one with least privilege (Read/Write/Delete on the single private repo only).
2. Store the new PAT only as GitHub Actions secret `DOCKERHUB_TOKEN` (plus `DOCKERHUB_USERNAME`).
3. Create/select a GCP project; enable Cloud Run + Secret Manager APIs.
4. Prefer Workload Identity Federation from GitHub Actions over downloading service-account JSON.
5. Generate a high-entropy MCP bearer token; store in Secret Manager; never commit it.
6. After CLOUD-1606, point Cursor MCP config at the HTTPS service URL.

---

## 9. Success definition for the epic

Cursor (local) can list Symbotree MCP tools and invoke at least `query_ast_node` + one read-only analysis tool against a **live Cloud Run** deployment of `symbotreed`, pulling a private image published via CI, with auth enforced and free-tier knobs documented — without silent main mutations or secret leakage.

**Epic closed:** CLOUD-1601..1606 are implemented. Catalog `next_open` advances to **none**. No post-1606 feature work on CLOUD-1600; AUTONOMY-1501 soak remains on Actions.
