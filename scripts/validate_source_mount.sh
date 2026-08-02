#!/usr/bin/env bash
# SELFOPT-1702 — structural validation for platform source mount + fixture pack.
#
# Checks runbook (GCE/local/soak mount layout), manifest path contracts,
# prepare script, heal/bootstrap/crate presence, Dockerfile slim edge
# (hello.py only), dry-run smoke (query_ast_node / run_sast_scan on heal +
# crate), and secret hygiene. Never requires a live private host.
#
# Optional live gate (operator only; never print token values):
#   SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741 SYMBOTREE_RPC_TOKEN=… \
#     bash scripts/validate_source_mount.sh --live
#
# Usage:
#   bash scripts/validate_source_mount.sh
#   bash scripts/validate_source_mount.sh --live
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

note "ops runbook (source mount vs slim public edge)"
DOC="docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1702' "${DOC}" \
  && grep -q 'samples/heal-queue' "${DOC}" \
  && grep -q 'samples/bootstrap' "${DOC}" \
  && grep -q 'crates/' "${DOC}" \
  && grep -q 'query_ast_node' "${DOC}" \
  && grep -q 'run_sast_scan' "${DOC}" \
  && grep -q 'known_bug.rs' "${DOC}" \
  && grep -q 'allowlist.rs' "${DOC}" \
  && grep -q 'GCE\|gcloud' "${DOC}" \
  && grep -q 'SYMBOTREE_WORKSPACE' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -q '/work/samples/hello/hello.py' "${DOC}" \
  && grep -q 'smoke_source_mount' "${DOC}" \
  && grep -q 'prepare_private_plane_source_mount' "${DOC}" \
  && grep -qi 'NEVER\|Never' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "machine-readable mount manifest"
MANIFEST="deploy/private-plane/source-mount.manifest.json"
if [[ -f "${MANIFEST}" ]] \
  && python3 - "${MANIFEST}" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
probes = data.get("probe_paths") or {}
public = data.get("public_cloud_run") or {}
ok = (
    data.get("ticket") == "SELFOPT-1702"
    and "samples/heal-queue" in (data.get("required_directories") or [])
    and "samples/bootstrap" in (data.get("required_directories") or [])
    and "crates" in (data.get("required_directories") or [])
    and probes.get("heal_fixture") == "samples/heal-queue/known_bug.rs"
    and probes.get("platform_crate") == "crates/symbotree-daemon/src/allowlist.rs"
    and "query_ast_node" in (data.get("mcp_tools") or [])
    and "run_sast_scan" in (data.get("mcp_tools") or [])
    and public.get("allow_tools") == "autonomy-edge"
    and public.get("ships_full_crates") is False
    and public.get("ships_heal_queue_pack") is False
    and data.get("never_set_all_on_cloud_run") is True
)
sys.exit(0 if ok else 1)
PY
then
  ok "${MANIFEST}"
else
  bad "${MANIFEST} incomplete path contracts"
fi

note "fixture + crate presence under workspace"
for p in \
  samples/heal-queue/known_bug.rs \
  samples/heal-queue/poisoned_bug.c \
  samples/bootstrap/inefficient_sort_parser.cpp \
  crates/symbotree-daemon/src/allowlist.rs \
  crates/symbotree-core/src/lib.rs; do
  if [[ -f "${p}" ]]; then
    ok "${p}"
  else
    bad "missing ${p}"
  fi
done

note "prepare script writes source-mount.json"
PREPARE="scripts/prepare_private_plane_source_mount.sh"
PRINT_DIR="$(mktemp -d /tmp/selfopt-1702-prepare.XXXXXX)"
if [[ -f "${PREPARE}" && -x "${PREPARE}" ]] \
  && grep -q 'SELFOPT-1702' "${PREPARE}" \
  && grep -q 'SYMBOTREE_WORKSPACE' "${PREPARE}" \
  && grep -q 'source-mount.json' "${PREPARE}"; then
  if bash "${PREPARE}" --workspace "${ROOT}" --artifact-dir "${PRINT_DIR}" \
    >/tmp/selfopt-1702-prepare.out 2>/tmp/selfopt-1702-prepare.err; then
    if [[ -f "${PRINT_DIR}/source-mount.json" ]] \
      && [[ -f "${PRINT_DIR}/source-mount.env" ]] \
      && grep -q '"ok": true' "${PRINT_DIR}/source-mount.json" \
      && grep -q 'known_bug.rs' "${PRINT_DIR}/source-mount.json" \
      && grep -q 'allowlist.rs' "${PRINT_DIR}/source-mount.json" \
      && grep -q 'SYMBOTREE_WORKSPACE=' "${PRINT_DIR}/source-mount.env"; then
      ok "prepare artifacts"
    else
      bad "prepare artifacts incomplete"
      cat "${PRINT_DIR}/source-mount.json" >&2 || true
    fi
  else
    bad "prepare_private_plane_source_mount.sh failed"
    cat /tmp/selfopt-1702-prepare.err >&2 || true
  fi
