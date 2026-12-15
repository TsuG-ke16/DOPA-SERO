#Requires -Version 5.1
<#
.SYNOPSIS
  配布用スタンドアロンインストーラー (.exe / .msi) をビルドします。
  受け取る側のPCには Rust も Node.js も不要になります。
#>

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

Write-Host "=== DOPA vs SERO 配布用インストーラービルド ===" -ForegroundColor Cyan
Push-Location ".\desktop-tauri"
npm install
npx tauri build
Pop-Location

Write-Host ""
Write-Host "ビルド完了！出力先:" -ForegroundColor Green
Write-Host "  desktop-tauri\src-tauri\target\release\bundle\" -ForegroundColor Green
