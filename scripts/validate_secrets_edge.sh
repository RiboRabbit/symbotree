#!/usr/bin/env bash
# CLOUD-1604 — structural validation for Secret Manager wiring + autonomy-edge.
#
# Checks Secret Manager / env injection refs, autonomy-edge preset presence,
# mutator denylist, rotation runbook, and secret hygiene without requiring
# GCP credentials or a live deploy.
#
# Usage:
#   bash scripts/validate_secrets_edge.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "autonomy-edge allowlist preset (daemon)"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
if [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_EDGE_PRESET' "${ALLOW}" \
  && grep -q 'autonomy-edge' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && grep -q 'execute_ast_surgery' "${ALLOW}" \
  && grep -q 'run_closed_loop' "${ALLOW}"; then
  ok "autonomy-edge preset + mutator denylist present"
else
  bad "missing autonomy-edge / EDGE_MUTATOR_DENYLIST in ${ALLOW}"
fi
# Edge tools must include query + sast; must not list mutators in the EDGE const.
EDGE_BLOCK="$(awk '/pub const AUTONOMY_EDGE_TOOLS/,/^];$/' "${ALLOW}")"
if printf '%s\n' "${EDGE_BLOCK}" | grep -q 'query_ast_node' \
  && printf '%s\n' "${EDGE_BLOCK}" | grep -q 'run_sast_scan' \
  && ! printf '%s\n' "${EDGE_BLOCK}" | grep -q 'run_closed_loop' \
  && ! printf '%s\n' "${EDGE_BLOCK}" | grep -q 'execute_ast_surgery'; then
  ok "AUTONOMY_EDGE_TOOLS allow-set is edge-safe"
else
  bad "AUTONOMY_EDGE_TOOLS missing required tools or includes mutators"
fi

note "entrypoint defaults to autonomy-edge"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${ENTRY}" && -x "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${ENTRY}"; then
  ok "entrypoint autonomy-edge + token env awareness"
else
  bad "entrypoint missing autonomy-edge / token wiring"
fi

note "gcloud Secret Manager injection"
GCLOUD="deploy/cloud-run/gcloud_deploy.sh"
if [[ -f "${GCLOUD}" && -x "${GCLOUD}" ]] \
  && grep -q -- '--set-secrets' "${GCLOUD}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${GCLOUD}" \
  && grep -q 'symbotree-mcp-rpc-token' "${GCLOUD}" \
  && grep -q 'autonomy-edge' "${GCLOUD}"; then
  ok "gcloud --set-secrets + autonomy-edge"
else
  bad "gcloud missing Secret Manager / autonomy-edge wiring"
fi
if bash "${GCLOUD}" --dry-run >/tmp/cloud-1604-gcloud-dryrun.txt 2>&1; then
  if grep -q -- '--set-secrets=SYMBOTREE_RPC_TOKEN=' /tmp/cloud-1604-gcloud-dryrun.txt \
    && grep -q 'autonomy-edge' /tmp/cloud-1604-gcloud-dryrun.txt; then
    ok "gcloud --dry-run shows secret injection + autonomy-edge"
  else
    bad "gcloud --dry-run output missing secret/allowlist markers"
    cat /tmp/cloud-1604-gcloud-dryrun.txt >&2 || true
  fi
else
  bad "gcloud --dry-run failed"
  cat /tmp/cloud-1604-gcloud-dryrun.txt >&2 || true
fi

note "Terraform Secret Manager wiring"
TF_DIR="deploy/cloud-run/terraform"
TF_MAIN="${TF_DIR}/main.tf"
TF_VARS="${TF_DIR}/variables.tf"
if [[ -f "${TF_MAIN}" ]] \
  && grep -q 'secret_key_ref' "${TF_MAIN}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${TF_MAIN}" \
  && grep -q 'secretmanager' "${TF_MAIN}" \
  && grep -q 'google_secret_manager_secret' "${TF_MAIN}"; then
  ok "terraform secret_key_ref + secret manager resources"
else
  bad "terraform missing Secret Manager injection"
fi
if grep -q 'autonomy-edge' "${TF_VARS}" \
  && grep -q 'mcp_token_secret_id' "${TF_VARS}" \
  && grep -q 'symbotree-mcp-rpc-token' "${TF_VARS}"; then
  ok "terraform defaults autonomy-edge + secret id name"
else
  bad "terraform variables missing edge/secret defaults"
fi

note "docs + rotation runbook"
DOC="docs/project-files/06-cloud-hosted/CLOUD-1604-secrets-edge-allowlist.md"
if [[ -f "${DOC}" ]] \
  && grep -qi 'Secret Manager' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -qi 'rotation' "${DOC}" \
  && grep -q 'symbotree-mcp-rpc-token' "${DOC}" \
  && grep -q -- '-32003' "${DOC}" \
  && grep -q 'CLOUD-1601' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "secret hygiene (no plaintext credentials)"
# Reject obvious assignments of secret values; secret *names* are allowed.
# Do not scan this validator itself (grep patterns can false-positive).
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  deploy/cloud-run scripts/cloud_run_entrypoint.sh \
  docs/project-files/06-cloud-hosted/CLOUD-1604-secrets-edge-allowlist.md \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in CLOUD-1604 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1604 validation FAILED" >&2
  exit 1
fi
echo "CLOUD-1604 validation OK"
