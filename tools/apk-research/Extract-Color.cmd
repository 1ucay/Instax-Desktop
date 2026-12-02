@echo off
setlocal
cd /d "%~dp0"
where py >nul 2>nul
if errorlevel 1 (
    python "%~dp0Extract-Color.py" %*
) else (
    py -3 "%~dp0Extract-Color.py" %*
)
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" echo Extraction failed: %RC%
pause
exit /b %RC%
