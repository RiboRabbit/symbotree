@echo off
cd /d "%~dp0"
if exist "dist\StoryCanvas\StoryCanvas.exe" (
  start "" "dist\StoryCanvas\StoryCanvas.exe"
  exit /b 0
)
if exist "StoryCanvas.exe" (
  start "" "StoryCanvas.exe"
  exit /b 0
)
where python >nul 2>nul
if %ERRORLEVEL%==0 (
  start "" python desktop.py
  exit /b 0
)
echo Install Python 3.10+ or run build_desktop.bat to make StoryCanvas.exe.
pause
