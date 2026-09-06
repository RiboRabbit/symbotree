# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec: one double-clickable Story Canvas, no Python required."""

import sys
from pathlib import Path

HERE = Path(SPECPATH)

datas = [
    ("index.html", "."),
    ("css", "css"),
    ("js", "js"),
    ("schema", "schema"),
    ("skill", "skill"),
    ("icons", "icons"),
    ("app.ico", "."),
    ("README.md", "."),
]
if (HERE / "app.icns").is_file():
    datas.append(("app.icns", "."))

hiddenimports = [
    "serve",
    "desktop",
    "tkinter",
    "tkinter.ttk",
    "_tkinter",
]

a = Analysis(
    ["desktop.py"],
    pathex=[],
    binaries=[],
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="StoryCanvas",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    icon="app.ico",
    # On Windows this file is StoryCanvas.exe (PyInstaller adds .exe).
)

coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    name="StoryCanvas",
)

if sys.platform == "darwin":
    app = BUNDLE(
        coll,
        name="Story Canvas.app",
        icon="app.icns" if (HERE / "app.icns").is_file() else "app.ico",
        bundle_identifier="app.storycanvas.desktop",
        info_plist={
            "CFBundleName": "Story Canvas",
            "CFBundleDisplayName": "Story Canvas",
            "CFBundleShortVersionString": "1.0.0",
            "NSHighResolutionCapable": True,
            "LSMinimumSystemVersion": "11.0",
        },
    )
