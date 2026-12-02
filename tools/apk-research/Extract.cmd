@echo off
setlocal
if "%~1"=="" (
  echo Drag an APK or APKM file onto this CMD, or run Extract.cmd "path-to.apk"
  pause
  exit /b 1
)
where py >nul 2>nul
if errorlevel 1 (
  python "%~dp0Extract-Instax-APK.py" %*
) else (
  py -3 "%~dp0Extract-Instax-APK.py" %*
)
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Extraction failed: %RC%
pause
exit /b %RC%
