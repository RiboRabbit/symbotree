#!/usr/bin/env bash
# CLOUD-1605 — structural validation for Cursor HTTPS MCP connectivity pack.
#
# Checks HTTPS example config, bridge TLS + 401 vs cold-start retry markers,
# docs alignment with CLOUD-1601 ADR, secret hygiene, and runs the offline
# mock smoke. Never requires GCP credentials or a live Cloud Run URL.
#
# Usage:
#   bash scripts/validate_cursor_https_pack.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "HTTPS Cursor MCP example config"
EXAMPLE="docs/project-files/06-cloud-hosted/cursor-mcp-cloud-run.json.example"
if [[ -f "${EXAMPLE}" ]] \
  && grep -q 'mcpServers' "${EXAMPLE}" \
  && grep -q 'cursor_remote_mcp.py' "${EXAMPLE}" \
  && grep -q 'https://<cloud-run-url>' "${EXAMPLE}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${EXAMPLE}" \
  && grep -q 'replace-with-mcp-bearer' "${EXAMPLE}"; then
  ok "${EXAMPLE} points at https://<cloud-run-url> without live tokens"
else
  bad "missing or unsafe ${EXAMPLE}"
fi

note "stdio bridge TLS + 401 vs cold-start"
BRIDGE="scripts/cursor_remote_mcp.py"
if [[ -f "${BRIDGE}" && -x "${BRIDGE}" ]] \
  && grep -q 'import ssl' "${BRIDGE}" \
  && grep -q 'create_default_context' "${BRIDGE}" \
  && grep -q 'AuthError' "${BRIDGE}" \
  && grep -q 'TransientRemoteError' "${BRIDGE}" \
  && grep -q 'COLD_START_HTTP_STATUSES' "${BRIDGE}" \
  && grep -q 'classify_http_status' "${BRIDGE}" \
  && grep -q 'max_retries' "${BRIDGE}" \
  && ! grep -q 'HTTPS remote gateway is not implemented' "${BRIDGE}"; then
  ok "bridge TLS + AuthError + cold-start retries"
else
  bad "bridge missing TLS / 401 / cold-start hardening"
fi

note "local smoke script"
SMOKE="scripts/smoke_cursor_https_mcp.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--mock' "${SMOKE}" \
  && grep -q 'https' "${SMOKE}" \
  && grep -q 'AuthError' "${SMOKE}"; then
  ok "${SMOKE}"
else
  bad "missing smoke script markers in ${SMOKE}"
fi

note "docs aligned with CLOUD-1601 ADR"
DOC="docs/project-files/06-cloud-hosted/CLOUD-1605-cursor-https-pack.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'CLOUD-1601' "${DOC}" \
  && grep -q 'https://<cloud-run-url>' "${DOC}" \
  && grep -qi 'cold.start' "${DOC}" \
  && grep -q '401' "${DOC}" \
  && grep -q 'smoke_cursor_https_mcp' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -qi 'TLS' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "autonomy-ops docs reference HTTPS Cloud Run pack"
AUTODOC="docs/project-files/05-autonomy-ops/cursor-remote-mcp.md"
if [[ -f "${AUTODOC}" ]] \
  && grep -q 'CLOUD-1605' "${AUTODOC}" \
  && grep -q 'https://' "${AUTODOC}"; then
  ok "${AUTODOC} links HTTPS pack"
else
  bad "${AUTODOC} missing CLOUD-1605 / https references"
fi

note "offline mock smoke (no GCP)"
if python3 "${SMOKE}" --mock >/tmp/cloud-1605-smoke.json 2>/tmp/cloud-1605-smoke.err; then
  if grep -q '"ok": true' /tmp/cloud-1605-smoke.json \
    && grep -q '"tls": true' /tmp/cloud-1605-smoke.json \
    && grep -q '"auth_401": true' /tmp/cloud-1605-smoke.json; then
    ok "mock smoke passed"
  else
    bad "mock smoke report incomplete"
    cat /tmp/cloud-1605-smoke.json >&2 || true
  fi
else
  bad "mock smoke failed"
  cat /tmp/cloud-1605-smoke.err >&2 || true
  cat /tmp/cloud-1605-smoke.json >&2 || true
fi

note "secret hygiene (no plaintext credentials)"
# Reject obvious assignments of secret values; placeholders / env refs OK.
# Do not scan this validator itself (grep patterns can false-positive).
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/cursor_remote_mcp.py \
  scripts/smoke_cursor_https_mcp.py \
  docs/project-files/06-cloud-hosted/CLOUD-1605-cursor-https-pack.md \
  docs/project-files/06-cloud-hosted/cursor-mcp-cloud-run.json.example \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in CLOUD-1605 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1605 validation FAILED" >&2
  exit 1
fi
echo "CLOUD-1605 validation OK"
