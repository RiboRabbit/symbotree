#!/usr/bin/env bash
# Build a shareable zip: dist/StoryCanvas-<os>.zip
# Uses a local .venv so pip never writes scripts into the system Python.
# PyInstaller cannot cross-compile — run this on the OS you want to ship.
set -euo pipefail
cd "$(dirname "$0")"

if [[ ! -x .venv/bin/python ]]; then
  echo "Creating .venv"
  python3 -m venv .venv
fi

PY=.venv/bin/python
"$PY" -m pip install -q -U pip
"$PY" -m pip install -q -e ".[desktop]"
if ! "$PY" -c "import tkinter" >/dev/null 2>&1; then
  echo "Note: python3-tk is missing. The status panel will not be inside this build."
  echo "On Ubuntu/Debian: sudo apt-get install python3-tk"
  echo "The exe still starts the stage and opens a window; close the terminal to quit."
fi
"$PY" make_icons.py
"$PY" -m PyInstaller --noconfirm --clean story_canvas.spec

SHARE=dist/StoryCanvas
if [[ "$(uname -s)" == "Darwin" && -d "dist/Story Canvas.app" ]]; then
  mkdir -p "$SHARE"
  rm -rf "$SHARE/Story Canvas.app"
  cp -R "dist/Story Canvas.app" "$SHARE/"
fi

"$PY" -c "from zip_share import finish_share; p=finish_share('dist/StoryCanvas'); print(p); print(f'bytes={p.stat().st_size}')"
echo "Share the zip: dist/StoryCanvas-*.zip"
echo "Windows teammates: run build_desktop.bat — that zip contains StoryCanvas.exe"
