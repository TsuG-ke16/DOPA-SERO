# DOPA vs SERO（ドパガキ＆セロガキ育成ソフト）

<p align="center">
  <img src="docs/preview.png" alt="DOPA vs SERO プレビュー" width="760" />
</p>

パソコンの作業内容に応じて、**タスクバーやデスクトップに住むドット絵キャラクター**が **セロガキ**（穏やか集中）や **ドパガキ**（ハイテンション刺激寄り）へ変化・成長する、**Pure Rust (Tauri v2) ＋ React ＋ TypeScript ＋ Tailwind CSS** 製の Windows デスクトップアプリ ＋ Chrome/Edge 連携拡張機能です。

## 主な機能

- **完全単体 `.exe`（Python 不要・自動アップデート対応）**
  - Win32 アクティブウィンドウ監視・離席検知・ポイント計測・ローカル HTTP API・Adaption AI 連携をすべて Rust ネイティブで実装。
- **パソコンの中に住むピクセルアートの部屋**
  - 部屋の家具をクリックしてすべての機能にアクセスできます（普段はラベル非表示、ホバー時のみ表示）：
    - **クローゼット** → きがえる（探検アイテム＋カスタムスキン）
    - **窓** → カーテン開閉
    - **棚の本** → **きろく**（今日のセロ／ドパ合計、1週間グラフ、よく使うアプリのタップ分類）
    - **パソコン画面** → **いっしょに集中**（15 / 25 / 50 分タイマー＆稼働中は YouTube を強制ブロック）
    - **ドア** → おでかけ（アイテム拾い＆帰還時に Adaption AI が「おみやげ話」を生成）
  - **時間帯の変化＆深夜の睡眠**：朝・昼・夕方・夜・深夜で窓とドアの外の空・部屋照明が変化し、深夜はベッド横でスヤスヤ寝ます（ドパ暴走だけは起きています）。
  - **ドパ／セロ別の内装小物**：状態に応じてネオンポスター・エナドリ缶・観葉植物・木漏れ日・マグカップの湯気などが部屋に現れます。
- **タスクバー常駐ミニ部屋＆デスクトップ散歩**
  - Windows 11 のタスクバー上へ直接乗るミニ部屋オーバーレイ。
  - デスクトップへ散歩に出すと、開いているウィンドウの上へ飛び移ったり側面・画面端をよじ登ったりして遊びます。
- **API キー不要の Adaption Labs AI 連携**
  - Vercel Serverless Function 経由のレート制限付き安全プロキシ＋Adaption Inference Stack（`stack/gemma-4-26b-a4b-it-1`）を標準組み込み。
  - 使っているアプリの割合（%）とジャンル傾向（開発／資料・創作／ゲーム／動画・配信／SNS・通話）に合わせて、キャラの口調・話題・二つ名・おでかけの土産話が変化します。
  - 専用にファインチューニングした LoRA モデル（`Qwen/Qwen3.5-4B` / Win Rate 96.15%）の学習データ・Model Card も `ai-training/` に収録しています。
- **ドパガキの暴走・セロる＆ゲームお誘い**
  - YouTube 拡張機能連携（2倍速・Shortsスクロール・集中中の強制ブロック）や、登録したゲームへの「これやらない？」お誘い機能を搭載（設定画面から項目ごとに ON/OFF 可能）。
- **カスタムスキン対応**
  - 設定画面から `skins/` フォルダを開いて透過 PNG を置くだけで、キャラ見た目やきせかえアイテムを自由に差し替え可能。

## インストール（ユーザー向け）

[GitHub Releases](https://github.com/TsuG-ke16/DOPA-SERO/releases/latest) から最新版をダウンロードしてください：
- **`DOPA.vs.SERO_*_x64-setup.exe`**（推奨インストーラー）
- **`DOPA-SERO-youtube-extension.zip`**（任意：YouTube 連携・集中ブロックを使う場合は解凍して `chrome://extensions` から「パッケージ化されていない拡張機能を読み込む」）

API キーの設定は不要です。起動するだけでそのまま使えます。

## ディレクトリ構成

```text
DOPA-SERO/
├── desktop-tauri/           # Tauri v2 (Rust) + React + TypeScript + Tailwind CSS
│   ├── public/art/          # 部屋・こども（5段階）・きせかえ12種のピクセルアート PNG
│   ├── src/                 # React UI (App.tsx, room/, pet/, components/, settings/)
│   └── src-tauri/src/       # Pure Rust バックエンド (lib.rs, state.rs, adaption.rs, desktop_pet.rs, pet_sim.rs, win32.rs, local_api.rs, skins.rs, updater.rs)
├── youtube-extension/       # Chrome / Edge 用 Manifest V3 拡張機能
├── ai-proxy-vercel/         # レート制限付き Adaption AI プロキシ (Vercel Serverless Function)
├── ai-training/             # 専用モデル学習データセット (1,398件) & Model Card
├── セットアップ.bat / setup.ps1 / 起動.bat / リビルド.bat / build_release.ps1
└── .env.example             # ローカル開発用テンプレート（直接 Adaption API を叩く場合のみ）
```

## セキュリティ設計

- **API キー非同梱**：配布バイナリやリポジトリに `ADAPTION_API_KEY` を一切含めず、サーバー側プロキシ（レート制限・入力サイズ制限・モデル固定）経由で安全に通信。
- **ローカル HTTP API (`127.0.0.1:18429`)**：ループバック限定バインド、`Host` ヘッダ検証（DNS Rebinding 対策）、`Origin` 制限、入力サニタイズ、カスタムスキンのパストラバーサル＆PNGマジックバイト検証を実装。
- **Chrome 拡張機能**：`innerHTML` 不使用（DOM API のみで XSS 対策）。
- **個人データ除外**：`.env`、`save_data.json`、`adaption_settings.json`、`ai-training/checkpoints/` は `.gitignore` で除外。

## 開発者向けビルド

```powershell
# 初回セットアップ（Node.js / Rust 確認〜ビルド）
.\セットアップ.bat

# 単体リビルド（.exe のみ高速更新）
.\リビルド.bat

# テスト実行
cd desktop-tauri\src-tauri && cargo test
```
