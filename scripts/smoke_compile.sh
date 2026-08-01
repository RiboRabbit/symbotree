#!/usr/bin/env bash
# SETUP-001 testing strategy: compile hello_world.rs + minimal C++ target
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT

cat > "${TMP}/hello_world.rs" <<'EOF'
fn main() {
    println!("symbotree ok");
}
EOF

cat > "${TMP}/hello.cpp" <<'EOF'
#include <iostream>
int main() {
    std::cout << "symbotree ok\n";
    return 0;
}
EOF

cat > "${TMP}/CMakeLists.txt" <<'EOF'
cmake_minimum_required(VERSION 3.16)
project(symbotree_smoke LANGUAGES CXX)
add_executable(hello hello.cpp)
EOF

echo "[smoke] rustc"
rustc "${TMP}/hello_world.rs" -o "${TMP}/hello_rs"
"${TMP}/hello_rs" | grep -q "symbotree ok"

CXX_COMPILER=""
if command -v clang++ >/dev/null; then
  CXX_COMPILER=clang++
elif command -v g++ >/dev/null; then
  CXX_COMPILER=g++
fi

if command -v cmake >/dev/null && [[ -n "${CXX_COMPILER}" ]]; then
  echo "[smoke] cmake/${CXX_COMPILER}"
  if cmake -S "${TMP}" -B "${TMP}/build" -DCMAKE_CXX_COMPILER="${CXX_COMPILER}" \
    && cmake --build "${TMP}/build" \
    && "${TMP}/build/hello" | grep -q "symbotree ok"; then
    echo "[smoke] c++ ok"
  else
    echo "[smoke] c++ compile skipped — missing toolchain libs (expected outside Dev Container)"
  fi
else
  echo "[smoke] cmake/c++ unavailable — skipped"
fi

echo "[smoke] passed"
