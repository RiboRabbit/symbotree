"""Zip dist/LoanIDResolver for sharing. Never packs a live .env."""

from __future__ import annotations

import platform
from pathlib import Path
import zipfile

SHARE_README = """Loan ID Resolver
================

1. Unzip this archive.
2. Copy .env.example to .env (same folder as the app).
3. Fill in PGHOST, PGPORT, PGUSER, PGPASSWORD.
4. Double-click LoanIDResolver.exe (Windows).
   On Mac/Linux, double-click LoanIDResolver.
   Your browser opens. Close the small status window to quit.

No Docker. No terminal. Keep .env in this folder — do not email the password file.
"""


def platform_tag(system: str | None = None) -> str:
    name = (system or platform.system()).lower()
    return {"darwin": "macos", "windows": "windows"}.get(name, "linux")


def exe_name(system: str | None = None) -> str:
    """PyInstaller adds .exe only on Windows."""
    if platform_tag(system) == "windows":
        return "LoanIDResolver.exe"
    return "LoanIDResolver"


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


def finish_share(
    share: Path | str,
    *,
    example_env: Path | str | None = None,
    dest_dir: Path | str | None = None,
) -> Path:
    """Copy .env.example + README into the share folder, then zip it."""
    share_path = Path(share)
    share_path.mkdir(parents=True, exist_ok=True)
    if example_env is not None:
        example = Path(example_env)
    else:
        example = share_path.parent.parent / ".env.example"
        if not example.is_file():
            example = Path(".env.example")
    if example.is_file():
        (share_path / ".env.example").write_bytes(example.read_bytes())
    (share_path / "README.txt").write_text(SHARE_README, encoding="utf-8")
    return zip_share(share_path, dest_dir=dest_dir)
