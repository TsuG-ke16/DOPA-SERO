@echo off
cd /d "%~dp0"
echo === DOPA vs SERO リビルド開始 ===
taskkill /F /T /IM dopa-sero-tauri.exe >nul 2>&1
timeout /t 1 /nobreak >nul
cd desktop-tauri
call npm run build
if %errorlevel% neq 0 (
    echo [ERROR] フロントエンドビルドに失敗しました。
    pause
    exit /b 1
)
cd src-tauri
cargo build --release
if %errorlevel% neq 0 (
    echo [ERROR] Rust ビルドに失敗しました。
    pause
    exit /b 1
)
cd ..\..
echo === リビルド完了！アプリを起動します ===
start "" ".\desktop-tauri\src-tauri\target\release\dopa-sero-tauri.exe"
