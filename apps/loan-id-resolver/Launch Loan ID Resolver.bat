@echo off
cd /d "%~dp0"
if exist "dist\LoanIDResolver\LoanIDResolver.exe" (
  start "" "dist\LoanIDResolver\LoanIDResolver.exe"
  exit /b 0
)
if exist "LoanIDResolver.exe" (
  start "" "LoanIDResolver.exe"
  exit /b 0
)
where python >nul 2>nul
if %ERRORLEVEL%==0 (
  start "" python desktop.py
  exit /b 0
)
echo Install Python 3.10+ or run build_desktop.bat to make LoanIDResolver.exe.
pause
