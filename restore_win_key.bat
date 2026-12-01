@echo off
chcp 65001 >nul
title Corex Taskbar - restaurer la touche Windows

rem --- Relance automatique en administrateur si besoin ---
net session >nul 2>&1
if %errorlevel% neq 0 (
    echo Demande des droits administrateur...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo Restauration de la touche Windows...
echo.
rem Supprime la valeur "Scancode Map" (remap Win -> F24).
rem Attention : si tu avais d'autres remaps de touches dans cette valeur, ils sont supprimes aussi.
reg query "HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layout" /v "Scancode Map" >nul 2>&1
if %errorlevel% neq 0 (
    echo Aucun remap trouve : la touche Windows est deja normale.
) else (
    reg delete "HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layout" /v "Scancode Map" /f
    if %errorlevel% equ 0 (
        echo.
        echo OK. Redemarre le PC pour que la touche Windows redevienne normale.
    ) else (
        echo.
        echo ERREUR : impossible de supprimer la valeur.
    )
)
echo.
pause
