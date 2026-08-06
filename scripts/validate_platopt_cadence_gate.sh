#!/usr/bin/env bash
# PLATOPT-3206 — epic catalog / structural gate for MCP-strict platform self-heal.
#
# Asserts 3201..3205 evidence artifacts, cadence runbook, attestation index,
# policy governor, public edge isolation, catalog PLATOPT-3201..3206
# implemented, epic Complete, and next_open(25) empty (via catalog statuses).
# Delegates to validate_platopt_policy.sh — does not redesign policy.
# Never requires a live private-plane daemon and never embeds token values.
#
# Usage:
#   bash scripts/validate_platopt_cadence_gate.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

EPIC="docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md"
GATE="docs/project-files/13-platopt/PLATOPT-3206-cadence-catalog-gate.md"
EVIDENCE="docs/project-files/13-platopt/PLATOPT-3206-gate-evidence.json"
EV1="docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json"
EV2="docs/project-files/13-platopt/PLATOPT-3202-ingest-evidence.json"
EV3="docs/project-files/13-platopt/PLATOPT-3203-probe-evidence.json"
EV4="docs/project-files/13-platopt/PLATOPT-3204-campaign-evidence.json"
POLICY=".symbotree/platopt-policy.json"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
CATALOG="agents/tickets.yaml"
VALIDATE_PY="python/symbotree_orchestrator/symbotree_orchestrator/platopt_validate.py"

ticket_implemented() {
  local tid="$1"
  grep -A25 "id: ${tid}" "${CATALOG}" | grep -q 'status: implemented'
}

note "gate doc + epic Complete"
if [[ -f "${GATE}" ]] \
  && grep -q 'PLATOPT-3206' "${GATE}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${GATE}"; then
  ok "${GATE}"
else
  bad "PLATOPT-3206 gate doc missing or not marked Implemented"
fi

if [[ -f "${EPIC}" ]] \
  && grep -qE 'Status:\*\* Complete|Status: Complete|\*\*Status:\*\* Complete' "${EPIC}" \
  && grep -q 'PLATOPT-3206' "${EPIC}"; then
  ok "${EPIC} Complete"
else
  bad "epic PLATOPT-3200 must be Status Complete"
fi

note "prior evidence + policy artifacts (3201–3205)"
for f in "${EV1}" "${EV2}" "${EV3}" "${EV4}" "${POLICY}" "${EVIDENCE}" "${VALIDATE_PY}"; do
  if [[ -f "${f}" ]]; then
    ok "${f}"
  else
    bad "missing ${f}"
  fi
done

note "cadence runbook markers"
if grep -q 'Failure triage' "${GATE}" \
  && grep -q 'L5' "${GATE}" \
  && grep -q 'agent-local' "${GATE}" \
  && grep -q 'platopt_validate' "${GATE}"; then
  ok "runbook L4/L5/triage/validate markers"
else
  bad "cadence runbook missing required markers"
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

note "catalog: PLATOPT-3201..3206 implemented; Phase 25 empty"
if [[ -f "${CATALOG}" ]]; then
  for tid in PLATOPT-3201 PLATOPT-3202 PLATOPT-3203 PLATOPT-3204 PLATOPT-3205 PLATOPT-3206; do
    if ticket_implemented "${tid}"; then
      ok "catalog ${tid} implemented"
    else
      bad "catalog ${tid} not implemented"
    fi
  done
else
  bad "agents/tickets.yaml missing"
fi

note "LangGraph verify_platopt PLATOPT-3206"
PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}" \
  python3 - <<'PY' || fail=1
import asyncio
from pathlib import Path
from symbotree_orchestrator.platopt_validate import verify_platopt

root = Path(".").resolve()
result = asyncio.run(verify_platopt(root, ticket_id="PLATOPT-3206"))
assert result.get("ok") is True, result
assert result.get("skipped") is False
closed = result["chunks"]["epic_closed"]
assert closed["catalog_next_open_phase25"] is None, closed
assert closed["catalog_next_open"] is None, closed
print("platopt_validate PLATOPT-3206 ok")
PY

note "delegate PLATOPT-3205 policy validate"
if [[ -x scripts/validate_platopt_policy.sh ]] || [[ -f scripts/validate_platopt_policy.sh ]]; then
  if bash scripts/validate_platopt_policy.sh; then
    ok "PLATOPT-3205 policy validate OK"
  else
    bad "PLATOPT-3205 policy validate failed"
  fi
else
  bad "validate_platopt_policy.sh missing"
fi

note "secret hygiene (gate surfaces)"
if command -v rg >/dev/null 2>&1; then
  if rg -n \
    -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
    -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
    -e 'tskey-[a-zA-Z0-9_-]{20,}' \
    "${GATE}" "${EPIC}" "${EVIDENCE}" \
    scripts/validate_platopt_cadence_gate.sh \
    2>/dev/null; then
    bad "plaintext secret patterns found"
  else
    ok "no plaintext secret assignments"
  fi
else
  ok "rg unavailable; skip secret pattern scan"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "PLATOPT-3206 platopt cadence gate FAILED" >&2
  exit 1
fi
echo "PLATOPT-3206 platopt cadence gate OK"
