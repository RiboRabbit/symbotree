# CLOUD-1606 | Live Dress Rehearsal & Free-Tier Ops Runbook

**Type:** Ops runbook + short hosted smoke  
**Status:** Implemented  
**Epic:** CLOUD-1600  
**Depends on:** CLOUD-1605 Cursor HTTPS pack, CLOUD-1604 secrets/edge allowlist, CLOUD-1603 Cloud Run service  
**Owner role:** Principal Architect  

---

## 1. Verdict

CLOUD-1600 closes with a **short hosted dress rehearsal** against the live Cloud Run MCP edge: `tools/list` → `query_ast_node` → `run_sast_scan` over HTTPS with Bearer auth. This is **not** a replacement for the AUTONOMY-1501 5-hour Actions soak (ADR D3). When GCP credentials / live tokens are absent, the same script runs a structural `--dry-run` mock that proves the E2E contract offline.

| Surface | Contract |
|---------|----------|
| E2E smoke | `scripts/smoke_live_dress_rehearsal.py` (live or `--dry-run`) |
| Structural validate | `scripts/validate_live_dress_rehearsal.sh` (no GCP required) |
| Fixture in image | `/work/samples/hello/hello.py` (Dockerfile) |
| Auth | `SYMBOTREE_RPC_TOKEN` from Secret Manager / local store only |
| Allowlist | Unchanged `autonomy-edge` (CLOUD-1604) |

Aligned with CLOUD-1601 ADR **D2** (topology), **D3** (soak vs edge), **D4** (free-tier / cold start), **D7** (auth).

---

## 2. End-to-end DoD path

### Offline structural dry-run (CI / agents without GCP)

```bash
# Mock HTTPS edge: tools/list → query_ast_node → run_sast_scan + mutator -32003
python3 scripts/smoke_live_dress_rehearsal.py --dry-run

# Full structural pack (docs + Dockerfile fixture + dry-run mock + secret hygiene):
bash scripts/validate_live_dress_rehearsal.sh
```

Expect JSON with `"ok": true`, `"mode": "dry-run-mock"`, and
`tools_list_ok` / `query_ast_node_ok` / `run_sast_scan_ok` / `mutator_denied_32003`.

### Operator live mode (gated)

**Never paste tokens into git, chat, or PR bodies.**

```bash
export SYMBOTREE_REMOTE_URL="https://<cloud-run-url>"   # e.g. *.run.app
export SYMBOTREE_RPC_TOKEN="…"   # from Secret Manager symbotree-mcp-rpc-token

# Optional: override fixture if your revision uses a different path
# export SYMBOTREE_DRESS_FIXTURE=/work/samples/hello/hello.py

python3 scripts/smoke_live_dress_rehearsal.py
# or:
bash scripts/validate_live_dress_rehearsal.sh --live
```

Live path asserts:

1. `GET /health` → 200 without relying on a valid MCP token  
2. Bad Bearer → HTTP **401** (no cold-start retry success)  
3. `tools/list` includes `query_ast_node` + `run_sast_scan`  
4. `tools/call` `query_ast_node` on `/work/samples/hello/hello.py` → `ok` + `node_count > 0`  
5. `tools/call` `run_sast_scan` on the same path → `ok`  
6. `execute_ast_surgery` → JSON-RPC **`-32003`**

### Cursor client path

Use the CLOUD-1605 HTTPS pack example
([`cursor-mcp-cloud-run.json.example`](./cursor-mcp-cloud-run.json.example)):

1. Point `--url` at the Cloud Run HTTPS hostname.  
2. Set `SYMBOTREE_RPC_TOKEN` in Cursor env (local secret store).  
3. From Cursor: list tools, then call `query_ast_node` and `run_sast_scan`
   with `path=/work/samples/hello/hello.py` and
   `cache=/tmp/symbotree-dress-rehearsal-cache.db`.

### Image fixture note

Runtime images built after CLOUD-1606 include
`/work/samples/hello/hello.py`. Revisions deployed **before** that label must
be rebuilt/redeployed (or pass `--fixture-path` to a path that exists in that
revision) before live `query_ast_node` / `run_sast_scan` can succeed.

---

## 3. Free-tier ops runbook

### Cold-start expectations (ADR D4)

| Item | Expectation |
|------|-------------|
| `min-instances` | `0` (scale-to-zero) |
| First request after idle | Multi-second wake; bridge retries HTTP **502/503/504** + connect timeouts (CLOUD-1605) |
| Steady interactive use | Sub-second once warm; keep tool work under the **60s** request timeout |
| `/health` | Unauthenticated liveness for Cloud Run probes |
| Not a soak | Do **not** use Cloud Run cold-start probing as AUTONOMY-1501 health |

### Monthly free-tier / credit headroom

Treat Cloud Run always-free / promotional credit quotas as **operator-owned**
and region-specific (they change over time). For the hosted MCP edge envelope:

| Knob | Hosted default | Budget note |
|------|----------------|-------------|
| CPU | 1 vCPU | Stay on free-tier-friendly size |
| Memory | 512Mi (bump 1–2Gi only if OOM) | Larger RAM burns credit faster |
| Max instances | `3` | Caps runaway fan-out |
| Concurrency | `20` | Interactive Cursor, not soak fan-out |
| Timeout | `60s` | Bounds cost per request |
| Min instances | `0` | Avoids idle burn; accepts cold starts |

