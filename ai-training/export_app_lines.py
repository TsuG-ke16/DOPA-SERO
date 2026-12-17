"""lines/*.json（5つの見た目のセリフ）を、アプリに埋めこむ1つのファイルに書き出す。

使い方（リポジトリのいちばん上で）:
    python ai-training/export_app_lines.py

書き出し先: desktop-tauri/src-tauri/src/lines/pet_lines.json
  形: {"_note": "...", "looks": {見た目のid: {場面: [セリフ…]}}}
  アプリ（Rust の mischief.rs）はビルドのときにこのファイルを exe に埋めこむ。
  lines/*.json を直したら、このスクリプトをもう一度動かしてからビルドする。
"""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "desktop-tauri" / "src-tauri" / "src" / "lines" / "pet_lines.json"

# アプリの state.rs の LOOKS と同じ並び（ドパ側から）
LOOK_IDS = ["dopa_max", "dopa", "neutral", "sero", "sero_max"]


def main() -> None:
    looks = {}
    for look_id in LOOK_IDS:
        data = json.loads((HERE / "lines" / f"{look_id}.json").read_text(encoding="utf-8"))
        # 場面の順番は元のファイルのまま。空の場面は入れない
        looks[look_id] = {scene: list(lines) for scene, lines in data["lines"].items() if lines}
    out = {
        "_note": "ai-training/lines/*.json から export_app_lines.py で書き出したもの。直接は直さない。"
        "{app}=いまのアプリ名、{game}=登録したゲーム名、{item}=拾った・着せたきせかえの名前",
        "looks": looks,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    total = sum(len(v) for m in looks.values() for v in m.values())
    print(f"{OUT} に {len(looks)} 見た目・{total} 本を書き出しました")


if __name__ == "__main__":
    main()
