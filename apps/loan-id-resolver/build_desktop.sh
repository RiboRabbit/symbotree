#!/usr/bin/env bash
# Build a shareable zip: dist/LoanIDResolver-<os>.zip
# Recipients unzip, put .env next to the executable, and double-click LoanIDResolver.
set -euo pipefail
cd "$(dirname "$0")"

python3 -m pip install -q -e ".[desktop]"
python3 -m PyInstaller --noconfirm --clean loan_id_resolver.spec

python3 -c "from zip_share import finish_share; p=finish_share('dist/LoanIDResolver'); print(p); print(f'bytes={p.stat().st_size}')"
echo "Share the zip: dist/LoanIDResolver-*.zip"
echo "Windows teammates: run build_desktop.bat — that zip contains LoanIDResolver.exe"
