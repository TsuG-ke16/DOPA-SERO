@echo off
cd /d "%~dp0"

:: 初回セットアップのため管理者権限へ自動昇格（winget でのツール導入用）
net session >nul 2>&1
if %errorlevel% neq 0 (
    echo 管理者権限でセットアップを起動します...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0setup.ps1"
pause
