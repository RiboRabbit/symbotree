#!/usr/bin/env bash
# Build a shareable zip: dist/LoanIDResolver-<os>.zip
# Recipients unzip, put .env next to the executable, and double-click LoanIDResolver.
set -euo pipefail
cd "$(dirname "$0")"

python3 -m pip install -q -e ".[desktop]"
python3 -m PyInstaller --noconfirm --clean loan_id_resolver.spec

SHARE="dist/LoanIDResolver"
cp -f .env.example "$SHARE/.env.example"
cat > "$SHARE/README.txt" <<'EOF'
Loan ID Resolver
================

1. Unzip this archive.
2. Copy .env.example to .env (same folder as LoanIDResolver).
3. Fill in PGHOST, PGPORT, PGUSER, PGPASSWORD.
4. Double-click LoanIDResolver (Linux/macOS) or LoanIDResolver.exe (Windows).
   Your browser opens. Close the small status window to quit.

No Docker. No terminal. Keep .env in this folder — do not email the password file.
EOF

python3 -c "from zip_share import zip_share; p=zip_share('dist/LoanIDResolver'); print(p); print(f'bytes={p.stat().st_size}')"
echo "Share the zip: dist/LoanIDResolver-*.zip"
