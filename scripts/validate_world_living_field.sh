#!/usr/bin/env bash
# WORLD-3306 — Living World Field epic catalog / KPI / clinic gate.
#
# Asserts WORLD-3301..3305 evidence + KPI floors, clinic bridge dry_run,
# AUTONOMY_EDGE_TOOLS byte-stability, ultimate-epochs charter, catalog
# WORLD-3301..3306 implemented, epic Complete, and next_open(27) empty.
# Mirrors scripts/validate_platopt_cadence_gate.sh cadence pattern.
# Never requires a live private-plane daemon and never embeds token values.
#
# Usage:
#   bash scripts/validate_world_living_field.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

EPIC="docs/project-files/14-world/WORLD-3300-living-world-pack-context.md"
EPOCHS="docs/project-files/14-world/WORLD-3300-ultimate-epochs.md"
GATE="docs/project-files/14-world/WORLD-3306-clinic-ultimate-scope-gate.md"
EVIDENCE="docs/project-files/14-world/WORLD-3306-gate-evidence.json"
EV2="docs/project-files/14-world/WORLD-3302-kpi-evidence.json"
EV3="docs/project-files/14-world/WORLD-3303-kpi-evidence.json"
EV4="docs/project-files/14-world/WORLD-3304-kpi-evidence.json"
EV5="docs/project-files/14-world/WORLD-3305-kpi-evidence.json"
ENTRY="scripts/cloud_run_entrypoint.sh"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
CATALOG="agents/tickets.yaml"
VALIDATE_PY="python/symbotree_orchestrator/symbotree_orchestrator/world_validate.py"
CLINIC_PY="python/symbotree_orchestrator/symbotree_orchestrator/world_clinic.py"

ticket_implemented() {
  local tid="$1"
  grep -A25 "id: ${tid}" "${CATALOG}" | grep -q 'status: implemented'
}

note "gate doc + epic Complete + epochs charter"
if [[ -f "${GATE}" ]] \
  && grep -q 'WORLD-3306' "${GATE}" \
  && grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${GATE}"; then
  ok "${GATE}"
else
  bad "WORLD-3306 gate doc missing or not marked Implemented"
fi

if [[ -f "${EPIC}" ]] \
  && grep -qE 'Status:\*\* Complete|Status: Complete|\*\*Status:\*\* Complete' "${EPIC}" \
  && grep -q 'WORLD-3306' "${EPIC}"; then
  ok "${EPIC} Complete"
else
  bad "epic WORLD-3300 must be Status Complete"
fi

if [[ -f "${EPOCHS}" ]] \
  && grep -q 'E1' "${EPOCHS}" \
  && grep -q 'E2' "${EPOCHS}" \
  && grep -q 'E3' "${EPOCHS}" \
  && grep -q 'E4' "${EPOCHS}" \
  && grep -q 'E5' "${EPOCHS}" \
  && grep -q 'E6' "${EPOCHS}" \
  && grep -qE 'E∞|Infinite horizon' "${EPOCHS}"; then
  ok "${EPOCHS} E1–E∞ charter"
else
  bad "ultimate-epochs.md missing E1–E∞ table"
fi

note "prior evidence + clinic/validate modules (3302–3306)"
for f in "${EV2}" "${EV3}" "${EV4}" "${EV5}" "${EVIDENCE}" "${VALIDATE_PY}" "${CLINIC_PY}"; do
  if [[ -f "${f}" ]]; then
    ok "${f}"
  else
    bad "missing ${f}"
  fi
done

note "KPI floor markers in 3305 evidence"
if grep -q 'session_reduction_ratio' "${EV5}" \
  && grep -q 'break_even_turn' "${EV5}" \
  && grep -q 'repo_fit_ratio' "${EV5}" \
  && grep -q 'travel_mandatory' "${EV5}" \
  && grep -q 'patch_over_B' "${EV5}"; then
  ok "3305 KPI markers"
else
  bad "3305 evidence missing session/RepoFit/patch KPI markers"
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
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && grep -q 'world_3306_keeps_pack_context_off_autonomy_edge' "${ALLOW}"; then
  if PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}" python3 - <<'PY'
import re
from pathlib import Path
from symbotree_orchestrator.world_clinic import FROZEN_AUTONOMY_EDGE_TOOLS

text = Path("crates/symbotree-daemon/src/allowlist.rs").read_text(encoding="utf-8")
m = re.search(r"pub const AUTONOMY_EDGE_TOOLS: &\[&str\] = &\[(.*?)\];", text, re.S)
assert m, "AUTONOMY_EDGE_TOOLS missing"
items = sorted(re.findall(r'"([^"]+)"', m.group(1)))
assert "pack_context" not in items, items
assert items == sorted(FROZEN_AUTONOMY_EDGE_TOOLS), items
print("edge tools byte-stable:", ",".join(items))
PY
  then
    ok "allowlist.rs edge markers + pack_context denied + byte-stable"
  else
    bad "allowlist.rs EDGE_TOOLS drift or pack_context on edge"
  fi
else
  bad "allowlist.rs missing edge markers"
fi

note "catalog: WORLD-3301..3306 implemented; Phase 27 empty"
if [[ -f "${CATALOG}" ]]; then
  for tid in WORLD-3301 WORLD-3302 WORLD-3303 WORLD-3304 WORLD-3305 WORLD-3306; do
    if ticket_implemented "${tid}"; then
      ok "catalog ${tid} implemented"
    else
      bad "catalog ${tid} not implemented"
    fi
  done
else
  bad "agents/tickets.yaml missing"
fi

note "LangGraph verify_world WORLD-3306"
PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}" \
  python3 - <<'PY' || fail=1
import asyncio
from pathlib import Path
from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.world_validate import verify_world

root = Path(".").resolve()
result = asyncio.run(verify_world(root, ticket_id="WORLD-3306"))
assert result.get("ok") is True, result
assert result.get("skipped") is False
closed = result["chunks"]["epic_closed"]
assert closed["catalog_next_open_phase27"] is None, closed
nxt = closed["catalog_next_open"]
assert nxt is None or str(nxt).startswith("CLOUD-16"), closed
catalog = load_catalog(root)
assert catalog.next_open(27) is None
gn = catalog.next_open()
assert gn is None or str(gn.id).startswith("CLOUD-16")
print("world_validate WORLD-3306 ok; next_open(27) None; global may be E4")
PY

note "clinic bridge dry_run main_untouched"
PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}" \
  python3 - <<'PY' || fail=1
import asyncio
from pathlib import Path
from symbotree_orchestrator.world_clinic import run_clinic_bridge

root = Path(".").resolve()
result = asyncio.run(run_clinic_bridge(root, context="heal", dry_run=True))
assert result.get("ok") is True, result
assert result.get("main_untouched") is True, result
assert result.get("force_push_main") is False, result
assert result.get("dry_run") is True, result
assert int(result.get("locus_count") or 0) >= 1, result
print("clinic bridge dry_run ok; main_untouched")
PY

note "secret hygiene (gate surfaces)"
if command -v rg >/dev/null 2>&1; then
  if rg -n \
    -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
    -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
    -e 'tskey-[a-zA-Z0-9_-]{20,}' \
    "${GATE}" "${EPIC}" "${EVIDENCE}" "${EPOCHS}" \
    scripts/validate_world_living_field.sh \
    2>/dev/null; then
    bad "plaintext secret patterns found"
  else
    ok "no plaintext secret assignments"
  fi
else
  ok "rg unavailable; skip secret pattern scan"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "WORLD-3306 world living field gate FAILED" >&2
  exit 1
fi
echo "WORLD-3306 world living field gate OK"