else
  bad "prepare script missing or not executable"
fi
rm -rf "${PRINT_DIR}"

note "Dockerfile public edge stays slim (hello.py only)"
DOCKERFILE="Dockerfile"
if [[ -f "${DOCKERFILE}" ]] \
  && grep -q 'samples/hello/hello.py' "${DOCKERFILE}" \
  && grep -q '/work/samples/hello/hello.py' "${DOCKERFILE}" \
  && python3 - "${DOCKERFILE}" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text(encoding="utf-8")
marker = "FROM debian:bookworm-slim AS runtime"
runtime = text.split(marker, 1)[1] if marker in text else ""
copies = [ln.strip() for ln in runtime.splitlines() if ln.strip().startswith("COPY")]
# Runtime must ship hello.py; must not COPY crates or heal-queue into /work.
ok = (
    any("samples/hello/hello.py" in c and "/work/samples/hello/hello.py" in c for c in copies)
    and not any("heal-queue" in c for c in copies)
    and not any("/work/crates" in c for c in copies)
    and not any(c.endswith(" /work/samples") for c in copies)
)
sys.exit(0 if ok else 1)
PY
then
  ok "Dockerfile runtime slim edge fixture"
else
  bad "Dockerfile must keep slim hello.py edge (no full-tree bloat)"
fi

note "Cloud Run entrypoint stays autonomy-edge"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "${ENTRY} remains autonomy-edge"
else
  bad "Cloud Run entrypoint must stay autonomy-edge (no all)"
fi

note "offline dry-run mock (no private host)"
SMOKE="scripts/smoke_source_mount.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'query_ast_node' "${SMOKE}" \
  && grep -q 'run_sast_scan' "${SMOKE}" \
  && grep -q 'known_bug.rs' "${SMOKE}" \
  && grep -q 'allowlist.rs' "${SMOKE}" \
  && grep -q 'source_mount_smoke' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

if python3 "${SMOKE}" --dry-run >/tmp/selfopt-1702-smoke.json 2>/tmp/selfopt-1702-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1702-smoke.json \
    && grep -q '"source_mount_smoke": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"heal_query_ast_node_ok": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"heal_run_sast_scan_ok": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"crate_query_ast_node_ok": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"crate_run_sast_scan_ok": true' /tmp/selfopt-1702-smoke.json \
    && grep -q '"ships_full_tree_on_public_cloud_run": false' /tmp/selfopt-1702-smoke.json; then
    ok "dry-run source mount smoke passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1702-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1702-smoke.err >&2 || true
  cat /tmp/selfopt-1702-smoke.json >&2 || true
fi

if [[ "${LIVE}" -eq 1 ]]; then
  note "operator live gate (private plane SYMBOTREE_REMOTE_URL + SYMBOTREE_RPC_TOKEN)"
  if [[ -z "${SYMBOTREE_REMOTE_URL:-}" || -z "${SYMBOTREE_RPC_TOKEN:-}" ]]; then
    bad " --live requested but SYMBOTREE_REMOTE_URL / SYMBOTREE_RPC_TOKEN unset"
  else
    if python3 "${SMOKE}" \
      --url "${SYMBOTREE_REMOTE_URL}" \
      >/tmp/selfopt-1702-live.json 2>/tmp/selfopt-1702-live.err; then
      if grep -q '"ok": true' /tmp/selfopt-1702-live.json \
        && grep -q '"mode": "live"' /tmp/selfopt-1702-live.json \
        && grep -q '"heal_query_ast_node_ok": true' /tmp/selfopt-1702-live.json \
        && grep -q '"crate_query_ast_node_ok": true' /tmp/selfopt-1702-live.json; then
        ok "live source mount smoke passed (token not printed)"
      else
        bad "live report incomplete"
        sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
          /tmp/selfopt-1702-live.json >&2 || true
      fi
    else
      bad "live source mount smoke failed"
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/selfopt-1702-live.err >&2 || true
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/selfopt-1702-live.json >&2 || true
    fi
  fi
else
  note "live gate skipped (no --live; private host not required)"
  ok "structural path only"
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_source_mount.py \
  scripts/prepare_private_plane_source_mount.sh \
  scripts/validate_source_mount.sh \
  docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md \
  deploy/private-plane/source-mount.manifest.json \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1702 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1702 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1702 validation OK"
