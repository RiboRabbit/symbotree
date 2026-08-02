# CLOUD-1603 | Cloud Run MCP Service (Daemon Entrypoint, Health, PORT Binding)

**Type:** Packaging / edge deploy skeleton  
**Status:** Implemented  
**Epic:** CLOUD-1600  
**Depends on:** CLOUD-1601 ADR, CLOUD-1602 multi-registry, AUTONOMY-1502 remote MCP  
**Owner role:** Principal Architect  

---

## 1. Verdict

The Symbotree runtime image can host the AUTONOMY-1502 remote MCP/API gateway on Google Cloud Run by binding `symbotreed` to **`0.0.0.0:$PORT`** via a dedicated entrypoint. Free-tier knobs from CLOUD-1601 ADR (D4/D5) are documented in both `gcloud` and Terraform skeletons. Secret Manager token injection and `autonomy-edge` are delivered in **CLOUD-1604** (this ticket only established the PORT/entrypoint skeleton).

| Surface | Auth | Notes |
|---------|------|-------|
| `GET /health` | none | Cloud Run startup/liveness probe |
| `GET /mcp/tools` | Bearer / `X-Symbotree-Token` | AUTONOMY-1502 |
| `POST /rpc` | Bearer / `X-Symbotree-Token` | AUTONOMY-1502 |

---

## 2. Entrypoint & PORT contract

### Image packaging

- Default image `ENTRYPOINT` remains `symbotree` (CI-1004 / soak overrides unchanged).
- Cloud Run command overrides to `/usr/local/bin/cloud_run_entrypoint.sh`.
- Script source: [`scripts/cloud_run_entrypoint.sh`](../../../scripts/cloud_run_entrypoint.sh).
- Dockerfile copies the entrypoint and labels health path `/health`.

### Bind precedence (daemon)

1. `--listen HOST:PORT`
2. `SYMBOTREE_LISTEN`
3. Cloud Run `PORT` → `0.0.0.0:$PORT` (CLOUD-1603)
4. none (UNIX socket only)

The entrypoint sets `SYMBOTREE_LISTEN=0.0.0.0:$PORT` when unset, and keeps `SYMBOTREE_SOCK` on a writable `/tmp` path.

### Local smoke (no GCP)

```bash
# Structural checks (no credentials):
bash scripts/validate_cloud_run_service.sh

# Daemon PORT path (AUTONOMY-1502 contract):
PORT=8080 SYMBOTREE_RPC_TOKEN=local-only-test \
  symbotreed --socket /tmp/symbotree.sock --allow-tools autonomy
# → GET /health 200 without auth; /mcp/tools + /rpc require Bearer
```

---

## 3. Free-tier service skeleton

Aligned with CLOUD-1601 ADR **D4** / **D5**:

| Knob | Default | Source |
|------|---------|--------|
| Region | `us-central1` | ADR D5 |
| CPU | 1 vCPU | ADR D4 |
| Memory | `512Mi` (bump 1–2Gi if OOM) | ADR D4 |
| min instances | `0` (scale-to-zero) | ADR D4 |
| max instances | `3` | modest Cursor edge |
| Concurrency | `20` (ADR 10–40) | ADR D4 |
| Timeout | `60s` | ADR D4 |
| Port | `8080` | Cloud Run `PORT` |
| Image | `ghcr.io/<owner>/symbotree:<tag>` | GHCR primary (CLOUD-1602) |
| Privileged / eBPF | unavailable | ADR D4 |

### gcloud

```bash
# Print command only (no GCP auth required):
bash deploy/cloud-run/gcloud_deploy.sh --dry-run

# Live deploy (operator; requires gcloud auth + project):
GCP_PROJECT=my-project IMAGE=ghcr.io/<owner>/symbotree:v1.2.3 \
  bash deploy/cloud-run/gcloud_deploy.sh
```

`--allow-unauthenticated` is **Cloud Run IAM only** so Cursor can hit the HTTPS URL. App-layer Bearer auth remains mandatory (ADR D7). Do not confuse IAM invoker with MCP token auth.

### Terraform

```bash
cd deploy/cloud-run/terraform
terraform init
terraform plan \
  -var="project_id=$GCP_PROJECT" \
  -var="image=ghcr.io/<owner>/symbotree:<tag>"
```

Probes use `GET /health`. MCP token env/Secret Manager + `autonomy-edge` are wired in CLOUD-1604.

---

## 4. Image pull preference

| Source | Role |
|--------|------|
| `ghcr.io/<owner>/symbotree:<tag>` | **Primary** (CLOUD-1601 D1 / CLOUD-1602) |
| `docker.io/<user>/symbotree:<tag>` | Optional Hub mirror when Hub secrets exist |

No interactive `docker login` in agents. Registry pull credentials for Cloud Run stay in Secret Manager / GCP (operator), never in git.

---

## 5. Secret hygiene

Aligned with CLOUD-1601 **D8**:

- Never commit `SYMBOTREE_RPC_TOKEN`, Docker Hub PATs, or GCP keys.
- CLOUD-1604 wires Secret Manager → `SYMBOTREE_RPC_TOKEN` (see that ticket).
- Docs may name secret **keys**; they must not contain secret **values**.

---

## 6. Validation surfaces

| Surface | What it proves |
|---------|----------------|
| `scripts/validate_cloud_run_service.sh` | Entrypoint/`$PORT`/health + gcloud/Terraform free-tier knobs; gcloud `--dry-run` without GCP |
| Daemon unit/integration tests | `PORT` → `0.0.0.0:$PORT`; `/health` open; `/mcp/tools`+`/rpc` 401 without token |
| LangGraph `cloud_run_service` node | Concurrent structural checks (no GCP credentials) |

---

## 7. Out of scope (later tickets)

- **CLOUD-1604** — Secret Manager MCP token + `autonomy-edge` allowlist
- **CLOUD-1605** — Cursor HTTPS pack + cold-start retries
- **CLOUD-1606** — Live dress rehearsal / ops runbook
- Interactive `docker login`; plaintext secrets in git
- Public unauthenticated MCP; replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions or CLOUD-1602 registry wiring

---

## 8. Acceptance (CLOUD-1603 DoD)

- [x] Cloud Run-ready entrypoint starts `symbotreed` on `0.0.0.0:$PORT`
- [x] `/health` unauthenticated; `/mcp/tools` + `/rpc` token-gated
- [x] gcloud + Terraform skeletons document free-tier knobs (min-instances=0, concurrency, timeout, memory, us-central1, 1 vCPU, 512Mi)
- [x] Prefer GHCR image; Hub optional; no interactive docker login; no secrets in repo
- [x] Docs under `docs/project-files/06-cloud-hosted/` aligned with CLOUD-1601 ADR
- [x] Catalog marks CLOUD-1603 implemented; next open advances to CLOUD-1604

---

## 9. References

- ADR: [`CLOUD-1601-hosted-mcp-adr.md`](./CLOUD-1601-hosted-mcp-adr.md) (D2 topology, D4 free-tier, D5 region, D7 auth)
- Registry: [`CLOUD-1602-multi-registry-publish.md`](./CLOUD-1602-multi-registry-publish.md)
- Epic: [`CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md`](./CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md)
- Remote MCP: [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- Entrypoint: `scripts/cloud_run_entrypoint.sh`
- Deploy: `deploy/cloud-run/`
- Catalog: `agents/tickets.yaml` (phase 7 / CLOUD-1603)