**Headroom practice:**

1. After dress rehearsal, check Cloud Run request count + billable time in the
   GCP console (or `gcloud run services describe`) for the service.  
2. Keep monthly interactive Cursor traffic well under the always-free CPU/request
   allotment; treat soak/regression loads as Actions-only (AUTONOMY-1501).  
3. Optional: set a GCP budget alert on the project (billing → budgets) at a
   low threshold so scale-to-zero spam surfaces early (ADR threat model).  
4. If credit headroom shrinks, lower `max-instances`, keep memory at 512Mi, and
   leave `min-instances=0`.

### Disable the service

```bash
# Stop serving traffic (IAM invoker retained; app still requires Bearer):
gcloud run services update symbotreed-mcp \
  --region=us-central1 \
  --project="$GCP_PROJECT" \
  --no-traffic

# Or delete the service entirely (destructive):
# gcloud run services delete symbotreed-mcp --region=us-central1 --project="$GCP_PROJECT"
```

Also rotate / disable the Secret Manager version if the token may have leaked
(see CLOUD-1604 rotation runbook).

### Rollback = previous image revision / traffic to 0

```bash
# List revisions:
gcloud run revisions list \
  --service=symbotreed-mcp \
  --region=us-central1 \
  --project="$GCP_PROJECT"

# Split 100% traffic back to a known-good revision:
gcloud run services update-traffic symbotreed-mcp \
  --region=us-central1 \
  --project="$GCP_PROJECT" \
  --to-revisions=REVISION_NAME=100

# Emergency: send all traffic to zero (disable edge):
gcloud run services update-traffic symbotreed-mcp \
  --region=us-central1 \
  --project="$GCP_PROJECT" \
  --to-revisions=REVISION_NAME=0
# Prefer --no-traffic / update with no ready revision when fully disabling.
```

Rollback is **image revision / traffic split** only — never force-push promote
from Cloud Run, and never replace AUTONOMY-1501 soak with this edge.

---

## 4. Validation surfaces (no GCP credentials)

| Surface | What it proves |
|---------|----------------|
| `scripts/validate_live_dress_rehearsal.sh` | Runbook markers + smoke contract + Dockerfile fixture + dry-run mock + secret hygiene |
| `scripts/smoke_live_dress_rehearsal.py --dry-run` | E2E tools/list → query → SAST against local HTTPS mock |
| LangGraph `live_dress_rehearsal` node | Concurrent structural checks (no live Cloud Run URL) |
| Operator `--live` | Same E2E against real Cloud Run when env token + URL present |

```bash
bash scripts/validate_live_dress_rehearsal.sh
```

---

## 5. Secret hygiene

Aligned with CLOUD-1601 **D8** / CLOUD-1604:

- Token only via env `SYMBOTREE_RPC_TOKEN` or operator secret store.  
- Docs name secret **ids** (`symbotree-mcp-rpc-token`) — never values.  
- Do not commit live Cloud Run tokens, GCP keys, or Docker Hub PATs.  
- Rotate per CLOUD-1604 if a value ever appears in chat/logs.

---

## 6. Out of scope

- Replacing AUTONOMY-1501 5h soak with Cloud Run  
- Reworking Secret Manager / autonomy-edge / bridge auth beyond rehearsal needs  
- Public unauthenticated MCP  
- Storing DOCKERHUB/GCP/MCP secrets in git  
- Force-push promote from Cloud Run  
- Post–CLOUD-1606 feature work on CLOUD-1600  

---

## 7. Acceptance (CLOUD-1606 DoD)

- [x] Documented/scripted E2E: `tools/list` + `query_ast_node` + `run_sast_scan` (live gate + dry-run when credentials absent)  
- [x] Ops runbook: cold-start, free-tier/credit headroom, disable, rollback (previous revision / traffic to 0)  
- [x] Distinct from AUTONOMY-1501 soak — short hosted smoke only  
- [x] No plaintext tokens in repo; reuse CLOUD-1605 bridge + CLOUD-1603/1604 skeletons  
- [x] LangGraph `live_dress_rehearsal` structural node without GCP credentials  
- [x] Catalog marks CLOUD-1606 implemented; CLOUD-1600 next-open advances to **none**  

---

## 8. References

- ADR: [`CLOUD-1601-hosted-mcp-adr.md`](./CLOUD-1601-hosted-mcp-adr.md) (D2/D3/D4/D7)  
- Epic brief: [`CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md`](./CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md)  
- Cloud Run service: [`CLOUD-1603-cloud-run-mcp-service.md`](./CLOUD-1603-cloud-run-mcp-service.md)  
- Secrets / edge: [`CLOUD-1604-secrets-edge-allowlist.md`](./CLOUD-1604-secrets-edge-allowlist.md)  
- Cursor HTTPS pack: [`CLOUD-1605-cursor-https-pack.md`](./CLOUD-1605-cursor-https-pack.md)  
- Bridge: `scripts/cursor_remote_mcp.py`  
- Catalog: `agents/tickets.yaml` (CLOUD-1606)  
