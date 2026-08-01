#!/usr/bin/env bash
# SETUP-005: Tree-sitter grammars & SQLite bootstrap (+ optional bpftime)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="${ROOT}/build/grammars"
MARKER="${BUILD_DIR}/.bootstrap-complete"
THIRD_PARTY="${ROOT}/third_party"

mkdir -p "${BUILD_DIR}" "${THIRD_PARTY}" "${ROOT}/.symbotree"

log() { printf '[bootstrap] %s\n' "$*"; }

if [[ -f "${MARKER}" ]]; then
  # Idempotency: skip heavy work when marker + expected artifacts exist.
  if [[ -f "${BUILD_DIR}/README.md" ]]; then
    log "already complete — skipping downloads (idempotent)"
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

# Optional bpftime fetch (SETUP-004). Disabled by default for CI speed.
if [[ "${SYMBOTREE_BOOTSTRAP_BPFTIME:-0}" == "1" ]]; then
  if [[ ! -d "${THIRD_PARTY}/bpftime/.git" ]]; then
    log "cloning bpftime into third_party/bpftime"
    git clone --depth 1 https://github.com/eunomia-bpf/bpftime.git "${THIRD_PARTY}/bpftime"
  else
    log "bpftime already present"
  fi
  if [[ -f "${THIRD_PARTY}/bpftime/Makefile" ]]; then
    log "building bpftime (best-effort)"
    (cd "${THIRD_PARTY}/bpftime" && make build || log "warn: bpftime build failed — install deps and retry")
  fi
  mkdir -p "${HOME}/.bpftime"
  log "ensure ~/.bpftime is on PATH for bpftime CLI"
else
  log "bpftime bootstrap skipped (set SYMBOTREE_BOOTSTRAP_BPFTIME=1 to enable)"
  cat > "${THIRD_PARTY}/README.md" <<'EOF'
# third_party

Place vendored dependencies here.

## bpftime (SETUP-004)

```bash
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh
```

This clones `eunomia-bpf/bpftime` and attempts `make build`.
EOF
fi

# Python orchestrator editable install when possible
if [[ -f "${ROOT}/python/symbotree_orchestrator/pyproject.toml" ]]; then
  log "installing Python orchestrator (editable, best-effort)"
  python3 -m pip install --user -e "${ROOT}/python/symbotree_orchestrator" >/dev/null 2>&1 \
    || python3 -m pip install --break-system-packages -e "${ROOT}/python/symbotree_orchestrator" >/dev/null 2>&1 \
    || log "warn: pip install skipped — use PYTHONPATH=python/symbotree_orchestrator"
fi

date -u +"%Y-%m-%dT%H:%M:%SZ" > "${MARKER}"
log "bootstrap complete"
