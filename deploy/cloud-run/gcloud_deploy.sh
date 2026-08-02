#!/usr/bin/env bash
# CLOUD-1603 — gcloud skeleton for the hosted Cursor MCP Cloud Run service.
#
# Documents free-tier knobs from CLOUD-1601 ADR (D4/D5). Does NOT require
# credentials to print the dry-run command. Live deploy needs operator
# `gcloud auth` / Workload Identity Federation (never commit GCP keys).
#
# Prefer GHCR image (CLOUD-1602). Hub optional.
# Secret Manager MCP token wiring is CLOUD-1604 — out of scope here.
#
# Usage:
#   # Print the gcloud command only (no GCP calls):
#   bash deploy/cloud-run/gcloud_deploy.sh --dry-run
#
#   # Live deploy (operator; requires gcloud auth + project):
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
      sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'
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
ALLOW_TOOLS="${SYMBOTREE_ALLOW_TOOLS:-autonomy}"

if [[ -z "${PROJECT_ID}" && "${DRY_RUN}" -eq 0 ]]; then
  echo "GCP_PROJECT (or GOOGLE_CLOUD_PROJECT) is required for live deploy." >&2
  echo "Use --dry-run to print the command without calling gcloud." >&2
  exit 1
fi

# Build the deploy argv. Token env is intentionally omitted — CLOUD-1604.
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
echo "    health=/health (unauthenticated); /mcp/tools+/rpc token-gated"
echo "    note: --allow-unauthenticated is Cloud Run IAM only;"
echo "          AUTONOMY-1502 Bearer auth remains mandatory at the app layer."

echo
echo "==> gcloud ${GCLOUD_ARGS[*]}"

if [[ "${DRY_RUN}" -eq 1 ]]; then
  echo
  echo "dry-run: not calling gcloud (no GCP credentials required)."
  exit 0
fi

if ! command -v gcloud >/dev/null 2>&1; then
  echo "gcloud not found on PATH; install Google Cloud SDK or use --dry-run." >&2
  exit 1
fi

exec gcloud "${GCLOUD_ARGS[@]}"
