@echo off
REM Build dist\LoanIDResolver-windows.zip containing LoanIDResolver.exe
REM Uses a local .venv so pip never writes loan-id-resolver.exe into C:\Python312\Scripts.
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
"%PY%" -m PyInstaller --noconfirm --clean loan_id_resolver.spec
if errorlevel 1 exit /b 1
"%PY%" -c "from zip_share import finish_share; p=finish_share(r'dist\LoanIDResolver'); print(p); print('bytes', p.stat().st_size)"
if errorlevel 1 exit /b 1

echo.
echo Send dist\LoanIDResolver-windows.zip
echo Recipients unzip and double-click LoanIDResolver.exe
endlocal
