"""Zip dist/LoanIDResolver for sharing. Never packs a live .env."""

from __future__ import annotations

import platform
from pathlib import Path
import zipfile


def platform_tag(system: str | None = None) -> str:
    name = (system or platform.system()).lower()
    return {"darwin": "macos", "windows": "windows"}.get(name, "linux")


def zip_share(share: Path | str, dest_dir: Path | str | None = None) -> Path:
    share_path = Path(share)
    if not share_path.is_dir():
        raise FileNotFoundError(f"share folder missing: {share_path}")
    out_dir = Path(dest_dir) if dest_dir else share_path.parent
    out = out_dir / f"LoanIDResolver-{platform_tag()}.zip"
    if out.exists():
        out.unlink()
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(share_path.rglob("*")):
            if path.name == ".env" or path.suffix == ".pyc":
                continue
            zf.write(path, path.relative_to(share_path.parent).as_posix())
    return out
