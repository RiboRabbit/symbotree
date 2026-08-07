#!/usr/bin/env bash
# TINF-3204 — structural validation for sticky host operator runbook (no GCE).
#
# Asserts runbook markers (first boot / refresh / rollback / n1 fallback /
# MagicDNS / Cursor snippet), n1 cold hatch retention, public edge unchanged,
# bootstrap+refresh scripts still present (not rewritten here), and secret
# hygiene. Never requires a live sticky host and never embeds token values.
#
# Usage:
#   bash scripts/validate_sticky_host_runbook.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

RUNBOOK="docs/project-files/09-tinf/TINF-3204-sticky-host-runbook.md"
EXAMPLE="docs/project-files/09-tinf/cursor-mcp-sticky-private-plane.json.example"
EPIC="docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md"
N1="docs/project-files/09-tinf/n1.yml"
BOOT="scripts/bootstrap_sticky_private_plane_host.sh"
REFRESH="scripts/refresh_private_plane_host.sh"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
CATALOG="agents/tickets.yaml"

note "runbook exists + Status Implemented"
if [[ -f "${RUNBOOK}" ]] \
  && grep -q 'TINF-3204' "${RUNBOOK}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${RUNBOOK}"; then
  ok "${RUNBOOK}"
else
  bad "TINF-3204 runbook missing or not marked Implemented"
fi

note "runbook operator sections (first boot / refresh / rollback / n1 / matrix)"
if [[ -f "${RUNBOOK}" ]] \
  && grep -qi 'first boot\|bootstrap_sticky_private_plane_host' "${RUNBOOK}" \
  && grep -q 'refresh_private_plane_host' "${RUNBOOK}" \
  && grep -qi 'rollback' "${RUNBOOK}" \
  && grep -q 'n1.yml' "${RUNBOOK}" \
  && grep -qi 'agent-local\|symbotree-local' "${RUNBOOK}" \
  && grep -qi 'decision matrix\|Situation' "${RUNBOOK}"; then
  ok "operator section markers"
else
  bad "runbook missing operator section markers"
fi

note "MagicDNS / stable hostname / listen port 8741"
if [[ -f "${RUNBOOK}" ]] \
  && grep -q 'MagicDNS\|magicdns' "${RUNBOOK}" \
  && grep -q 'symbotree-sticky' "${RUNBOOK}" \
  && grep -q 'SYMBOTREE_TS_HOSTNAME' "${RUNBOOK}" \
  && grep -q '8741' "${RUNBOOK}" \
  && grep -qi 'honesty.attest\|honesty-attest\|Honesty attest' "${RUNBOOK}"; then
  ok "URL/identity stability markers"
else
  bad "MagicDNS / hostname / honesty-attest markers incomplete"
fi

note "Cursor MCP snippet (secret names only)"
if [[ -f "${RUNBOOK}" ]] \
  && grep -q 'cursor_remote_mcp.py' "${RUNBOOK}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${RUNBOOK}" \
  && grep -q 'rpc.token' "${RUNBOOK}" \
  && grep -q 'mcpServers' "${RUNBOOK}"; then
  ok "Cursor snippet markers in runbook"
else
  bad "Cursor MCP snippet missing from runbook"
fi

if [[ -f "${EXAMPLE}" ]] \
  && grep -q 'symbotree-sticky' "${EXAMPLE}" \
  && grep -q '8741' "${EXAMPLE}" \
  && grep -q 'cursor_remote_mcp.py' "${EXAMPLE}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${EXAMPLE}"; then
  ok "${EXAMPLE}"
else
  bad "committed Cursor sticky MCP example incomplete"
fi

note "bootstrap + refresh prerequisites retained (3202/3203 not rewritten here)"
if [[ -f "${BOOT}" && -x "${BOOT}" ]] \
  && grep -q 'SYMBOTREE_TS_HOSTNAME\|symbotree-sticky' "${BOOT}" \
  && grep -q 'i-accept-private-all' "${BOOT}" \
  && grep -qE 'tailscale up.*--ssh|--ssh' "${BOOT}"; then
  ok "${BOOT}"
else
  bad "bootstrap sticky host script missing or stripped"
fi

note "runbook documents Tailscale SSH"
if [[ -f "${RUNBOOK}" ]] \
  && grep -q 'tailscale up --ssh\|sudo tailscale up --ssh' "${RUNBOOK}"; then
  ok "Tailscale SSH operator step"
else
  bad "runbook missing sudo tailscale up --ssh guidance"
fi

if [[ -f "${REFRESH}" && -x "${REFRESH}" ]] \
  && grep -q 'TINF-3203' "${REFRESH}" \
  && grep -q 'restart-daemon\|systemctl restart' "${REFRESH}"; then
  ok "${REFRESH}"
else
  bad "refresh script missing"
fi

# Runbook ticket must not embed refresh/bootstrap bodies as new scripts.
if [[ -f scripts/validate_sticky_host_runbook.sh ]] \
  && ! grep -E '^[[:space:]]+git (fetch|pull)\b' \
    scripts/validate_sticky_host_runbook.sh >/dev/null 2>&1; then
  ok "validator is structural only"
else
  bad "unexpected git fetch/pull in runbook validator"
fi

note "epic brief + catalog ticket"
if [[ -f "${EPIC}" ]] && grep -q 'TINF-3204' "${EPIC}"; then
  ok "${EPIC}"
else
  bad "epic brief missing TINF-3204"
fi

if [[ -f "${CATALOG}" ]] \
  && grep -q 'TINF-3204' "${CATALOG}" \
  && grep -A20 'id: TINF-3204' "${CATALOG}" | grep -q 'status: implemented'; then
  ok "catalog TINF-3204 implemented"
else
  bad "agents/tickets.yaml TINF-3204 not implemented"
fi

# Epic gate status is owned by TINF-3205 / validate_warm_sticky_*. Pending
# while the runbook ticket ships; implemented once the epic closes.
if grep -A20 'id: TINF-3205' "${CATALOG}" \
  | grep -qE 'status: (pending|implemented)'; then
  ok "TINF-3205 present (pending or implemented)"
else
  bad "TINF-3205 missing from catalog"
fi

note "n1.yml cold hatch retained"
if [[ -f "${N1}" ]] \
  && grep -q 'Tailscale' "${N1}" \
  && grep -q 'bootstrap_bpftime' "${N1}" \
  && grep -q '8741' "${N1}"; then
  ok "${N1}"
else
  bad "n1.yml mirror missing or stripped"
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

note "secret hygiene (no plaintext credentials)"
if rg -n \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  -e 'tskey-[a-zA-Z0-9_-]{20,}' \
  "${RUNBOOK}" "${EXAMPLE}" \
  scripts/validate_sticky_host_runbook.sh \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "TINF-3204 validation FAILED" >&2
  exit 1
fi
echo "TINF-3204 validation OK"
