@echo off
REM Build dist\LoanIDResolver-windows.zip containing LoanIDResolver.exe
cd /d "%~dp0"

python -m pip install -q -e ".[desktop]"
if errorlevel 1 exit /b 1
python -m PyInstaller --noconfirm --clean loan_id_resolver.spec
if errorlevel 1 exit /b 1
python -c "from zip_share import finish_share; p=finish_share(r'dist\LoanIDResolver'); print(p); print('bytes', p.stat().st_size)"
if errorlevel 1 exit /b 1

echo.
echo Send dist\LoanIDResolver-windows.zip
echo Recipients unzip and double-click LoanIDResolver.exe
