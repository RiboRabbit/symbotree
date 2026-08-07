#!/usr/bin/env bash
# TINF-3202 — structural validation for sticky host bootstrap (no GCE required).
#
# Checks bootstrap script + systemd unit template contracts, n1 cold hatch
# retention, public edge unchanged, secret hygiene, and --check path.
# Never requires a live sticky host and never embeds token values.
#
# Usage:
#   bash scripts/validate_sticky_host_bootstrap.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

BOOT="scripts/bootstrap_sticky_private_plane_host.sh"
UNIT="deploy/private-plane/symbotreed.service.in"
DOC="docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md"
ADR="docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md"
N1="docs/project-files/09-tinf/n1.yml"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
BPFTIME="scripts/bootstrap_bpftime.sh"

note "bootstrap script exists + executable"
if [[ -f "${BOOT}" && -x "${BOOT}" ]]; then
  ok "${BOOT}"
else
  bad "${BOOT} missing or not executable"
fi

note "bootstrap contracts (gate, bpftime, systemd, Tailscale)"
if [[ -f "${BOOT}" ]] \
  && grep -q 'i-accept-private-all' "${BOOT}" \
  && grep -q 'bootstrap_bpftime' "${BOOT}" \
  && grep -q 'SYMBOTREE_BPFTIME_HOME' "${BOOT}" \
  && grep -q 'systemd\|systemctl' "${BOOT}" \
  && grep -q 'tailscale\|Tailscale' "${BOOT}" \
  && grep -qE 'tailscale up.*--ssh|--ssh' "${BOOT}" \
  && grep -q 'token-file\|TOKEN_FILE\|rpc.token' "${BOOT}" \
  && grep -q 'TINF-3202' "${BOOT}" \
  && grep -q '\-\-check' "${BOOT}" \
  && grep -q 'NEVER\|never' "${BOOT}" \
  && grep -qi 'cloud run' "${BOOT}"; then
  ok "bootstrap markers"
else
  bad "bootstrap contract markers incomplete"
fi

# Refresh is a separate script (TINF-3203); bootstrap must not embed fetch/pull.
if [[ -f scripts/refresh_private_plane_host.sh ]]; then
  ok "refresh script present (TINF-3203)"
else
  bad "refresh_private_plane_host.sh missing (TINF-3203)"
fi

note "systemd unit template (TINF-3102 PATH + private all + token-file)"
if [[ -f "${UNIT}" ]] \
  && grep -q 'SYMBOTREE_BPFTIME_HOME' "${UNIT}" \
  && grep -q 'allow-tools all' "${UNIT}" \
  && grep -q '@TOKEN_FILE@\|token-file' "${UNIT}" \
  && grep -q '@BPFTIME_HOME@' "${UNIT}" \
  && grep -q 'NEVER\|never' "${UNIT}" \
  && grep -qi 'cloud run' "${UNIT}"; then
  ok "${UNIT}"
else
  bad "${UNIT} missing PATH/token/all/private-plane markers"
fi

note "ticket doc + ADR Option A"
if [[ -f "${DOC}" ]] \
  && grep -q 'TINF-3202' "${DOC}" \
  && grep -q 'bootstrap_sticky_private_plane_host' "${DOC}" \
  && grep -q 'Implemented\|implemented' "${DOC}" \
  && [[ -f "${ADR}" ]] \
  && grep -q 'Option A' "${ADR}"; then
  ok "${DOC} + ADR"
else
  bad "TINF-3202 doc incomplete or not marked implemented"
fi

note "n1.yml cold hatch retained"
if [[ -f "${N1}" ]] \
  && grep -q 'Tailscale' "${N1}" \
  && grep -q 'bootstrap_bpftime' "${N1}"; then
  ok "${N1}"
else
  bad "n1.yml mirror missing or stripped"
fi

note "bpftime bootstrap reuse"
if [[ -f "${BPFTIME}" && -x "${BPFTIME}" ]] \
  && grep -q 'skip\|already installed\|idempotent' "${BPFTIME}"; then
  ok "${BPFTIME} skip-if-present"
else
  bad "bootstrap_bpftime.sh missing skip-if-present"
fi

note "public Cloud Run stays autonomy-edge"
if [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "${ENTRY}"
else
  bad "cloud_run_entrypoint must stay autonomy-edge"
fi

if [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}"; then
  ok "allowlist.rs edge markers present (unchanged by this ticket)"
else
  bad "allowlist.rs missing edge markers"
fi

note "bootstrap --check (structural, no host mutation)"
if bash "${BOOT}" --check >/tmp/tinf-3202-check.out 2>/tmp/tinf-3202-check.err; then
  ok "--check passed"
else
  bad "--check failed"
  cat /tmp/tinf-3202-check.err >&2 || true
fi

note "secret hygiene (no plaintext credentials)"
if rg -n \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  "${BOOT}" "${UNIT}" "${DOC}" \
  scripts/validate_sticky_host_bootstrap.sh \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments"
fi

note "refresh script owned by TINF-3203 (separate from bootstrap)"
if [[ -f scripts/refresh_private_plane_host.sh ]] \
  && grep -q 'TINF-3203' scripts/refresh_private_plane_host.sh; then
  ok "refresh_private_plane_host.sh present"
else
  bad "refresh_private_plane_host.sh missing (TINF-3203)"
fi

# Bootstrap may mention the refresh script by name; it must not invoke git
# fetch/pull as a refresh step (exclude comment/doc lines).
if [[ -f "${BOOT}" ]] \
  && grep -E '^[[:space:]]+git (fetch|pull)\b' "${BOOT}" >/dev/null; then
  bad "bootstrap contains git fetch/pull command (belongs in TINF-3203)"
else
  ok "no git fetch/pull refresh commands in bootstrap"
fi

# Prefer dedicated refresh validator when present.
if [[ -x scripts/validate_refresh_private_plane_host.sh ]]; then
  note "delegate to validate_refresh_private_plane_host.sh"
  if bash scripts/validate_refresh_private_plane_host.sh; then
    ok "TINF-3203 refresh validate OK"
  else
    bad "TINF-3203 refresh validate failed"
  fi
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "TINF-3202 validation FAILED" >&2
  exit 1
fi
echo "TINF-3202 validation OK"
