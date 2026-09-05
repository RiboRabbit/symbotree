#!/usr/bin/env bash
# Build a shareable folder: dist/LoanIDResolver/
# Recipients put .env next to the executable and double-click LoanIDResolver.
set -euo pipefail
cd "$(dirname "$0")"

python3 -m pip install -q -e ".[desktop]"
python3 -m PyInstaller --noconfirm --clean loan_id_resolver.spec

SHARE="dist/LoanIDResolver"
cp -f .env.example "$SHARE/.env.example"
cat > "$SHARE/README.txt" <<'EOF'
Loan ID Resolver
================

1. Copy .env.example to .env (same folder as LoanIDResolver).
2. Fill in PGHOST, PGPORT, PGUSER, PGPASSWORD.
3. Double-click LoanIDResolver (Linux/macOS) or LoanIDResolver.exe (Windows).
   Your browser opens. Close the small status window to quit.

No Docker. No terminal. Keep .env in this folder — do not email the password file.
EOF

echo "Share this folder: $SHARE"
ls -la "$SHARE" | head
