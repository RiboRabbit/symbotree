#!/usr/bin/env bash
# Build a shareable zip: dist/LoanIDResolver-<os>.zip
# Recipients unzip, put .env next to the executable, and double-click LoanIDResolver.
# Uses a local .venv so pip never writes scripts into the system Python.
set -euo pipefail
cd "$(dirname "$0")"

if [[ ! -x .venv/bin/python ]]; then
  echo "Creating .venv"
  python3 -m venv .venv
fi

PY=.venv/bin/python
"$PY" -m pip install -q -U pip
"$PY" -m pip install -q -e ".[desktop]"
"$PY" -m PyInstaller --noconfirm --clean loan_id_resolver.spec

"$PY" -c "from zip_share import finish_share; p=finish_share('dist/LoanIDResolver'); print(p); print(f'bytes={p.stat().st_size}')"
echo "Share the zip: dist/LoanIDResolver-*.zip"
echo "Windows teammates: run build_desktop.bat — that zip contains LoanIDResolver.exe"
