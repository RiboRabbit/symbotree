#!/usr/bin/env bash
# CLOUD-1603 / CLOUD-1604 — gcloud skeleton for the hosted Cursor MCP Cloud Run
# service with Secret Manager token injection + autonomy-edge allowlist.
#
# Documents free-tier knobs from CLOUD-1601 ADR (D4/D5) and secrets/auth from
# D7/D8 / CLOUD-1604. Does NOT require credentials to print the dry-run
# command. Live deploy needs operator `gcloud auth` / Workload Identity
# Federation (never commit GCP keys or MCP token values).
#
# Prefer GHCR image (CLOUD-1602). Hub optional.
#
# Usage:
#   # Print the gcloud command only (no GCP calls):
#   bash deploy/cloud-run/gcloud_deploy.sh --dry-run
#
#   # Live deploy (operator; requires gcloud auth + project + secret):
#   GCP_PROJECT=my-project IMAGE=ghcr.io/<owner>/symbotree:v1.2.3 \
#     bash deploy/cloud-run/gcloud_deploy.sh
#
# Never pass MCP/DOCKERHUB/GCP secrets on the CLI into chat or commit them.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT}"

DRY_RUN=0
for arg in "$@"; do
  case "${arg}" in
    --dry-run) DRY_RUN=1 ;;
    -h|--help)
      sed -n '2,28p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

PROJECT_ID="${GCP_PROJECT:-${GOOGLE_CLOUD_PROJECT:-}}"
REGION="${GCP_REGION:-us-central1}"
SERVICE_NAME="${SERVICE_NAME:-symbotreed-mcp}"
IMAGE="${IMAGE:-ghcr.io/OWNER/symbotree:latest}"
MEMORY="${MEMORY:-512Mi}"
CPU="${CPU:-1}"
MIN_INSTANCES="${MIN_INSTANCES:-0}"
MAX_INSTANCES="${MAX_INSTANCES:-3}"
CONCURRENCY="${CONCURRENCY:-20}"
TIMEOUT="${TIMEOUT:-60}"
PORT="${PORT:-8080}"
# Hosted public edge allowlist (CLOUD-1604 / ADR D6). Do not set to `all`.
ALLOW_TOOLS="${SYMBOTREE_ALLOW_TOOLS:-autonomy-edge}"
# Secret Manager secret *id* only (never the token value). ADR D8.
MCP_TOKEN_SECRET_ID="${MCP_TOKEN_SECRET_ID:-symbotree-mcp-rpc-token}"
MCP_TOKEN_SECRET_VERSION="${MCP_TOKEN_SECRET_VERSION:-latest}"

if [[ -z "${PROJECT_ID}" && "${DRY_RUN}" -eq 0 ]]; then
  echo "GCP_PROJECT (or GOOGLE_CLOUD_PROJECT) is required for live deploy." >&2
  echo "Use --dry-run to print the command without calling gcloud." >&2
  exit 1
fi

# Inject MCP bearer via Secret Manager → env (CLOUD-1604). Secret value is
# never present in this repo; only the secret resource name/version.
SECRET_REF="${MCP_TOKEN_SECRET_ID}:${MCP_TOKEN_SECRET_VERSION}"

GCLOUD_ARGS=(
  run deploy "${SERVICE_NAME}"
  --image="${IMAGE}"
  --region="${REGION}"
  --platform=managed
  --port="${PORT}"
  --cpu="${CPU}"
  --memory="${MEMORY}"
  --min-instances="${MIN_INSTANCES}"
  --max-instances="${MAX_INSTANCES}"
  --concurrency="${CONCURRENCY}"
  --timeout="${TIMEOUT}"
  --command=/usr/local/bin/cloud_run_entrypoint.sh
  --set-env-vars="SYMBOTREE_ALLOW_TOOLS=${ALLOW_TOOLS}"
  --set-secrets="SYMBOTREE_RPC_TOKEN=${SECRET_REF}"
  --allow-unauthenticated
  --quiet
)

if [[ -n "${PROJECT_ID}" ]]; then
  GCLOUD_ARGS+=(--project="${PROJECT_ID}")
fi

echo "==> Cloud Run free-tier knobs (CLOUD-1601 ADR)"
echo "    region=${REGION}"
echo "    cpu=${CPU} memory=${MEMORY}"
echo "    min-instances=${MIN_INSTANCES} max-instances=${MAX_INSTANCES}"
echo "    concurrency=${CONCURRENCY} timeout=${TIMEOUT}s port=${PORT}"
echo "    image=${IMAGE}"
echo "    entrypoint=/usr/local/bin/cloud_run_entrypoint.sh"
echo "    allow-tools=${ALLOW_TOOLS} (hosted edge; mutators denied -32003)"
echo "    secret: SYMBOTREE_RPC_TOKEN ← Secret Manager ${SECRET_REF}"
echo "    health=/health (unauthenticated); /mcp/tools+/rpc token-gated"
echo "    note: --allow-unauthenticated is Cloud Run IAM only;"
echo "          AUTONOMY-1502 Bearer auth remains mandatory at the app layer."

echo
echo "==> gcloud ${GCLOUD_ARGS[*]}"

if [[ "${DRY_RUN}" -eq 1 ]]; then
  echo
  echo "dry-run: not calling gcloud (no GCP credentials required)."
  echo "operator: create secret ${MCP_TOKEN_SECRET_ID} before live deploy"
  echo "          (see docs/.../CLOUD-1604-secrets-edge-allowlist.md)."
  exit 0
fi

if ! command -v gcloud >/dev/null 2>&1; then
  echo "gcloud not found on PATH; install Google Cloud SDK or use --dry-run." >&2
  exit 1
fi

exec gcloud "${GCLOUD_ARGS[@]}"
