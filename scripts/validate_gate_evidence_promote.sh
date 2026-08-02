#!/usr/bin/env bash
# SELFOPT-1705 — structural validation for gate evidence & promote discipline.
#
# Checks gate-evidence runbook + agent prompt pack, machine-readable manifest,
# CI/SAST workflow contracts, closed-loop OVERSEER / PR_METADATA / CI_GATES /
# main_untouched / never-force-push-main markers, dry-run smoke, and secret
# hygiene. Never requires a live private host.
#
# Usage:
#   bash scripts/validate_gate_evidence_promote.sh
#   bash scripts/validate_gate_evidence_promote.sh --with-closed-loop
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

WITH_CLOSED_LOOP=0
for arg in "$@"; do
  case "${arg}" in
    --with-closed-loop) WITH_CLOSED_LOOP=1 ;;
    -h|--help)
      sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "ops runbook (gate evidence & promote discipline)"
DOC="docs/project-files/07-selfopt/SELFOPT-1705-gate-evidence-promote.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1705' "${DOC}" \
  && grep -q 'fmt' "${DOC}" \
  && grep -q 'clippy' "${DOC}" \
  && grep -qE 'sast|SAST' "${DOC}" \
  && grep -q 'ci.yml' "${DOC}" \
  && grep -q 'sast-scan.yml' "${DOC}" \
  && grep -qE 'compliance-hook|OVERSEER' "${DOC}" \
  && grep -q 'main_untouched' "${DOC}" \
  && grep -q 'list_promote_status' "${DOC}" \
  && grep -qi 'force-push\|force_push_main' "${DOC}" \
  && grep -qi 'rollback\|close PR' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -qi 'prompt pack' "${DOC}" \
  && grep -q 'smoke_gate_evidence_promote' "${DOC}" \
  && grep -q 'gate-evidence-promote.manifest.json' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "agent prompt pack"
PACK="docs/project-files/07-selfopt/SELFOPT-1705-agent-prompt-pack.md"
if [[ -f "${PACK}" ]] \
  && grep -q 'SELFOPT-1705' "${PACK}" \
  && grep -q 'fmt' "${PACK}" \
  && grep -q 'clippy' "${PACK}" \
  && grep -qE 'sast|SAST' "${PACK}" \
  && grep -q 'PR_METADATA' "${PACK}" \
  && grep -qE 'CI_GATES|ci_gates' "${PACK}" \
  && grep -q 'list_promote_status' "${PACK}" \
  && grep -q 'main_untouched' "${PACK}" \
  && grep -qi 'force-push\|force_push_main' "${PACK}" \
  && grep -qi 'close PR\|rollback' "${PACK}" \
  && grep -qi 'private' "${PACK}" \
  && grep -q 'SELFOPT-1706' "${PACK}"; then
  ok "${PACK}"
else
  bad "missing or incomplete ${PACK}"
fi

note "machine-readable gate-evidence-promote manifest"
MANIFEST="deploy/private-plane/gate-evidence-promote.manifest.json"
if [[ -f "${MANIFEST}" ]] \
  && python3 - "${MANIFEST}" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
gates = set(data.get("required_ci_gates") or [])
public = data.get("public_cloud_run") or {}
overseer = data.get("overseer_hook") or {}
rollback = data.get("rollback") or {}
workflows = data.get("ci_workflows") or {}
ok = (
    data.get("ticket") == "SELFOPT-1705"
    and data.get("discipline_mode") == "cursor_agent_prompt_pack"
    and data.get("mcp_surface_growth") == "none"
    and data.get("sandbox_dir") == ".symbotree/closed-loop-sandbox"
    and data.get("force_push_main") is False
    and data.get("main_untouched_required") is True
    and {"fmt", "clippy", "test", "sast"}.issubset(gates)
    and workflows.get("fmt") == ".github/workflows/ci.yml"
    and workflows.get("sast") == ".github/workflows/sast-scan.yml"
    and overseer.get("optional") is True
    and overseer.get("kind") == "OVERSEER_COMPLIANCE_HOOK"
    and overseer.get("implements_overseer_1401_1402") is False
    and overseer.get("path") == ".symbotree/closed-loop-sandbox/overseer/compliance-hook.json"
    and rollback.get("never_force_push_main") is True
    and "close_pr" in (rollback.get("pre_merge") or [])
    and data.get("promote_status_tool") == "list_promote_status"
    and public.get("allow_tools") == "autonomy-edge"
    and data.get("never_set_all_on_cloud_run") is True
    and data.get("never_force_push_main") is True
)
sys.exit(0 if ok else 1)
PY
then
  ok "${MANIFEST}"
else
  bad "${MANIFEST} incomplete gate-evidence-promote contracts"
fi

