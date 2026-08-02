#!/usr/bin/env bash
# BOOTSTRAP-701: compare raw source line/function counts against the generated
# SQLite AST graph and assert parity (zero ERROR nodes required).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CACHE="${SYMBOTREE_HOST_PARSE_CACHE:-${ROOT}/.symbotree/host-parse-cache.db}"
THREADS="${SYMBOTREE_PARSER_THREADS:-}"
TMP_JSON="$(mktemp)"
trap 'rm -f "${TMP_JSON}"' EXIT

log() { printf '[host-parse-parity] %s\n' "$*"; }

cd "${ROOT}"

BIN=""
if [[ -x "${ROOT}/target/release/symbotree" ]]; then
  BIN="${ROOT}/target/release/symbotree"
elif [[ -x "${ROOT}/target/debug/symbotree" ]]; then
  BIN="${ROOT}/target/debug/symbotree"
fi

ARGS=(--format json --cache "${CACHE}" --no-vault host-parse --parity true --cache-write true)
if [[ -n "${THREADS}" ]]; then
  ARGS+=(--threads "${THREADS}")
fi
ARGS+=(--root "${ROOT}")

if [[ -n "${BIN}" ]]; then
  log "using ${BIN}"
  "${BIN}" "${ARGS[@]}" >"${TMP_JSON}"
else
  log "building/running via cargo"
  cargo run --quiet -p symbotree-cli --bin symbotree -- "${ARGS[@]}" >"${TMP_JSON}"
fi

python3 - "${TMP_JSON}" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as fh:
    doc = json.load(fh)
report = doc.get("report", doc)
ok = bool(report.get("ok"))
parity_ok = bool(report.get("parity_ok"))
error_free = bool(report.get("error_free"))
raw_lines = int(report.get("total_raw_lines") or 0)
ast_lines = int(report.get("total_ast_lines") or 0)
raw_fns = int(report.get("total_raw_functions") or 0)
ast_fns = int(report.get("total_ast_functions") or 0)
ast_nodes = int(report.get("total_ast_nodes") or 0)
files_parsed = int(report.get("files_parsed") or 0)
print(
    f"raw_lines={raw_lines} ast_lines={ast_lines} "
    f"raw_functions={raw_fns} ast_functions={ast_fns} "
    f"ast_nodes={ast_nodes} files_parsed={files_parsed} "
    f"error_free={error_free} parity_ok={parity_ok} ok={ok}"
)
if not error_free:
    raise SystemExit("FAIL: ERROR/MISSING nodes present during host parse")
if not parity_ok or not ok:
    raise SystemExit(f"FAIL: parity assertion failed: {report.get('detail')}")
if ast_nodes < ast_fns + files_parsed:
    raise SystemExit("FAIL: AST node count too small relative to functions")
if abs(raw_lines - ast_lines) > files_parsed:
    raise SystemExit("FAIL: line-count parity window exceeded")
print("PASS: host-parse line/function/AST parity")
PY

log "parity script complete"
