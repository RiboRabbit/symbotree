#!/usr/bin/env bash
# CLOUD-1606 — structural validation for live dress rehearsal + free-tier ops.
#
# Checks ops runbook presence (cold-start, free-tier/credit headroom,
# disable/rollback), smoke script contract (tools/list → query_ast_node →
# run_sast_scan), Dockerfile fixture path, secret hygiene, and runs the
# offline --dry-run mock. Never requires GCP credentials or a live URL.
#
# Optional live gate (operator only; never print token values):
#   SYMBOTREE_REMOTE_URL=https://… SYMBOTREE_RPC_TOKEN=… \
#     bash scripts/validate_live_dress_rehearsal.sh --live
#
# Usage:
#   bash scripts/validate_live_dress_rehearsal.sh
#   bash scripts/validate_live_dress_rehearsal.sh --live
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

LIVE=0
for arg in "$@"; do
  case "${arg}" in
    --live) LIVE=1 ;;
    -h|--help)
      sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "ops runbook (cold-start / free-tier / disable / rollback)"
DOC="docs/project-files/06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'CLOUD-1601' "${DOC}" \
  && grep -qi 'cold.start' "${DOC}" \
  && grep -qi 'free.tier' "${DOC}" \
  && grep -qi 'headroom\|credit\|budget' "${DOC}" \
  && grep -qi 'disable' "${DOC}" \
  && grep -qi 'rollback' "${DOC}" \
  && grep -qi 'traffic' "${DOC}" \
  && grep -q 'AUTONOMY-1501' "${DOC}" \
  && grep -q 'smoke_live_dress_rehearsal' "${DOC}" \
  && grep -q 'query_ast_node' "${DOC}" \
  && grep -q 'run_sast_scan' "${DOC}" \
  && grep -q 'tools/list' "${DOC}" \
  && grep -q '/work/samples/hello/hello.py' "${DOC}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${DOC}" \
  && grep -q 'SYMBOTREE_REMOTE_URL' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "epic brief marks CLOUD-1606 / CLOUD-1600 closure"
EPIC="docs/project-files/06-cloud-hosted/CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md"
if [[ -f "${EPIC}" ]] \
  && grep -q 'CLOUD-1606' "${EPIC}" \
  && grep -qiE 'complete|implemented|closed' "${EPIC}"; then
  ok "${EPIC} documents epic closure"
else
  bad "${EPIC} missing CLOUD-1606 / closure markers"
fi

note "smoke script contract"
SMOKE="scripts/smoke_live_dress_rehearsal.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'tools/list' "${SMOKE}" \
  && grep -q 'query_ast_node' "${SMOKE}" \
  && grep -q 'run_sast_scan' "${SMOKE}" \
  && grep -q 'SYMBOTREE_REMOTE_URL' "${SMOKE}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${SMOKE}" \
  && grep -q '/work/samples/hello/hello.py' "${SMOKE}" \
  && grep -q 'not_autonomy_1501_soak' "${SMOKE}" \
  && grep -q 'short_hosted_smoke' "${SMOKE}"; then
  ok "${SMOKE}"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

note "runtime image ships dress-rehearsal fixture"
DOCKERFILE="Dockerfile"
if [[ -f "${DOCKERFILE}" ]] \
  && grep -q 'samples/hello/hello.py' "${DOCKERFILE}" \
  && grep -q '/work/samples/hello/hello.py' "${DOCKERFILE}"; then
  ok "Dockerfile includes /work/samples/hello/hello.py"
else
  bad "Dockerfile missing hosted dress-rehearsal fixture"
fi

note "offline dry-run mock (no GCP)"
if python3 "${SMOKE}" --dry-run >/tmp/cloud-1606-smoke.json 2>/tmp/cloud-1606-smoke.err; then
  if grep -q '"ok": true' /tmp/cloud-1606-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/cloud-1606-smoke.json \
    && grep -q '"tools_list_ok": true' /tmp/cloud-1606-smoke.json \
    && grep -q '"query_ast_node_ok": true' /tmp/cloud-1606-smoke.json \
    && grep -q '"run_sast_scan_ok": true' /tmp/cloud-1606-smoke.json \
    && grep -q '"mutator_denied_32003": true' /tmp/cloud-1606-smoke.json \
    && grep -q '"short_hosted_smoke": true' /tmp/cloud-1606-smoke.json; then
    ok "dry-run mock dress rehearsal passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/cloud-1606-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/cloud-1606-smoke.err >&2 || true
  cat /tmp/cloud-1606-smoke.json >&2 || true
fi

if [[ "${LIVE}" -eq 1 ]]; then
  note "operator live gate (requires SYMBOTREE_REMOTE_URL + SYMBOTREE_RPC_TOKEN)"
  if [[ -z "${SYMBOTREE_REMOTE_URL:-}" || -z "${SYMBOTREE_RPC_TOKEN:-}" ]]; then
    bad " --live requested but SYMBOTREE_REMOTE_URL / SYMBOTREE_RPC_TOKEN unset"
  else
    if python3 "${SMOKE}" \
      --url "${SYMBOTREE_REMOTE_URL}" \
      >/tmp/cloud-1606-live.json 2>/tmp/cloud-1606-live.err; then
      if grep -q '"ok": true' /tmp/cloud-1606-live.json \
        && grep -q '"mode": "live"' /tmp/cloud-1606-live.json; then
        ok "live dress rehearsal passed (token not printed)"
      else
        bad "live report incomplete"
        # Redact any accidental token echoes before printing.
        sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
          /tmp/cloud-1606-live.json >&2 || true
      fi
    else
      bad "live dress rehearsal failed"
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/cloud-1606-live.err >&2 || true
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/cloud-1606-live.json >&2 || true
    fi
  fi
else
  note "live gate skipped (no --live; credentials not required)"
  ok "structural path only"
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_live_dress_rehearsal.py \
  docs/project-files/06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in CLOUD-1606 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1606 validation FAILED" >&2
  exit 1
fi
echo "CLOUD-1606 validation OK"
