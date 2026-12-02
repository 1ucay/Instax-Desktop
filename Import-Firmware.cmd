@echo off
setlocal
cd /d "%~dp0"
if exist "firmware\Import-Firmware.ps1" (
  powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0firmware\Import-Firmware.ps1"
) else (
  powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0tools\firmware\Import-Firmware.ps1" -Manifest "%~dp0assets\firmware\manifest.json" -Output "%~dp0assets\firmware\firmware.zip"
)
if errorlevel 1 pause
