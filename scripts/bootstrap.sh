#!/usr/bin/env bash
# SETUP-005: Tree-sitter grammars & SQLite bootstrap (+ optional SETUP-004 bpftime)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="${ROOT}/build/grammars"
MARKER="${BUILD_DIR}/.bootstrap-complete"
THIRD_PARTY="${ROOT}/third_party"

mkdir -p "${BUILD_DIR}" "${THIRD_PARTY}" "${ROOT}/.symbotree"

log() { printf '[bootstrap] %s\n' "$*"; }

ensure_bpftime() {
  # SETUP-004: always honour the flag, even on SETUP-005 idempotent re-runs.
  if [[ "${SYMBOTREE_BOOTSTRAP_BPFTIME:-0}" == "1" ]]; then
    log "running SETUP-004 bpftime bootstrap"
    bash "${ROOT}/scripts/bootstrap_bpftime.sh"
  else
    log "bpftime bootstrap skipped (set SYMBOTREE_BOOTSTRAP_BPFTIME=1 to enable)"
  fi
}

if [[ -f "${MARKER}" ]]; then
  # Idempotency: skip heavy grammar work when marker + expected artifacts exist.
  if [[ -f "${BUILD_DIR}/README.md" ]]; then
    log "already complete — skipping grammar downloads (idempotent)"
    ensure_bpftime
    exit 0
  fi
fi

log "checking toolchains"
command -v rustc >/dev/null && rustc --version || log "warn: rustc missing"
command -v python3 >/dev/null && python3 --version || log "warn: python3 missing"
command -v clang >/dev/null && clang --version | head -n1 || log "warn: clang missing"
command -v sqlite3 >/dev/null && sqlite3 --version || log "warn: sqlite3 missing"

# Grammar metadata — Rust crates pull official Tree-sitter grammars via Cargo.
# This script records the expected grammar set and prepares shared-object slots
# for future C bindings used by non-Rust consumers.
cat > "${BUILD_DIR}/README.md" <<'EOF'
# Tree-sitter grammar bootstrap

Primary grammar consumption is via Rust crates:

- `tree-sitter-python`
- `tree-sitter-rust`
- `tree-sitter-javascript`
- `tree-sitter-cpp`
- `tree-sitter-go`
- `tree-sitter-java`
- `tree-sitter-kotlin-ng` (Kotlin; fwcd `tree-sitter-kotlin` pins tree-sitter <0.23)
- `tree-sitter-xml`
- `tree-sitter-sequel` (SQL; `tree-sitter-sql` 0.0.2 is unmaintained)
EOF

GRAMMARS=(python rust javascript cpp go java kotlin xml sql)
for g in "${GRAMMARS[@]}"; do
  stub="${BUILD_DIR}/tree-sitter-${g}.status"
  if [[ ! -f "${stub}" ]]; then
    echo "pending-via-cargo-or-future-binding" > "${stub}"
    log "registered grammar slot: ${g}"
  fi
done

# Keep a stable third_party README (SETUP-004 docs live there permanently).
if [[ ! -f "${THIRD_PARTY}/README.md" ]]; then
  cat > "${THIRD_PARTY}/README.md" <<'EOF'
# third_party

Place vendored dependencies here.

## bpftime (SETUP-004)

```bash
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh
```

Fetches the `third_party/bpftime` submodule (or shallow-clones upstream) and
runs `make release` so `bpftime` + `libbpftime-agent.so` land in `~/.bpftime`.
EOF
fi

ensure_bpftime

# Python orchestrator editable install when possible
if [[ -f "${ROOT}/python/symbotree_orchestrator/pyproject.toml" ]]; then
  log "installing Python orchestrator (editable, best-effort)"
  python3 -m pip install --user -e "${ROOT}/python/symbotree_orchestrator" >/dev/null 2>&1 \
    || python3 -m pip install --break-system-packages -e "${ROOT}/python/symbotree_orchestrator" >/dev/null 2>&1 \
    || log "warn: pip install skipped — use PYTHONPATH=python/symbotree_orchestrator"
fi

date -u +"%Y-%m-%dT%H:%M:%SZ" > "${MARKER}"
log "bootstrap complete"