note "CI / SAST / closed-loop workflows expose required gates"
CI=".github/workflows/ci.yml"
SAST=".github/workflows/sast-scan.yml"
CLY=".github/workflows/closed-loop-promote.yml"
if [[ -f "${CI}" ]] \
  && grep -qE 'cargo fmt|Format' "${CI}" \
  && grep -q 'clippy' "${CI}" \
  && grep -q 'cargo test' "${CI}" \
  && [[ -f "${SAST}" ]] \
  && grep -qiE 'sast|SARIF' "${SAST}" \
  && [[ -f "${CLY}" ]] \
  && grep -qi 'force-push\|Never force-pushes' "${CLY}"; then
  ok "ci.yml + sast-scan.yml + closed-loop-promote.yml gate surfaces"
else
  bad "CI/SAST/closed-loop workflow gate surfaces incomplete"
fi

note "closed-loop sandbox / OVERSEER / promote contracts + autonomy-edge"
CL="crates/symbotree-bootstrap/src/closed_loop.rs"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
CLDOC="docs/project-files/05-autonomy-ops/closed-loop-promote.md"
if [[ -f "${CL}" ]] \
  && grep -q 'REQUIRED_CI_GATES' "${CL}" \
  && grep -q 'PR_METADATA.json' "${CL}" \
  && grep -q 'CI_GATES.json' "${CL}" \
  && grep -q 'compliance-hook.json' "${CL}" \
  && grep -q 'main_untouched' "${CL}" \
  && grep -q 'force_push_main' "${CL}" \
  && grep -q 'closed-loop-sandbox' "${CL}" \
  && [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}" \
  && [[ -f "${CLDOC}" ]] \
  && grep -q 'fmt' "${CLDOC}" \
  && grep -q 'clippy' "${CLDOC}" \
  && grep -qiE 'sast|SAST' "${CLDOC}" \
  && grep -qi 'force-push\|force_push_main' "${CLDOC}" \
  && grep -qE 'compliance-hook|OVERSEER' "${CLDOC}"; then
  ok "closed-loop + edge + OVERSEER/promote contracts"
else
  bad "closed-loop/edge/OVERSEER/promote contracts incomplete"
fi

note "offline dry-run smoke"
SMOKE="scripts/smoke_gate_evidence_promote.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'fmt' "${SMOKE}" \
  && grep -q 'clippy' "${SMOKE}" \
  && grep -q 'sast' "${SMOKE}" \
  && grep -q 'gate_evidence_promote_smoke' "${SMOKE}" \
  && grep -q 'main_untouched' "${SMOKE}" \
  && grep -q 'compliance-hook' "${SMOKE}" \
  && grep -q 'force_push_main' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

SMOKE_ARGS=(--dry-run)
if [[ "${WITH_CLOSED_LOOP}" -eq 1 ]]; then
  SMOKE_ARGS+=(--with-closed-loop)
fi

if python3 "${SMOKE}" "${SMOKE_ARGS[@]}" >/tmp/selfopt-1705-smoke.json 2>/tmp/selfopt-1705-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1705-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1705-smoke.json \
    && grep -q '"gate_evidence_promote_smoke": true' /tmp/selfopt-1705-smoke.json \
    && grep -q '"discipline_mode": "cursor_agent_prompt_pack"' /tmp/selfopt-1705-smoke.json \
    && grep -q '"sandbox_dir": ".symbotree/closed-loop-sandbox"' /tmp/selfopt-1705-smoke.json \
    && grep -q '"public_edge_allow_tools": "autonomy-edge"' /tmp/selfopt-1705-smoke.json \
    && grep -q '"widens_public_cloud_run": false' /tmp/selfopt-1705-smoke.json \
    && grep -q '"requires_live_private_host": false' /tmp/selfopt-1705-smoke.json \
    && grep -q '"force_push_main": false' /tmp/selfopt-1705-smoke.json \
    && grep -q '"main_untouched_required": true' /tmp/selfopt-1705-smoke.json \
    && grep -q '"overseer_implements_1401_1402": false' /tmp/selfopt-1705-smoke.json \
    && grep -q '"rollback_never_force_push_main": true' /tmp/selfopt-1705-smoke.json; then
    ok "dry-run gate evidence / promote discipline smoke passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1705-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1705-smoke.err >&2 || true
  cat /tmp/selfopt-1705-smoke.json >&2 || true
fi

if [[ "${WITH_CLOSED_LOOP}" -eq 1 ]]; then
  note "optional closed-loop pipeline structural validate (--skip-soak --skip-cli)"
  if bash scripts/validate_closed_loop_pipeline.sh --skip-soak --skip-cli; then
    ok "validate_closed_loop_pipeline.sh structural path"
  else
    bad "validate_closed_loop_pipeline.sh structural path failed"
  fi
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_gate_evidence_promote.py \
  scripts/validate_gate_evidence_promote.sh \
  docs/project-files/07-selfopt/SELFOPT-1705-gate-evidence-promote.md \
  docs/project-files/07-selfopt/SELFOPT-1705-agent-prompt-pack.md \
  deploy/private-plane/gate-evidence-promote.manifest.json \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1705 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1705 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1705 validation OK"
