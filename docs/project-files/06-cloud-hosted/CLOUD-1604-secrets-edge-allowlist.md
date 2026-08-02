# CLOUD-1604 | Secrets, Auth Hardening & Edge Allowlist

**Type:** Secrets / auth hardening / edge allowlist  
**Status:** Implemented  
**Epic:** CLOUD-1600  
**Depends on:** CLOUD-1601 ADR (D6/D7/D8), CLOUD-1603 Cloud Run service, AUTONOMY-1502 remote MCP  
**Owner role:** Principal Architect  

---

## 1. Verdict

The hosted Cursor MCP edge now wires the MCP bearer token through **GCP Secret Manager → Cloud Run env injection** and enforces the stricter **`autonomy-edge`** allowlist on the public URL. Mutators and closed-loop apply are denied with JSON-RPC **`-32003`**. No plaintext tokens live in the repo; rotation is documented by secret **keys/names** only.

| Surface | Auth | Allowlist |
|---------|------|-----------|
| `GET /health` | none | n/a (liveness) |
| `GET /mcp/tools` | Bearer / `X-Symbotree-Token` | `autonomy-edge` |
| `POST /rpc` | Bearer / `X-Symbotree-Token` | `autonomy-edge` |

Aligned with CLOUD-1601 ADR **D6** (edge allowlist), **D7** (auth), **D8** (Secret Manager rules).

---

## 2. Secret Manager → env injection

### Secret resource (name only)

| Item | Value |
|------|-------|
| Secret id | `symbotree-mcp-rpc-token` (override via `MCP_TOKEN_SECRET_ID`) |
| Version | `latest` (pin a numeric version after rotation if desired) |
| Injected env | `SYMBOTREE_RPC_TOKEN` |
| Alternative | `SYMBOTREE_RPC_TOKEN_FILE` (file mount; same auth contract) |

**Never** commit the token value, put it in tickets/chat/PR bodies, or log it.

### Operator: create + add a version (offline)

```bash
# Create the secret shell (Terraform may already create it):
gcloud secrets create symbotree-mcp-rpc-token \
  --replication-policy=automatic \
  --project="$GCP_PROJECT"

# Add a high-entropy version (stdin; do not echo into shell history):
openssl rand -hex 32 | gcloud secrets versions add symbotree-mcp-rpc-token \
  --data-file=- \
  --project="$GCP_PROJECT"
```

### gcloud deploy skeleton

```bash
# Dry-run prints --set-secrets without calling GCP:
bash deploy/cloud-run/gcloud_deploy.sh --dry-run

# Live (operator):
GCP_PROJECT=my-project IMAGE=ghcr.io/<owner>/symbotree:<tag> \
  bash deploy/cloud-run/gcloud_deploy.sh
```

The skeleton passes:

- `--set-env-vars=SYMBOTREE_ALLOW_TOOLS=autonomy-edge`
- `--set-secrets=SYMBOTREE_RPC_TOKEN=symbotree-mcp-rpc-token:latest`

Cloud Run IAM `--allow-unauthenticated` remains **invoker-only**; app-layer Bearer auth is still mandatory (ADR D7).

### Terraform skeleton

```bash
cd deploy/cloud-run/terraform
terraform init
terraform plan \
  -var="project_id=$GCP_PROJECT" \
  -var="image=ghcr.io/<owner>/symbotree:<tag>"
```

`main.tf` references Secret Manager via `value_source.secret_key_ref` for `SYMBOTREE_RPC_TOKEN`, grants `roles/secretmanager.secretAccessor` to the runtime service account, and defaults `allow_tools` to `autonomy-edge`. No secret **values** appear in `.tf` / `.tfvars` committed to git.

---

## 3. `autonomy-edge` allowlist (ADR D6)

Preset name: **`autonomy-edge`** (`--allow-tools autonomy-edge` / `SYMBOTREE_ALLOW_TOOLS=autonomy-edge`).

Cloud Run entrypoint defaults to this preset. Soak / private Actions may continue using broader `autonomy` locally — that does **not** authorize the same surface on the public HTTPS edge.

### Allowed (public Cloud Run edge)

- `query_ast_node`
- `run_sast_scan`
- `list_probe_targets`
- `list_stale_objects`
- `list_telemetry_events`
- `drain_probe_telemetry`
- `list_heal_queue`
- `list_promote_status`

