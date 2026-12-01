@echo off
chcp 65001 >nul
title Corex Taskbar - retirer le demarrage automatique

net session >nul 2>&1
if %errorlevel% neq 0 (
    echo Demande des droits administrateur...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

schtasks /Query /TN "CorexTaskbar" >nul 2>&1
if %errorlevel% neq 0 (
    echo Aucun demarrage automatique trouve.
) else (
    schtasks /Delete /TN "CorexTaskbar" /F
    echo.
    echo OK : Corex Taskbar ne demarrera plus avec Windows.
)
echo.
pause
