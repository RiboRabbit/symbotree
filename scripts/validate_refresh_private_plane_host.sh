#!/usr/bin/env bash
# TINF-3203 — structural validation for sticky host refresh (no GCE required).
#
# Checks refresh script contracts, n1 cold hatch retention, public edge
# unchanged, secret hygiene, evidence field markers, and --check path.
# Never requires a live sticky host and never embeds token values.
#
# Usage:
#   bash scripts/validate_refresh_private_plane_host.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

REFRESH="scripts/refresh_private_plane_host.sh"
BOOT="scripts/bootstrap_sticky_private_plane_host.sh"
DOC="docs/project-files/09-tinf/TINF-3203-refresh-private-plane-host.md"
EPIC="docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md"
N1="docs/project-files/09-tinf/n1.yml"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
UNIT="deploy/private-plane/symbotreed.service.in"
SAMPLE="docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json"

note "refresh script exists + executable"
if [[ -f "${REFRESH}" && -x "${REFRESH}" ]]; then
  ok "${REFRESH}"
else
  bad "${REFRESH} missing or not executable"
fi

note "refresh contracts (fetch, incremental build, restart, evidence, bpftime skip)"
if [[ -f "${REFRESH}" ]] \
  && grep -q 'git fetch' "${REFRESH}" \
  && grep -q 'cargo build --release' "${REFRESH}" \
  && grep -q 'restart-daemon\|systemctl restart' "${REFRESH}" \
  && grep -q 'bpftime_rebuilt' "${REFRESH}" \
  && grep -q 'cold_n1_minutes\|COLD_N1' "${REFRESH}" \
  && grep -q 'before_sha\|BEFORE_SHA' "${REFRESH}" \
  && grep -q 'after_sha\|AFTER_SHA' "${REFRESH}" \
  && grep -q '/health' "${REFRESH}" \
  && grep -q '/mcp/tools' "${REFRESH}" \
  && grep -q 'TINF-3203' "${REFRESH}" \
  && grep -q '\-\-check' "${REFRESH}" \
  && grep -q 'NEVER\|never' "${REFRESH}" \
  && grep -qi 'cloud run\|AUTONOMY_EDGE' "${REFRESH}"; then
  ok "refresh markers"
else
  bad "refresh contract markers incomplete"
fi

note "refresh does not re-bootstrap OS/rustup/Tailscale join (TINF-3202 owns that)"
if [[ -f "${REFRESH}" ]]; then
  if grep -E '^[[:space:]]+(apt-get|rustup)' "${REFRESH}" >/dev/null 2>&1; then
    bad "refresh must not run apt-get/rustup"
  else
    ok "no apt-get/rustup in refresh"
  fi
  if grep -E '^[[:space:]]+tailscale up\b' "${REFRESH}" >/dev/null 2>&1; then
    bad "refresh must not run tailscale up"
  else
    ok "no tailscale up in refresh"
  fi
fi

note "bootstrap prerequisite still present (TINF-3202)"
if [[ -f "${BOOT}" && -x "${BOOT}" ]] \
  && grep -q 'i-accept-private-all' "${BOOT}"; then
  ok "${BOOT}"
else
  bad "bootstrap sticky host script missing"
fi

# Bootstrap must still not embed the refresh body (separate script owns it).
if [[ -f "${BOOT}" ]] \
  && grep -E '^[[:space:]]+git (fetch|pull)\b' "${BOOT}" >/dev/null; then
  bad "bootstrap contains git fetch/pull (belongs in refresh)"
else
  ok "bootstrap has no git fetch/pull refresh commands"
fi

note "ticket doc + epic brief"
if [[ -f "${DOC}" ]] \
  && grep -q 'TINF-3203' "${DOC}" \
  && grep -q 'refresh_private_plane_host' "${DOC}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${DOC}" \
  && [[ -f "${EPIC}" ]] \
  && grep -q 'TINF-3203' "${EPIC}"; then
  ok "${DOC}"
else
  bad "TINF-3203 doc incomplete or not marked implemented"
fi

note "n1.yml cold hatch retained"
if [[ -f "${N1}" ]] \
  && grep -q 'Tailscale' "${N1}" \
  && grep -q 'bootstrap_bpftime' "${N1}"; then
  ok "${N1}"
else
  bad "n1.yml mirror missing or stripped"
fi

note "systemd unit template retained"
if [[ -f "${UNIT}" ]] \
  && grep -q 'allow-tools all' "${UNIT}" \
  && grep -q 'SYMBOTREE_BPFTIME_HOME' "${UNIT}"; then
  ok "${UNIT}"
else
  bad "unit template missing"
fi

note "example evidence schema (committed; live JSON under artifacts/ is gitignored)"
if [[ -f "${SAMPLE}" ]] \
  && grep -q 'before_sha' "${SAMPLE}" \
  && grep -q 'after_sha' "${SAMPLE}" \
  && grep -q 'refresh_minutes' "${SAMPLE}" \
  && grep -q 'cold_n1_minutes' "${SAMPLE}" \
  && grep -q 'bpftime_rebuilt' "${SAMPLE}" \
  && grep -q 'daemon_restarted' "${SAMPLE}" \
  && grep -q 'health_ok' "${SAMPLE}" \
  && grep -q 'tools_ok' "${SAMPLE}"; then
  ok "${SAMPLE}"
else
  bad "example evidence JSON missing required fields"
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

note "refresh --check (structural, no host mutation)"
if bash "${REFRESH}" --check >/tmp/tinf-3203-check.out 2>/tmp/tinf-3203-check.err; then
  ok "--check passed"
else
  bad "--check failed"
  cat /tmp/tinf-3203-check.err >&2 || true
fi

note "secret hygiene (no plaintext credentials)"
if rg -n \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  "${REFRESH}" "${DOC}" "${SAMPLE}" \
  scripts/validate_refresh_private_plane_host.sh \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments"
fi

# Prefer dedicated runbook validator when present (TINF-3204).
if [[ -x scripts/validate_sticky_host_runbook.sh ]]; then
  note "delegate to validate_sticky_host_runbook.sh"
  if bash scripts/validate_sticky_host_runbook.sh; then
    ok "TINF-3204 runbook validate OK"
  else
    bad "TINF-3204 runbook validate failed"
  fi
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "TINF-3203 validation FAILED" >&2
  exit 1
fi
echo "TINF-3203 validation OK"
