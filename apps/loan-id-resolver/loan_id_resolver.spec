# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec: one double-clickable app, no Docker, no Python required."""

from PyInstaller.utils.hooks import collect_all

datas = [
    ("static/index.html", "static"),
    ("static/app-icon.png", "static"),
    ("static/app-icon-32.png", "static"),
    ("app.ico", "."),
    (".env.example", "."),
]
binaries = []
hiddenimports = [
    "app",
    "desktop",
    "loan_id_resolver",
    "static",
    "tkinter",
    "tkinter.ttk",
    "_tkinter",
    "psycopg2",
    "psycopg2._psycopg",
    "psycopg2.extensions",
    "psycopg2.extras",
    "psycopg2.pool",
    "pymysql",
    "dotenv",
    "uvicorn.logging",
    "uvicorn.loops.auto",
    "uvicorn.protocols.http.auto",
    "uvicorn.protocols.websockets.auto",
    "uvicorn.lifespan.on",
]

for pkg in ("uvicorn", "fastapi", "starlette", "anyio", "pydantic", "psycopg2"):
    pkg_datas, pkg_bins, pkg_hidden = collect_all(pkg)
    datas += pkg_datas
    binaries += pkg_bins
    hiddenimports += pkg_hidden

a = Analysis(
    ["desktop.py"],
    pathex=[],
    binaries=binaries,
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
    name="LoanIDResolver",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    icon="app.ico",
    # On Windows this file is LoanIDResolver.exe (PyInstaller adds .exe).
)

coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    name="LoanIDResolver",
)
