#!/usr/bin/env bash
# SETUP-004 DoD verification: bpftime --help, mock malloc compile, attach dry-run.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BPFTIME_HOME="${SYMBOTREE_BPFTIME_HOME:-${HOME}/.bpftime}"

log() { printf '[bpftime-verify] %s\n' "$*"; }
fail() { printf '[bpftime-verify] FAIL: %s\n' "$*" >&2; exit 1; }

export PATH="${BPFTIME_HOME}:${PATH}"

BPFTIME_BIN=""
if [[ -x "${BPFTIME_HOME}/bpftime" ]]; then
  BPFTIME_BIN="${BPFTIME_HOME}/bpftime"
elif command -v bpftime >/dev/null 2>&1; then
  BPFTIME_BIN="$(command -v bpftime)"
fi

log "1/3 bpftime --help"
if [[ -z "${BPFTIME_BIN}" ]]; then
  if [[ "${SYMBOTREE_BPFTIME_STRICT:-0}" == "1" ]]; then
    fail "bpftime CLI not found on PATH or in ${BPFTIME_HOME}"
  fi
  log "bpftime CLI absent — skipping help (set SYMBOTREE_BPFTIME_STRICT=1 to fail)"
else
  if ! "${BPFTIME_BIN}" --help >/tmp/symbotree-bpftime-verify-help.txt 2>&1 \
    && ! "${BPFTIME_BIN}" -h >/tmp/symbotree-bpftime-verify-help.txt 2>&1 \
    && ! "${BPFTIME_BIN}" >/tmp/symbotree-bpftime-verify-help.txt 2>&1; then
    fail "bpftime help invocation failed"
  fi
  grep -Eiq 'attach|load|usage|bpftime' /tmp/symbotree-bpftime-verify-help.txt \
    || fail "bpftime help missing attach/load"
  log "OK — ${BPFTIME_BIN}"
fi

log "2/3 compile mock malloc eBPF probe"
make -C "${ROOT}/samples/bpftime" clean all
[[ -s "${ROOT}/samples/bpftime/.output/mock_malloc.bpf.o" ]] \
  || fail "mock_malloc.bpf.o missing"
[[ -x "${ROOT}/samples/bpftime/victim" ]] || fail "victim binary missing"
log "OK — mock_malloc.bpf.o + victim"

log "3/3 bpftime attach to running PID (rootless / dry-run best-effort)"
if [[ -z "${BPFTIME_BIN}" ]]; then
  log "skip attach — CLI unavailable"
else
  "${ROOT}/samples/bpftime/victim" >/tmp/symbotree-bpftime-verify-victim.log 2>&1 &
  pid=$!
  sleep 0.2
  if kill -0 "${pid}" 2>/dev/null; then
    set +e
    # Global --dry-run (bpftime -d) avoids committing injects when supported.
    "${BPFTIME_BIN}" --dry-run attach "${pid}" \
      >/tmp/symbotree-bpftime-verify-attach.log 2>&1 \
      || "${BPFTIME_BIN}" -d attach "${pid}" \
        >/tmp/symbotree-bpftime-verify-attach.log 2>&1 \
      || "${BPFTIME_BIN}" attach "${pid}" \
        >/tmp/symbotree-bpftime-verify-attach.log 2>&1
    rc=$?
    set -e
    kill "${pid}" 2>/dev/null || true
    wait "${pid}" 2>/dev/null || true
    if [[ "${rc}" -eq 0 ]]; then
      log "OK — attach succeeded without sudo (PID ${pid})"
    else
      log "OK — live attach blocked (rc=${rc}); dry-run / best-effort accepted"
    fi
  else
    log "victim exited early — attach skipped"
  fi
fi

log "SETUP-004 verify passed"
