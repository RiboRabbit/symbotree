#!/bin/bash
# Double-click on macOS. Uses the built app if present, otherwise Python.
cd "$(dirname "$0")"
if [[ -x ./dist/LoanIDResolver/LoanIDResolver ]]; then
  exec ./dist/LoanIDResolver/LoanIDResolver
fi
if [[ -x ./LoanIDResolver ]]; then
  exec ./LoanIDResolver
fi
if command -v python3 >/dev/null 2>&1; then
  exec python3 desktop.py
fi
echo "Install Python 3.10+ or run ./build_desktop.sh and share dist/LoanIDResolver." >&2
exit 1
