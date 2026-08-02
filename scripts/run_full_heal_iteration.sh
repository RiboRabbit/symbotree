#!/usr/bin/env bash
# SELFOPT-1704 — scripted one full self-heal iteration (CLI rehearsal).
#
# Default: structural validate/smoke only (no live private host, no cargo).
# --with-cli: heal-queue ingest → closed-loop dry-run → apply sandbox → assert
#             main_untouched + durable fixtures byte-identical.
#
# This mirrors the Cursor MCP loop (ingest_heal_queue → run_closed_loop →
# list_promote_status) using CLI equivalents when a private MCP host is absent.
# Public Cloud Run remains autonomy-edge and is never used for mutators.
#
# Usage:
#   bash scripts/run_full_heal_iteration.sh
#   bash scripts/run_full_heal_iteration.sh --with-cli
#   bash scripts/run_full_heal_iteration.sh --with-cli --artifact-dir artifacts/full-heal-iteration
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

WITH_CLI=0
ARTIFACT_DIR="${FULL_HEAL_ARTIFACT_DIR:-artifacts/full-heal-iteration}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --with-cli)
      WITH_CLI=1
      shift
      ;;
    --artifact-dir)
      ARTIFACT_DIR="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

echo "==> SELFOPT-1704 structural validation"
bash scripts/validate_full_heal_iteration.sh

if [[ "${WITH_CLI}" -eq 0 ]]; then
  echo "SELFOPT-1704 structural path OK (pass --with-cli for CLI rehearsal)"
  exit 0
fi

resolve_bin() {
  if [[ -n "${SYMBOTREE_BIN:-}" && -x "${SYMBOTREE_BIN}" ]]; then
    echo "${SYMBOTREE_BIN}"
    return
  fi
  if command -v symbotree >/dev/null 2>&1; then
    command -v symbotree
    return
  fi
  if [[ -x "${ROOT}/target/release/symbotree" ]]; then
    echo "${ROOT}/target/release/symbotree"
    return
  fi
  if [[ -x "${ROOT}/target/debug/symbotree" ]]; then
    echo "${ROOT}/target/debug/symbotree"
    return
  fi
  return 1
}

if ! BIN="$(resolve_bin)"; then
  echo "==> no symbotree binary; building release CLI"
  cargo build --release -p symbotree-cli
  BIN="${ROOT}/target/release/symbotree"
fi

mkdir -p "${ARTIFACT_DIR}"
QUEUE="${ARTIFACT_DIR}/heal-queue.json"
HEAL_ART="${ARTIFACT_DIR}/heal-artifacts"
SANDBOX="${ARTIFACT_DIR}/closed-loop-sandbox"
rm -rf "${HEAL_ART}" "${SANDBOX}"
mkdir -p "${HEAL_ART}"

POISONED="samples/heal-queue/poisoned_bug.c"
KNOWN="samples/heal-queue/known_bug.rs"
BEFORE_P="$(sha256sum "${POISONED}" | awk '{print $1}')"
BEFORE_K="$(sha256sum "${KNOWN}" | awk '{print $1}')"

echo "==> 1) ingest heal queue (CLI ≈ ingest_heal_queue)"
"${BIN}" --format json --no-vault heal-queue \
  --root "${ROOT}" \
  --queue "${QUEUE}" \
  --ingest-samples \
  --inject-bug \
  --persist true \
  | tee "${ARTIFACT_DIR}/ingest.json"

echo "==> 2) closed-loop dry-run (CLI ≈ run_closed_loop dry_run)"
"${BIN}" --format json --no-vault closed-loop \
  --root "${ROOT}" \
  --queue "${QUEUE}" \
  --artifact-dir "${HEAL_ART}" \
  --sandbox-dir "${SANDBOX}" \
  --demo \
  --dry-run true \
  --require-dod \
  | tee "${ARTIFACT_DIR}/dry-run.json"

python3 - <<PY
import json, sys
from pathlib import Path
doc = json.loads(Path("${ARTIFACT_DIR}/dry-run.json").read_text())
report = doc.get("report") or doc
assert report.get("mode") == "dry-run", report
assert report.get("main_untouched") is True, report
assert report.get("force_push_main") is False, report
assert report.get("ok") is True, report
print("dry-run ok; main_untouched=true; force_push_main=false")
PY

echo "==> 3) closed-loop apply sandbox (CLI ≈ run_closed_loop apply)"
"${BIN}" --format json --no-vault closed-loop \
  --root "${ROOT}" \
  --queue "${QUEUE}" \
  --artifact-dir "${HEAL_ART}" \
  --sandbox-dir "${SANDBOX}" \
  --demo \
  --apply \
  --require-dod \
  | tee "${ARTIFACT_DIR}/apply.json"

python3 - <<PY
import json, sys
from pathlib import Path
doc = json.loads(Path("${ARTIFACT_DIR}/apply.json").read_text())
report = doc.get("report") or doc
assert report.get("main_untouched") is True, report
assert report.get("force_push_main") is False, report
assert report.get("ok") is True, report
sandbox = Path("${SANDBOX}")
assert sandbox.exists(), sandbox
# Promote-status equivalent: report carries sandbox/branch + main_untouched.
status = {
    "tool": "list_promote_status",
    "main_untouched": report.get("main_untouched"),
    "force_push_main": report.get("force_push_main"),
    "mode": report.get("mode"),
    "branch": (report.get("plan") or {}).get("branch") or report.get("branch"),
    "sandbox_path": report.get("sandbox_path"),
    "status_path": report.get("status_path"),
}
Path("${ARTIFACT_DIR}/promote-status.json").write_text(
    json.dumps(status, indent=2) + "\n", encoding="utf-8"
)
print("apply ok; list_promote_status-equivalent written; main_untouched=true")
PY

AFTER_P="$(sha256sum "${POISONED}" | awk '{print $1}')"
AFTER_K="$(sha256sum "${KNOWN}" | awk '{print $1}')"
if [[ "${BEFORE_P}" != "${AFTER_P}" || "${BEFORE_K}" != "${AFTER_K}" ]]; then
  echo "FAIL: durable fixtures mutated" >&2
  exit 1
fi
echo "==> durable fixtures byte-identical"

echo "SELFOPT-1704 CLI iteration OK (sandbox=${SANDBOX}; main_untouched; never force-push main)"
