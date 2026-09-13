#!/usr/bin/env bash
# KERNEL-4203: nm -C text-symbol audit on the public-edge symbotreed artifact.
# Mutator count must be 0. Finding execute_ast_surgery in T/t symbols is red.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "${ROOT}"

BIN="${1:-}"
if [[ -z "${BIN}" ]]; then
  cargo build -p symbotree-daemon --bin symbotreed --features public-edge
  BIN="${ROOT}/target/debug/symbotreed"
fi

if [[ ! -x "${BIN}" ]]; then
  echo "audit_public_edge_mutator_symbols: missing binary ${BIN}" >&2
  exit 1
fi

TOKENS=(execute_ast_surgery execute_greenfield_inject stamp_surgery_persist_honesty)
hits="$(nm -C --defined-only "${BIN}" | awk '
  $2 == "T" || $2 == "t" {
    name = $0
    sub(/^[^ ]+ +[Tt] +/, "", name)
    print name
  }
')"

fail=0
for token in "${TOKENS[@]}"; do
  match="$(printf '%s\n' "${hits}" | awk -v t="${token}" '
    {
      n = split($0, a, "::")
      if (a[n] == t) print
    }
  ')"
  if [[ -n "${match}" ]]; then
    echo "RED: public-edge mutator text symbol(s) for ${token}:" >&2
    echo "${match}" >&2
    fail=1
  fi
done

if [[ "${fail}" -ne 0 ]]; then
  echo "KERNEL-4203 FAIL: nm mutator symbol count > 0 on ${BIN}" >&2
  exit 1
fi

echo "KERNEL-4203 OK: nm mutator symbol count == 0 on ${BIN}"
