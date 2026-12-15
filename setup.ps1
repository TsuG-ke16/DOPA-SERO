#Requires -Version 5.1
<#
.SYNOPSIS
  DOPA vs SERO ワンクリック環境構築スクリプト (Windows / Pure Rust + Tauri + React)
  - Node.js / Rust の確認＆自動導入 (winget)
  - .env 生成
  - React + Tauri リリースビルド
  - Chrome/Edge 拡張機能の 5秒導入ガイド
#>

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

function Ensure-Tool {
    param(
        [string]$CommandName,
        [string]$DisplayName,
        [string]$WingetId
    )
    if (Get-Command $CommandName -ErrorAction SilentlyContinue) {
        Write-Host "[OK] $DisplayName は既にインストールされています。" -ForegroundColor Green
        return
    }
    Write-Host "[INFO] $DisplayName が見つかりません。winget で自動インストールします..." -ForegroundColor Yellow
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        throw "winget が見つかりません。手動で $DisplayName をインストールしてください。"
    }
    winget install --id $WingetId -e --accept-source-agreements --accept-package-agreements
    $env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")
    if (-not (Get-Command $CommandName -ErrorAction SilentlyContinue)) {
        Write-Host "[WARN] $DisplayName をインストールしました。PATH反映のため一度閉じて再度 セットアップ.bat を実行してください。" -ForegroundColor Yellow
        exit 0
    }
}

Write-Host "=== DOPA vs SERO セットアップ開始 (Pure Rust + Tauri) ===" -ForegroundColor Cyan

# 1. Check / Install Node.js & Rust (Python 不要!)
Ensure-Tool -CommandName "node"  -DisplayName "Node.js (LTS)" -WingetId "OpenJS.NodeJS.LTS"
Ensure-Tool -CommandName "cargo" -DisplayName "Rust (rustup)" -WingetId "Rustlang.Rustup"

# 2. Create .env from template if missing
if (-not (Test-Path ".\.env") -and (Test-Path ".\.env.example")) {
    Copy-Item ".\.env.example" ".\.env"
    Write-Host "[INFO] .env を作成しました。Adaption API を使う場合は .env に ADAPTION_API_KEY を記入してください。" -ForegroundColor Yellow
}

# 3. Build React frontend & Rust Tauri binary
Write-Host "[1/2] フロントエンド (React + Tailwind) をインストール＆ビルド中..." -ForegroundColor Cyan
Push-Location ".\desktop-tauri"
npm install
npm run build

Write-Host "[2/2] Tauri デスクトップアプリ (Rust) をビルド中（初回は2〜3分かかります）..." -ForegroundColor Cyan
Push-Location ".\src-tauri"
cargo build --release
Pop-Location
Pop-Location

# 4. Semi-automatic Chrome / Edge extension onboarding
$extPath = (Resolve-Path ".\youtube-extension").Path
Set-Clipboard -Value $extPath

Write-Host ""
Write-Host "=== セットアップ完了！ ===" -ForegroundColor Green
Write-Host ""
Write-Host "【YouTube 拡張機能の 5秒導入ガイド】" -ForegroundColor Cyan
Write-Host "  拡張機能フォルダのパスをクリップボードにコピーしました:" -ForegroundColor White
Write-Host "  $extPath" -ForegroundColor Yellow
Write-Host ""
Write-Host "  1. 開いたブラウザ画面で「デベロッパー モード」を ON" -ForegroundColor White
Write-Host "  2.「パッケージ化されていない拡張機能を読み込む」をクリック" -ForegroundColor White
Write-Host "  3. フォルダ選択欄で Ctrl+V を押して Enter！" -ForegroundColor White
Write-Host ""

$chromePaths = @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe"
)
$edgePaths = @(
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
)

$chromeExe = $chromePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
$edgeExe = $edgePaths | Where-Object { Test-Path $_ } | Select-Object -First 1

if ($chromeExe) {
    Start-Process -FilePath $chromeExe -ArgumentList "chrome://extensions"
} elseif ($edgeExe) {
    Start-Process -FilePath $edgeExe -ArgumentList "edge://extensions"
} else {
    Start-Process explorer.exe -ArgumentList $extPath
}

Write-Host "普段の起動は「起動.bat」をダブルクリックしてください（管理者権限・Python不要）。" -ForegroundColor Green
