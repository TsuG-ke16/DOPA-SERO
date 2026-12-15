@echo off
cd /d "%~dp0"
if exist ".\desktop-tauri\src-tauri\target\release\dopa-sero-tauri.exe" (
    start "" ".\desktop-tauri\src-tauri\target\release\dopa-sero-tauri.exe"
) else (
    start "" ".\desktop-tauri\src-tauri\target\debug\dopa-sero-tauri.exe"
)
