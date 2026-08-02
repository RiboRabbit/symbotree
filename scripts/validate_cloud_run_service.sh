#!/usr/bin/env bash
# CLOUD-1603 — structural validation for the Cloud Run MCP service packaging.
#
# Checks entrypoint/$PORT/health wiring + Terraform/gcloud skeleton free-tier
# knobs without requiring GCP credentials or a live deploy.
#
# Usage:
#   bash scripts/validate_cloud_run_service.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "entrypoint script"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${ENTRY}" && -x "${ENTRY}" ]]; then
  ok "${ENTRY} present + executable"
else
  bad "${ENTRY} missing or not executable"
fi
if grep -q '0\.0\.0\.0' "${ENTRY}" && grep -q 'PORT' "${ENTRY}" && grep -q 'symbotreed' "${ENTRY}"; then
  ok "entrypoint binds 0.0.0.0:\$PORT via symbotreed"
else
  bad "entrypoint missing 0.0.0.0/\$PORT/symbotreed wiring"
fi

note "Dockerfile Cloud Run wiring"
if grep -q 'cloud_run_entrypoint.sh' Dockerfile \
  && grep -q 'org.symbotree.cloud-run.health="/health"' Dockerfile; then
  ok "Dockerfile copies entrypoint + health label"
else
  bad "Dockerfile missing Cloud Run entrypoint/health labels"
fi
# CI-1004 invariant: default ENTRYPOINT stays symbotree.
if grep -q 'ENTRYPOINT \["symbotree"\]' Dockerfile; then
  ok "default ENTRYPOINT remains symbotree (CI-1004)"
else
  bad "default ENTRYPOINT must remain symbotree"
fi

note "gcloud skeleton free-tier knobs"
GCLOUD="deploy/cloud-run/gcloud_deploy.sh"
if [[ -f "${GCLOUD}" && -x "${GCLOUD}" ]]; then
  ok "${GCLOUD} present"
else
  bad "${GCLOUD} missing or not executable"
fi
for knob in min-instances= memory= concurrency= timeout= --command=/usr/local/bin/cloud_run_entrypoint.sh; do
  if grep -q -- "${knob}" "${GCLOUD}"; then
    ok "gcloud has ${knob}"
  else
    bad "gcloud missing ${knob}"
  fi
done
if bash "${GCLOUD}" --dry-run >/tmp/cloud-1603-gcloud-dryrun.txt 2>&1; then
  ok "gcloud --dry-run exits 0 without GCP credentials"
else
  bad "gcloud --dry-run failed"
  cat /tmp/cloud-1603-gcloud-dryrun.txt >&2 || true
fi

note "Terraform skeleton free-tier knobs"
TF_DIR="deploy/cloud-run/terraform"
for f in main.tf variables.tf outputs.tf; do
  if [[ -f "${TF_DIR}/${f}" ]]; then
    ok "${TF_DIR}/${f}"
  else
    bad "missing ${TF_DIR}/${f}"
  fi
done
TF_MAIN="${TF_DIR}/main.tf"
for marker in min_instance_count cpu memory /health cloud_run_entrypoint ghcr.io; do
  if grep -q -- "${marker}" "${TF_MAIN}" "${TF_DIR}/variables.tf"; then
    ok "terraform references ${marker}"
  else
    bad "terraform missing ${marker}"
  fi
done
if grep -q 'us-central1' "${TF_DIR}/variables.tf"; then
  ok "default region us-central1"
else
  bad "default region not us-central1"
fi

note "docs"
DOC="docs/project-files/06-cloud-hosted/CLOUD-1603-cloud-run-mcp-service.md"
if [[ -f "${DOC}" ]] && grep -qi 'free-tier' "${DOC}" && grep -q 'PORT' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "secret hygiene (no plaintext credentials in skeleton)"
# Reject obvious assignments of secret values; secret *names* are allowed.
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  deploy/cloud-run scripts/cloud_run_entrypoint.sh \
  docs/project-files/06-cloud-hosted/CLOUD-1603-cloud-run-mcp-service.md \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in CLOUD-1603 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1603 validation FAILED" >&2
  exit 1
fi
echo "CLOUD-1603 validation OK"
