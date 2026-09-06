@echo off
REM Build dist\StoryCanvas-windows.zip containing StoryCanvas.exe
REM Uses a local .venv so pip never writes into C:\Python\Scripts.
REM Run this on Windows — PyInstaller cannot cross-compile from Linux or Mac.
setlocal
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
  echo Creating .venv
  python -m venv .venv
  if errorlevel 1 (
    echo Failed to create .venv. Install Python 3.10+ and retry.
    exit /b 1
  )
)

set "PY=.venv\Scripts\python.exe"
"%PY%" -m pip install -q -U pip
if errorlevel 1 exit /b 1
"%PY%" -m pip install -q -e ".[desktop]"
if errorlevel 1 exit /b 1
"%PY%" make_icons.py
if errorlevel 1 exit /b 1
"%PY%" -m PyInstaller --noconfirm --clean story_canvas.spec
if errorlevel 1 exit /b 1
"%PY%" -c "from zip_share import finish_share; p=finish_share(r'dist\StoryCanvas'); print(p); print('bytes', p.stat().st_size)"
if errorlevel 1 exit /b 1

echo.
echo Send dist\StoryCanvas-windows.zip
echo Recipients unzip and double-click StoryCanvas.exe
endlocal
