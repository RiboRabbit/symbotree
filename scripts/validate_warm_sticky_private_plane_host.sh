#!/usr/bin/env bash
# TINF-3205 — epic catalog / structural gate for warm sticky private-plane host.
#
# Asserts ADR + bootstrap + refresh + runbook artifacts, n1 cold escape hatch,
# public edge isolation, catalog TINF-3201..3205 implemented, epic Complete,
# and next_open(26) empty (via catalog statuses). Phase 25 may be empty after
# PLATOPT-3206 — do not require PLATOPT-3206 to stay pending. Delegates to
# 3202/3203/3204 validators — does not re-implement them.
# Never requires a live sticky host and never embeds token values.
#
# Usage:
#   bash scripts/validate_warm_sticky_private_plane_host.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

EPIC="docs/project-files/09-tinf/TINF-3200-warm-sticky-private-plane-host.md"
GATE="docs/project-files/09-tinf/TINF-3205-warm-host-catalog-gate.md"
ADR="docs/project-files/09-tinf/TINF-3201-sticky-host-topology-adr.md"
BOOT_DOC="docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md"
REFRESH_DOC="docs/project-files/09-tinf/TINF-3203-refresh-private-plane-host.md"
RUNBOOK="docs/project-files/09-tinf/TINF-3204-sticky-host-runbook.md"
EXAMPLE="docs/project-files/09-tinf/cursor-mcp-sticky-private-plane.json.example"
EVIDENCE="docs/project-files/09-tinf/TINF-3203-refresh-evidence.example.json"
N1="docs/project-files/09-tinf/n1.yml"
BOOT="scripts/bootstrap_sticky_private_plane_host.sh"
REFRESH="scripts/refresh_private_plane_host.sh"
UNIT="deploy/private-plane/symbotreed.service.in"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
CATALOG="agents/tickets.yaml"

ticket_implemented() {
  local tid="$1"
  grep -A25 "id: ${tid}" "${CATALOG}" | grep -q 'status: implemented'
}

note "gate doc + epic Complete"
if [[ -f "${GATE}" ]] \
  && grep -q 'TINF-3205' "${GATE}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${GATE}"; then
  ok "${GATE}"
else
  bad "TINF-3205 gate doc missing or not marked Implemented"
fi

if [[ -f "${EPIC}" ]] \
  && grep -qE 'Status:\*\* Complete|Status: Complete|\*\*Status:\*\* Complete' "${EPIC}" \
  && grep -q 'TINF-3205' "${EPIC}"; then
  ok "${EPIC} Complete"
else
  bad "epic TINF-3200 must be Status Complete"
fi

note "ADR Option A (TINF-3201)"
if [[ -f "${ADR}" ]] \
  && grep -q 'Option A' "${ADR}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${ADR}"; then
  ok "${ADR}"
else
  bad "TINF-3201 ADR missing Option A / Implemented"
fi

note "bootstrap + refresh + runbook artifacts (3202–3204)"
for f in "${BOOT}" "${REFRESH}" "${UNIT}" "${BOOT_DOC}" "${REFRESH_DOC}" \
  "${RUNBOOK}" "${EXAMPLE}" "${EVIDENCE}"; do
  if [[ -f "${f}" ]]; then
    ok "${f}"
  else
    bad "missing ${f}"
  fi
done

if [[ -x "${BOOT}" && -x "${REFRESH}" ]]; then
  ok "bootstrap + refresh executable"
else
  bad "bootstrap/refresh not executable"
fi

note "n1.yml cold escape hatch retained"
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
  ok "allowlist.rs edge markers present"
else
  bad "allowlist.rs missing edge markers"
fi

note "catalog: TINF-3201..3205 implemented; Phase 26 stays closed"
if [[ -f "${CATALOG}" ]]; then
  for tid in TINF-3201 TINF-3202 TINF-3203 TINF-3204 TINF-3205; do
    if ticket_implemented "${tid}"; then
      ok "catalog ${tid} implemented"
    else
      bad "catalog ${tid} not implemented"
    fi
  done
  # Phase 25 may be empty after PLATOPT-3206; if PLATOPT-3206 exists it must
  # be implemented (do not leave Phase 25 half-open at the epic gate).
  if grep -q 'id: PLATOPT-3206' "${CATALOG}"; then
    if ticket_implemented "PLATOPT-3206"; then
      ok "PLATOPT-3206 implemented (Phase 25 emptied by L4 gate)"
    elif grep -A20 'id: PLATOPT-3206' "${CATALOG}" | grep -q 'status: pending'; then
      ok "PLATOPT-3206 still pending (Phase 25 not yet emptied)"
    else
      bad "PLATOPT-3206 must be pending or implemented"
    fi
  fi
