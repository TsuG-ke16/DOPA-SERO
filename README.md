# DOPA vs SERO（ドパガキ＆セロガキ育成ソフト）

パソコンの作業内容に応じて、**タスクバーに常駐するドット絵キャラクター** が **セロガキ**（穏やか集中体）か **ドパガキ**（脳汁ドバドバ体）に成長する **Pure Rust (Tauri v2) ＋ React ＋ Tailwind CSS** 製 Windows デスクトップアプリ ＋ YouTube 連携拡張機能です。

## 主な機能
- **完全単体 `.exe`（Python 不要）**：Win32 アクティブウィンドウ監視・離席検知・進化・フレネミー・Adaption Labs API・ローカル HTTP API をすべて Rust ネイティブで内蔵しています。
- **タスクバーヒーロー風の常駐ミニバー**：ドラッグで好きな位置へ移動、クリックで横長 2 カラムのモダン詳細ウィンドウを開閉できます。
- **Adaption Labs API 連携（趣味・二つ名・文脈セリフ・冷笑システム）**：起動しているゲームやソフトの履歴からキャラの趣味タグ・二つ名・セリフ・冷笑コメントをリアルタイムに生成します（オフライン時自動フォールバック付き）。
- **フレネミー機能（ON/OFF 可能）**：
  - **セロガキ**：誘惑タブ閉じ（`Ctrl+W`）・0.75倍速＆モノクロ化・5秒深呼吸タイム・Google/ストレッチ検索起動・最小化
  - **ドパガキ**：勝手に YouTube 起動・2倍速化・Shorts 自動スクロール・おすすめ動画自動再生・最小化
- **YouTube 拡張機能（Manifest V3）**：ドパガキ時は中央軸回転のパチンコ風レインボー背景（ボタン UI は変更しない）、セロガキ時は 0.75 倍速＆モノクロ化に対応。
- **進化図鑑＆デバッグタブ**：全 11 形態の解放コレクション、よく使うアプリ TOP 5、各種デバッグ操作を内蔵。

## ディレクトリ構成
```text
DOPA-SERO/
├── セットアップ.bat          # 初回ワンクリック構築（自動管理者昇格・Chrome拡張5秒ガイド付き）
├── setup.ps1                # Node.js / Rust 自動導入＆リリースビルド
├── 起動.bat                  # 単体 .exe 起動（管理者権限不要）
├── build_release.ps1        # 配布用インストーラー (.exe / .msi) 生成
├── .env.example             # Adaption API キー設定テンプレート
├── desktop-tauri/           # Tauri v2 (Rust) + React + TypeScript + Tailwind CSS
│   ├── public/art/          # 部屋・こども（5つの見た目）・きせかえ12こ のドット絵PNG
│   ├── src/                 # React UI (App.tsx, TaskbarBar.tsx, api.ts)
│   └── src-tauri/src/       # Pure Rust バックエンド (win32.rs, state.rs, adaption.rs, local_api.rs, lib.rs)
└── youtube-extension/       # Chrome / Edge 用 Manifest V3 拡張機能
```

## セキュリティ設計
- ローカル HTTP API (`127.0.0.1:18429`) はループバック限定バインド・`Host` ヘッダ検証（DNS Rebinding 対策）・`Origin` 制限（拡張機能＆Tauri のみ許可）・レート制限・入力サニタイズを実装。
- YouTube 拡張機能は `innerHTML` 不使用（XSS 対策）。
- API キー（`.env` / `adaption_settings.json`）および個人利用履歴（`save_data.json`）は `.gitignore` で除外。
- Release の zip やインストーラーに `.env` / `adaption_settings.json` を入れない（同梱するのは `.env.example` だけ）。

## セットアップ＆起動
1. **`セットアップ.bat`** をダブルクリック（Node.js / Rust 確認〜ビルド〜Chrome 拡張ガイドまで自動）
2. Adaption API を使う場合は `.env` に `ADAPTION_API_KEY` を記入
   - Release からインストーラー（MSI / NSIS）や exe をダウンロードして使う場合は、アプリの「設定」タブから APIキー（とモデル名）を入力できます。設定タブで保存した値が `.env` より優先されます。
   - 保存先はこのPCのアプリ用データフォルダ `%APPDATA%\com.dopasero.pet\adaption_settings.json` です。Program Files にインストールした場合でも保存できます（以前のバージョンで exe の隣に保存したキーは、初回起動時にこのフォルダへコピーされます）。
3. **`起動.bat`** をダブルクリックで起動