### Denied (JSON-RPC `-32003`)

- `execute_ast_surgery`
- `attach_bpftime_probes` / `detach_bpftime_probes`
- `inject_usdt_markers` / `attach_usdt_probes`
- `ingest_heal_queue`
- `run_closed_loop` (closed-loop apply remains gated / off-edge until explicitly approved)
- `--allow-tools all` on the public URL (operators must not set this for hosted edge)

Denied tools are hidden from `tools/list` and rejected on `tools/call` with `-32003` (AUTONOMY-1502 contract).

---

## 4. Token rotation runbook (keys/names only)

Rotate when a token may have leaked (chat, logs, screenshots) or on a scheduled cadence.

1. **Generate** a new high-entropy token offline (`openssl rand -hex 32`). Do not paste into chat/PRs.
2. **Add a new Secret Manager version** to `symbotree-mcp-rpc-token` (`gcloud secrets versions add … --data-file=-`).
3. **Redeploy / revise** Cloud Run so new instances pick up `latest` (or pin `MCP_TOKEN_SECRET_VERSION` / Terraform `mcp_token_secret_version` to the new version number).
4. **Update Cursor / clients** with the new bearer (local env / secret store — never commit).
5. **Disable the previous version** after clients move (`gcloud secrets versions disable VERSION`).
6. **Verify** `/health` still 200 without auth; `/mcp/tools` returns 401 without Bearer and 200 with the new token.
7. If the old value appeared in chat/logs, treat it as compromised and skip reuse.

Secret **names** referenced by ops:

| Name | Purpose |
|------|---------|
| `symbotree-mcp-rpc-token` | MCP bearer (`SYMBOTREE_RPC_TOKEN`) |
| `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN` | Actions-only Hub mirror (CLOUD-1602; not Cloud Run runtime) |
| `SYMBOTREE_ALLOW_TOOLS` | Non-secret env; hosted default `autonomy-edge` |

---

## 5. Validation surfaces (no GCP credentials)

| Surface | What it proves |
|---------|----------------|
| `scripts/validate_secrets_edge.sh` | Secret Manager wiring refs + autonomy-edge preset + mutator denylist + rotation runbook + secret hygiene |
| Daemon unit tests | `autonomy-edge` allows query/SAST/`list_*`; denies mutators + `run_closed_loop` |
| Daemon integration | tools/call mutators → `-32003` under `autonomy-edge` |
| LangGraph `secrets_edge` node | Concurrent structural checks (no GCP credentials) |

```bash
bash scripts/validate_secrets_edge.sh
```

---

## 6. Out of scope (later tickets)

- **CLOUD-1605** — Cursor HTTPS pack + cold-start / 401 retries
- **CLOUD-1606** — Live dress rehearsal / free-tier ops runbook
- Interactive `docker login`; plaintext secrets in git
- Public unauthenticated MCP; replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions; reworking CLOUD-1602 registry or CLOUD-1603 PORT/entrypoint beyond secret/allowlist injection
- Enabling closed-loop apply on the public edge

---

## 7. Acceptance (CLOUD-1604 DoD)

- [x] MCP token Secret Manager / env injection path documented and wired in gcloud + Terraform skeletons (no plaintext secrets)
- [x] `autonomy-edge` allowlist enforces mutator denylist on hosted edge; closed-loop apply off-edge
- [x] Token rotation runbook present (keys/names only)
- [x] Docs under `docs/project-files/06-cloud-hosted/` aligned with CLOUD-1601 ADR
- [x] Catalog marks CLOUD-1604 implemented; next open advances to CLOUD-1605

---

## 8. References

- ADR: [`CLOUD-1601-hosted-mcp-adr.md`](./CLOUD-1601-hosted-mcp-adr.md) (D6 edge allowlist, D7 auth, D8 secrets)
- Cloud Run service: [`CLOUD-1603-cloud-run-mcp-service.md`](./CLOUD-1603-cloud-run-mcp-service.md)
- Epic: [`CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md`](./CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md)
- Remote MCP: [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- Entrypoint: `scripts/cloud_run_entrypoint.sh`
- Deploy: `deploy/cloud-run/`
- Allowlist: `crates/symbotree-daemon/src/allowlist.rs`
- Catalog: `agents/tickets.yaml` (phase 7 / CLOUD-1604)