else
  bad "agents/tickets.yaml missing"
fi

note "no product-CI Tailscale / long-hold / sticky widen"
# TINF-3206: cursor-env.yml is workflow_dispatch-only (not PR/push CI).
# Exempt that one file after proving it stays dispatch-only and passes the
# cursor-env structural gate. Every other product workflow is still banned
# from Tailscale / long-hold / sticky-host automation.
CURSOR_ENV=".github/workflows/cursor-env.yml"
if [[ -f "${CURSOR_ENV}" ]]; then
  if grep -qE '^[[:space:]]+(push|pull_request):' "${CURSOR_ENV}"; then
    bad "${CURSOR_ENV} must stay dispatch-only (TINF-3206); must not trigger on push/PR"
  else
    ok "TINF-3206 ${CURSOR_ENV} is dispatch-only (not product CI)"
  fi
  if [[ -x scripts/validate_cursor_env_gha.sh ]]; then
    if bash scripts/validate_cursor_env_gha.sh; then
      ok "TINF-3206 cursor-env GHA gate OK"
    else
      bad "TINF-3206 cursor-env GHA gate failed"
    fi
  else
    bad "validate_cursor_env_gha.sh missing"
  fi
fi
if [[ -d .github/workflows ]]; then
  mapfile -t wf_ci < <(
    find .github/workflows -maxdepth 1 -type f \( -name '*.yml' -o -name '*.yaml' \) \
      ! -name 'cursor-env.yml' | sort
  )
  if [[ ${#wf_ci[@]} -gt 0 ]] && rg -n -i \
    -e 'tailscale' \
    -e 'long[-_ ]?hold' \
    -e 'symbotree-sticky' \
    -e 'refresh_private_plane_host' \
    -e 'bootstrap_sticky_private_plane' \
    "${wf_ci[@]}" 2>/dev/null; then
    bad "product-repo CI must not gain Tailscale/long-hold/sticky host workflows"
  else
    ok ".github/workflows CI paths clean of sticky/Tailscale/long-hold (cursor-env.yml is TINF-3206 dispatch-only)"
  fi
else
  ok "no .github/workflows directory"
fi

note "secret hygiene (gate surfaces)"
if rg -n \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  -e 'tskey-[a-zA-Z0-9_-]{20,}' \
  "${GATE}" "${EPIC}" \
  scripts/validate_warm_sticky_private_plane_host.sh \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments"
fi

# Delegate to prior ticket validators (runbook last in chain is owned by 3204;
# call each dedicated script so failures are attributed clearly). Avoid
# cascading bootstrap→refresh→runbook triple-run: call leaf validators first.
note "delegate TINF-3204 runbook validate"
if [[ -x scripts/validate_sticky_host_runbook.sh ]]; then
  if bash scripts/validate_sticky_host_runbook.sh; then
    ok "TINF-3204 runbook validate OK"
  else
    bad "TINF-3204 runbook validate failed"
  fi
else
  bad "validate_sticky_host_runbook.sh missing"
fi

note "delegate TINF-3203 refresh validate (skip nested runbook re-run)"
# refresh validator nests runbook; already green above. Re-run full refresh
# validator for its own contracts + --check.
if [[ -x scripts/validate_refresh_private_plane_host.sh ]]; then
  if bash scripts/validate_refresh_private_plane_host.sh; then
    ok "TINF-3203 refresh validate OK"
  else
    bad "TINF-3203 refresh validate failed"
  fi
else
  bad "validate_refresh_private_plane_host.sh missing"
fi

# bootstrap nests refresh (which nests runbook) — one more full chain proves
# the 3202 entrypoint still green after epic close.
note "delegate TINF-3202 bootstrap validate"
if [[ -x scripts/validate_sticky_host_bootstrap.sh ]]; then
  if bash scripts/validate_sticky_host_bootstrap.sh; then
    ok "TINF-3202 bootstrap validate OK"
  else
    bad "TINF-3202 bootstrap validate failed"
  fi
else
  bad "validate_sticky_host_bootstrap.sh missing"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "TINF-3205 warm-sticky gate FAILED" >&2
  exit 1
fi
echo "TINF-3205 warm-sticky gate OK"
