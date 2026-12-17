# DOPA vs SERO（ドパガキ＆セロガキ育成ソフト）

<p align="center">
  <img src="docs/preview.png" alt="DOPA vs SERO プレビュー" width="800" />
</p>

パソコンの作業内容に応じて、**タスクバーやデスクトップに住むドット絵キャラクター**が **セロガキ**（穏やか集中）や **ドパガキ**（ハイテンション刺激寄り）へ変化・成長する、**Pure Rust (Tauri v2) ＋ React ＋ TypeScript ＋ Tailwind CSS** 製の Windows デスクトップアプリ ＋ Chrome/Edge 連携拡張機能です。

---

## 🏆 第2回 ShipLab Hackathon（2026年12月）作品

本アプリは **[ShipLab Hackathon](https://shiplabhackathon.jp/)**（第2回・2026年12月開催）のために制作しました。

### テーマ「2026年」×「デスクトップに住むドパガキ＆セロガキ」

- **2026年のリアルな PC 日常を映す鏡**
  - ショート動画・SNS・通知・AI・マルチタスクに囲まれ、「気づけば脳汁（ドーパミン）を消費し続けてしまう」一方で、「穏やかに集中して開発や創作を進めたい（セロトニン）」と揺れ動くのが 2026 年の日常です。
  - **DOPA vs SERO** は、あなたの PC の使い方（使っているアプリの割合・作業の偏り）をそのまま映し出し、**「デスクトップの中に住み着く相棒」** として一緒に暮らす育成ソフトです。
- **チャット欄の外へ飛び出した 2026 年の AI 体験**
  - AI は「プロンプトを打って質問する道具」から、**あなたの作業環境を理解してタスクバーの隅やウィンドウの縁で勝手にしゃべりかけてくる存在**へ。
  - 開発が多ければビルドや進捗ネタに染まり、ドパに偏れば部屋がネオン＆エナドリだらけになって YouTube で暴走し、セロに偏れば木漏れ日の部屋で YouTube をブロックしながら一緒に「もくもく集中」してくれます。深夜になれば部屋が暗くなってベッドの横で `Zzz…` と眠ります。

---

## 🖼️ 画面イメージ

### 部屋の変化（ドパ暴走 / セロ極み / 深夜のおやすみ）
<p align="center">
  <img src="docs/preview-scenes.png" alt="部屋の変化プレビュー" width="800" />
</p>

### 「いっしょに集中（YouTube 強制ブロック）」＆「きろく（1週間レポート）」
<p align="center">
  <img src="docs/preview-focus-report.png" alt="いっしょに集中ときろく" width="800" />
</p>

---

## 🤖 Adaption Labs 活用ポイント

- **API キー設定ゼロで即体験**：Vercel Serverless Function 経由のレート制限付き安全プロキシ＋Adaption Inference Stack（`stack/gemma-4-26b-a4b-it-1` / `agentic_memory` + `self_improvement`）を標準組み込み。ダウンロードした直後から AI 対話が動きます。
- **アプリ使用割合（%）による人格・言動適応**：よく使うアプリの割合とジャンル傾向（開発／資料・創作／ゲーム／動画・配信／SNS・通話）を自動集計し、口調・話題・二つ名・おでかけの「土産話」までリアルタイムに適応させます。
- **AutoScientist による専用モデル学習**：1,398 件の 5 段階キャラ対話データセットで `Qwen/Qwen3.5-4B`（LoRA）をファインチューニングし、1イテレーションで **Win Rate 96.15%** を達成（データセット・Model Card は [`ai-training/`](ai-training/) に収録）。

---

## 主な機能

- **完全単体 `.exe`（Python 不要・自動アップデート対応）**：Win32 アクティブウィンドウ監視・離席検知・ポイント計測・ローカル HTTP API・Adaption AI 連携をすべて Rust ネイティブで内蔵。
- **パソコンの中に住むピクセルアートの部屋**：家具をクリックして全機能へアクセス（普段はラベル非表示、ホバー時のみ表示）：
  - **クローゼット** → きがえる（探検アイテム＋カスタムスキン）
  - **窓** → カーテン開閉
  - **棚の本** → **きろく**（今日のセロ／ドパ合計、1週間グラフ、よく使うアプリのタップ分類）
  - **パソコン画面** → **いっしょに集中**（15 / 25 / 50 分タイマー＆稼働中は YouTube を強制ブロック）
  - **ドア** → おでかけ（アイテム拾い＆帰還時に Adaption AI が「おみやげ話」を生成）
- **タスクバー常駐ミニ部屋＆デスクトップ散歩**：Windows 11 のタスクバー上に直接乗るミニ部屋と、開いているウィンドウへ飛び移り・壁よじ登りして遊ぶデスクトップペット。
- **ドパガキの暴走・セロる＆ゲームお誘い**：YouTube 拡張機能連携（2倍速・Shortsスクロール・集中中の強制ブロック）や、登録したゲームへの「これやらない？」お誘い機能（設定画面から ON/OFF 可能）。
- **カスタムスキン対応**：設定画面から `skins/` フォルダを開いて透過 PNG を置くだけで、キャラ見た目やきせかえアイテムを自由に差し替え可能。

---

## インストール（ユーザー向け）

[GitHub Releases](https://github.com/TsuG-ke16/DOPA-SERO/releases/latest) から最新版をダウンロードしてください：
- **`DOPA.vs.SERO_*_x64_en-US.msi`**（推奨インストーラー）
- **`DOPA-SERO-youtube-extension.zip`**（任意：YouTube 連携・集中ブロックを使う場合は解凍して `chrome://extensions` から「パッケージ化されていない拡張機能を読み込む」）

> ※ 個人開発アプリのため初回実行時に Windows の保護画面（SmartScreen）が表示されることがあります。その場合は「詳細情報」→「実行」を押して進めてください。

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
├── docs/                    # README 用プレビュー画像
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
