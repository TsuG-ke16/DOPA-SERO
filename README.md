# ドパガキ＆セロガキ育成ソフト (Dopa-Sero-Gaki)

パソコンの作業内容に応じて、**タスクバーに常駐するドット絵キャラクター** が **セロガキ**（穏やか集中体）か **ドパガキ**（脳汁ドバドバ体）に成長する Windows デスクトップアプリ ＋ YouTube 連携拡張機能です。

## 主な機能
- **タスクバーヒーロー風の常駐ミニステージ**：Windows タスクバーのすぐ上に常駐し、キャラが歩き回ったり跳ねたりします（左ドラッグで移動、左クリックで詳細画面を開閉、右クリックで各種メニュー）。
- **自動行動判定**：
  - **セロガキ**：エディター（VS Code, Cursor, Visual Studio, JetBrains系, ターミナル等）、Google 検索・ドキュメント・GitHub など
  - **ドパガキ**：YouTube・TikTok・X・Twitch・Netflix・Steam や各種 PC ゲームなど
  - **離席自動検知**：90秒以上操作がないと自動でカウント停止
- **フレネミー機能**（ON/OFF 可能）：
  - **セロガキ**：ドパ活動が続くと 3 秒カウントダウン後に誘惑タブを閉じる／最小化（阻止ボタン付き、エディターの未保存ファイルは閉じない安全設計）
  - **ドパガキ**：作業中に YouTube を開いたりウィンドウを最小化
- **YouTube 連携拡張機能（Manifest V3）**：
  - ドパガキ状態のとき、YouTube の背景を中央軸回転のパチンコ風レインボーに変化（既存ボタンUIは変更しない）
  - 動画を勝手に 2.0 倍速化、Shorts の自動スクロール、通常動画/ホームでのおすすめ動画自動再生
  - アクション発動時にタスクバーのドパガキが吹き出しで報告
- **デバッグモード**：全 11 形態の即時切替、バランススライダー、各フレネミーアクションの手動発動に対応。

## ディレクトリ構成
```text
dopa-sero-gaki/
├── main.py                  # エントリーポイント（DPI設定・二重起動防止・ログ初期化）
├── 起動.bat                  # コンソールなしで起動
├── requirements.txt         # 依存パッケージ (Pillow, pystray)
├── .env.example             # 将来の Adaption API / トークン設定用テンプレート
├── core/
│   ├── monitor.py           # Win32 アクティブウィンドウ監視＆判定
│   ├── pet_state.py         # 成長・進化ロジック＆安全なJSON永続化
│   ├── frenemy.py           # フレネミーアクション実行
│   ├── pixel_art.py         # 16x16 ドット絵スプライト＆トレイアイコン生成
│   ├── local_api.py         # セキュアなローカルHTTP API (127.0.0.1:18429)
│   └── logging_setup.py     # ローテーションログ (logs/app.log)
├── integrations/
│   └── adaption_client.py   # 今後の Adaption API 連携用非同期クライアント
├── ui/
│   ├── win32_utils.py       # Win32 タスクバー座標・オーバーレイ制御
│   ├── taskbar_widget.py    # タスクバー常駐ミニステージ＆吹き出し
│   ├── dialogs.py           # ルール設定・デバッグ画面・カウントダウントースト
│   └── app_controller.py    # メインコントローラ・詳細ウィンドウ・システムトレイ
├── youtube-extension/       # Chrome / Edge 用 Manifest V3 拡張機能
└── tests/
    └── test_core.py         # コアロジック＆セキュリティ自動テスト
```

## セキュリティ設計
- **ループバック限定＆DNS Rebinding 対策**：ローカル API は `127.0.0.1` のみにバインドし、`Host` ヘッダを厳格検証します。
- **CORS 制限**：ワイルドカード CORS (`*`) を使用せず、`chrome-extension://` / `moz-extension://` 以外のクロスオリジン要求を `403` で拒否します。
- **入力サニタイズ＆レート制限**：`/event` へのメッセージ長制限・制御文字除去・HEXカラー検証・レート制限（`429`）を実装しています。
- **XSS 対策**：拡張機能側で `innerHTML` を一切使用せず、`textContent` と DOM API のみで描画しています。
- **秘密情報の分離**：将来の Adaption API キーやローカル認証トークンは環境変数（`.env`）で管理し、`save_data.json` には保存しません。

## セットアップ＆起動
```powershell
python -m venv .venv
.\.venv\Scripts\pip install -r requirements.txt
.\.venv\Scripts\pythonw.exe main.py
```
または `起動.bat` をダブルクリックします。

### YouTube 拡張機能の読み込み（Chrome / Edge）
1. `chrome://extensions`（Edge は `edge://extensions`）を開く
2. **デベロッパー モード** を ON
3. **パッケージ化されていない拡張機能を読み込む** で `youtube-extension` フォルダを選択

## テスト実行
```powershell
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
```
