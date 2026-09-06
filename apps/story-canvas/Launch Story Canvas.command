#!/bin/bash
# Double-click on macOS. Uses the built app if present, otherwise Python.
cd "$(dirname "$0")"
if [[ -d "./dist/Story Canvas.app" ]]; then
  exec open "./dist/Story Canvas.app"
fi
if [[ -x ./dist/StoryCanvas/StoryCanvas ]]; then
  exec ./dist/StoryCanvas/StoryCanvas
fi
if [[ -x ./StoryCanvas ]]; then
  exec ./StoryCanvas
fi
if command -v python3 >/dev/null 2>&1; then
  exec python3 desktop.py
fi
echo "Install Python 3.10+ or run ./build_desktop.sh and share dist/StoryCanvas." >&2
exit 1
