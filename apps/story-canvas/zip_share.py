"""Zip dist/StoryCanvas for sharing."""

from __future__ import annotations

import platform
import zipfile
from pathlib import Path

SHARE_README = """Story Canvas
============

1. Unzip this archive.
2. Double-click StoryCanvas.exe (Windows).
   On Mac, open Story Canvas.app if present, or StoryCanvas.
   On Linux, run StoryCanvas.
3. A standalone window opens. Close the small status panel to quit.

Talks are stored on this machine:

  Windows  %APPDATA%\\StoryCanvas
  macOS    ~/Library/Application Support/StoryCanvas
  Linux    ~/.local/share/story-canvas

No Python. No Docker. No login.
"""


def platform_tag(system: str | None = None) -> str:
    name = (system or platform.system()).lower()
    return {"darwin": "macos", "windows": "windows"}.get(name, "linux")


def exe_name(system: str | None = None) -> str:
    if platform_tag(system) == "windows":
        return "StoryCanvas.exe"
    return "StoryCanvas"


def zip_share(share: Path | str, dest_dir: Path | str | None = None) -> Path:
    share_path = Path(share)
    if not share_path.is_dir():
        raise FileNotFoundError(f"share folder missing: {share_path}")
    out_dir = Path(dest_dir) if dest_dir else share_path.parent
    out = out_dir / f"StoryCanvas-{platform_tag()}.zip"
    if out.exists():
        out.unlink()
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(share_path.rglob("*")):
            if path.suffix == ".pyc":
                continue
            zf.write(path, path.relative_to(share_path.parent).as_posix())
    return out


def finish_share(share: Path | str, dest_dir: Path | str | None = None) -> Path:
    share_path = Path(share)
    share_path.mkdir(parents=True, exist_ok=True)
    (share_path / "README.txt").write_text(SHARE_README, encoding="utf-8")
    return zip_share(share_path, dest_dir=dest_dir)
