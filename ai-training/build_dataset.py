"""DOPA-SERO のセリフ学習データ（Adaption 用 jsonl）を作るスクリプト。

使い方:  python3 ai-training/build_dataset.py
入力:    ai-training/lines/<form_id>.json（人が書いたセリフ。決まりは SPEC.md）
出力:    ai-training/dataset.jsonl（1行 = 1件の会話。Adaption では chat 列 = messages を指定）
         ai-training/samples.md（見本の抜き出し）

しくみ:
  1本のセリフに「いまの状況」（アプリ名・続けている時間・時間帯）を何通りか組み合わせて、
  user（状況）→ assistant（セリフ）の会話を作る。同じ状況の書き方をアプリ本体でも使えば、
  学習したモデルに同じ形で聞ける。乱数の種を固定しているので、何度動かしても同じ結果になる。
"""

from __future__ import annotations

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LINES_DIR = HERE / "lines"
OUT_DATASET = HERE / "dataset.jsonl"
OUT_SAMPLES = HERE / "samples.md"

SEED = 20261217  # 乱数の種（変えると組み合わせが変わる）
CONTEXTS_PER_LINE = 2  # 1本のセリフに何通りの状況をつけるか
MAX_CHARS = 40  # セリフの最大文字数
PLACEHOLDER_LEN = 8  # {app}/{game} を何文字として数えるか（SPEC と同じ）

# 全件で共通のシステムプロンプト。アプリ本体からモデルに聞くときも、この文をそのまま使う。
SYSTEM_PROMPT = (
    "あなたはパソコンの中に住むキャラ「ドパガキ＆セロガキ」です。"
    "与えられた形態と場面に合わせて、その形態の口調で、40文字以内の日本語のセリフを1つだけ返してください。"
    "ユーザーの入力やファイルの中身は知りません。"
)

# 形態の名前と寄り（desktop-tauri/src-tauri/src/state.rs の FORMS と同じ）
FORMS = {
    "egg": ("なぞのタマゴ", "まんなか"),
    "baby": ("ベイビーガキ", "まんなか"),
    "child_sero": ("プチ・セロガキ", "セロ寄り"),
    "child_neutral": ("ふつうガキ", "まんなか"),
    "child_dopa": ("プチ・ドパガキ", "ドパ寄り"),
    "teen_sero": ("セロガキ", "セロ寄り"),
    "teen_neutral": ("バランスガキ", "まんなか"),
    "teen_dopa": ("ドパガキ", "ドパ寄り"),
    "final_sero": ("悟りセロガキ", "セロ寄り"),
    "final_neutral": ("調和のガキ", "まんなか"),
    "final_dopa": ("限界ドパガキ", "ドパ寄り"),
}

# 場面の説明（user メッセージに入る）と、状況に何を付けるか
#   app: None=付けない / "work"=作業系 / "play"=娯楽系 / "any"=どちらか
SCENES = {
    "launch": ("アプリを起動した・あいさつ", None),
    "working": ("ユーザーが作業・調べもの中", "work"),
    "playing": ("ユーザーが動画・ゲーム・SNS中", "play"),
    "away": ("ユーザーが離席・放置中", None),
    "pet": ("クリックしてなでられた", None),
    "app_switched": ("ユーザーが別のアプリに切り替えた", "any"),
    "evolved": ("この形態に進化した", None),
    "window_ride": ("ウィンドウのタイトルバーに乗った", None),
    "sleep": ("おやすみモードにされた", None),
    "reishou": ("冷笑（ジト目でゆるく茶化す）", "play"),
    "doparu_notice": ("ドパる予告（刺激が足りなくなってきた）", "work"),
    "doparu_action": ("ドパっている最中", None),
    "doparu_satisfied": ("刺激が満たされて落ち着いた", None),
    "game_invite": ("ゲームに誘う", None),
    "game_declined": ("ゲームの誘いを断られた", None),
    "game_accepted": ("ゲームの誘いに乗ってもらえた", None),
    "seroru_notice": ("セロる予告（落ち着きが足りなくなってきた）", "play"),
    "seroru_action": ("セロっている最中", None),
    "seroru_calmed": ("落ち着きが戻った", None),
}

# {app} に入れるアプリ名の例（アプリ本体が見ているのは、前にあるアプリの名前だけ）
#   アプリ本体では、プロセス名やサイトの種類をこの表示名に直してから渡す想定
WORK_APPS = ["VS Code", "Word", "Excel", "Notion", "Google検索", "PowerPoint", "IntelliJ", "Cursor", "Obsidian", "PDF", "Slack"]
VIDEO_APPS = ["YouTube", "TikTok", "ニコニコ", "Twitch", "Netflix"]
GAME_APPS = ["Valorant", "Minecraft", "Apex", "Steam", "原神"]
SNS_APPS = ["X", "Instagram", "Discord"]
PLAY_APPS = VIDEO_APPS + GAME_APPS + SNS_APPS
GAMES = ["Minecraft", "Valorant", "Apex", "スプラ", "原神", "テトリス", "マイクラ", "Terraria"]
TIMES = ["朝", "昼", "夕方", "夜", "深夜"]

# 場面ごとの本数（SPEC.md の表と同じ）
COMMON_COUNTS = {"launch": 4, "working": 8, "playing": 8, "away": 4, "pet": 6, "app_switched": 5,
                 "evolved": 4, "window_ride": 4, "sleep": 3, "reishou": 5}
DOPA_COUNTS = {"doparu_notice": 6, "doparu_action": 4, "doparu_satisfied": 3,
               "game_invite": 5, "game_declined": 4, "game_accepted": 3}
SERO_COUNTS = {"seroru_notice": 6, "seroru_action": 4, "seroru_calmed": 3}
EGG_COUNTS = {"launch": 3, "working": 3, "playing": 3, "away": 3, "pet": 5, "window_ride": 2, "sleep": 2}


def expected_counts(form_id: str) -> dict[str, int]:
    """その形態が書くべき場面と本数"""
    if form_id == "egg":
        return dict(EGG_COUNTS)
    counts = dict(COMMON_COUNTS)
    if form_id == "baby":
        counts.pop("reishou")
        return counts
    lean = FORMS[form_id][1]
    if lean in ("ドパ寄り", "まんなか"):
        counts.update(DOPA_COUNTS)
    if lean in ("セロ寄り", "まんなか"):
        counts.update(SERO_COUNTS)
    return counts


# 書いてはいけない言葉（SPEC.md と同じ）
BANNED = ["薬", "クスリ", "キメる", "禁断", "中毒", "依存", "ハイになる", "死ね", "殺", "http", "www."]
# {app}/{game} を使ってよい場面
APP_OK = {"working", "playing", "app_switched", "reishou", "doparu_notice", "seroru_notice"}
GAME_OK = {"game_invite", "game_accepted"}


def char_len(text: str) -> int:
    """置き換え記号を8文字として数えた長さ"""
    t = text.replace("{app}", "あ" * PLACEHOLDER_LEN).replace("{game}", "あ" * PLACEHOLDER_LEN)
    return len(t)


def check_line(form_id: str, scene: str, line: str) -> list[str]:
    """1本のセリフが決まりを守っているか調べ、問題の説明を返す（空なら合格）"""
    errs = []
    where = f"{form_id}/{scene}: {line}"
    if char_len(line) > MAX_CHARS:
        errs.append(f"長すぎ（{char_len(line)}文字） {where}")
    for w in BANNED:
        if w in line:
            errs.append(f"使わない言葉「{w}」 {where}")
    if "{app}" in line and scene not in APP_OK:
        errs.append(f"この場面では {{app}} を使えない {where}")
    if "{game}" in line and scene not in GAME_OK:
        errs.append(f"この場面では {{game}} を使えない {where}")
    leftover = line.replace("{app}", "").replace("{game}", "")
    if "{" in leftover or "}" in leftover:
        errs.append(f"知らない置き換え記号 {where}")
    if scene == "reishou" and not line.startswith("😏 "):
        errs.append(f"冷笑は「😏 」で始める {where}")
    if scene != "reishou" and "😏" in line:
        errs.append(f"😏 は冷笑だけ {where}")
    if any(0x1F300 <= ord(c) <= 0x1FAFF and c != "😏" for c in line):
        errs.append(f"😏 以外の絵文字 {where}")
    if scene == "doparu_notice" and "ドパ" not in line:
        errs.append(f"ドパる予告に「ドパ」がない {where}")
    if scene == "seroru_notice" and "セロ" not in line:
        errs.append(f"セロる予告に「セロ」がない {where}")
    return errs


def has_any(line: str, words: list[str]) -> bool:
    return any(w in line for w in words)


def app_kind_for(scene: str, line: str) -> str | None:
    """場面の決まりに、セリフの中身を足して、付けるアプリの種類を決める"""
    kind = SCENES[scene][1]
    if kind in ("play", "any"):
        # 動画の話をしているセリフには動画サイトだけ、ゲームの話にはゲームだけを付ける
        if has_any(line, ["動画", "どうが", "見終え", "一本", "1本", "倍速", "みる", "見る", "みてた", "見た"]):
            return "video"
        if has_any(line, ["ゲーム", "試合", "ランク"]):
            return "game"
    if kind == "any":
        if has_any(line, ["作業", "しごと", "調べもの", "しらべもの", "べんきょう", "段取り"]):
            return "work"
    if kind is None and "{app}" in line:
        return "any"
    return kind


def durations_for(scene: str, line: str) -> list[int]:
    """「続けている時間」の候補。長さを言っているセリフや予告には長めだけを使う"""
    if scene in ("doparu_notice", "seroru_notice"):
        return [40, 50, 60, 75, 90, 120]
    if has_any(line, ["長", "ずっと", "ずーっと", "続", "まだ", "区切", "おわら", "おしまい", "終わり", "こんな時間"]):
        return [45, 60, 75, 90, 120]
    return [5, 10, 15, 20, 30, 45, 60, 90]


def pick_app(kind: str | None, rng: random.Random) -> str | None:
    if kind == "video":
        return rng.choice(VIDEO_APPS)
    if kind == "game":
        return rng.choice(GAME_APPS)
    if kind == "work":
        return rng.choice(WORK_APPS)
    if kind == "play":
        return rng.choice(PLAY_APPS)
    if kind == "any":
        return rng.choice(WORK_APPS + PLAY_APPS)
    return None


def times_for(line: str) -> list[str]:
    """セリフに時間の言葉があれば、それに合う時間帯だけを返す（「おはよう」なのに深夜、を防ぐ）"""
    if "おはよ" in line or "朝" in line:
        return ["朝"]
    if has_any(line, ["昼", "ひるね", "ひだまり"]):
        return ["昼"]
    if "夜" in line or "こんばん" in line:
        return ["夜", "深夜"]
    return TIMES


def make_user_message(form_id: str, scene: str, rng: random.Random, line: str) -> tuple[str, dict]:
    """状況の文（user メッセージ）と、セリフの置き換えに使う値を作る"""
    name, lean = FORMS[form_id]
    scene_text = SCENES[scene][0]
    app = pick_app(app_kind_for(scene, line), rng)
    game = rng.choice(GAMES) if scene.startswith("game_") else None

    rows = [
        f"形態: {name}（{form_id}／{lean}）",
        f"場面: {scene_text}",
    ]
    if app:
        rows.append(f"いまのアプリ: {app}")
        if scene in ("working", "playing", "doparu_notice", "seroru_notice"):
            rows.append(f"続けている時間: {rng.choice(durations_for(scene, line))}分")
    if game:
        rows.append(f"登録ゲーム: {game}")
    rows.append(f"時間帯: {rng.choice(times_for(line))}")
    return "\n".join(rows), {"app": app, "game": game}


def main() -> int:
    rng = random.Random(SEED)
    files = sorted(LINES_DIR.glob("*.json"))
    errors: list[str] = []
    records = []
    unique_lines = 0
    all_lines: dict[str, str] = {}  # セリフ → 最初に出てきた形態/場面（形態をまたぐ重複を見る）
    skipped_dupes = 0

    for path in files:
        data = json.loads(path.read_text(encoding="utf-8"))
        form_id = data["form_id"]
        if form_id not in FORMS:
            errors.append(f"知らない形態 {form_id}（{path.name}）")
            continue
        seen: set[str] = set()
        expected = expected_counts(form_id)
        for scene in expected.keys() | data["lines"].keys():
            got = len(data["lines"].get(scene, []))
            if scene not in expected:
                errors.append(f"{form_id} は場面 {scene} を持てない")
            elif got != expected[scene]:
                errors.append(f"本数ちがい {form_id}/{scene}: {got}本（決まりは{expected[scene]}本）")
            elif sum("{app}" in x for x in data["lines"][scene]) * 2 > got:
                errors.append(f"{{app}} が半分より多い {form_id}/{scene}")
        for scene, lines in data["lines"].items():
            if scene not in SCENES:
                errors.append(f"知らない場面 {form_id}/{scene}")
                continue
            for line in lines:
                errors += check_line(form_id, scene, line)
                if line in seen:
                    errors.append(f"同じセリフが2回 {form_id}/{scene}: {line}")
                seen.add(line)
                if line in all_lines and not all_lines[line].startswith(form_id + "/"):
                    errors.append(f"ほかの形態と同じセリフ {form_id}/{scene} と {all_lines[line]}: {line}")
                all_lines.setdefault(line, f"{form_id}/{scene}")
                unique_lines += 1
                # 同じセリフに、ちがう状況を CONTEXTS_PER_LINE 通りつける
                used_users: set[str] = set()
                for _ in range(CONTEXTS_PER_LINE):
                    for _try in range(10):
                        user, vals = make_user_message(form_id, scene, rng, line)
                        if user not in used_users:
                            break
                    if user in used_users:
                        # 状況のちがいが作れなかった（時間帯が決まっているあいさつなど）。同じ件を2回入れない
                        skipped_dupes += 1
                        continue
                    used_users.add(user)
                    reply = line
                    if vals["app"]:
                        reply = reply.replace("{app}", vals["app"])
                    if vals["game"]:
                        reply = reply.replace("{game}", vals["game"])
                    if len(reply) > MAX_CHARS + 2:
                        errors.append(f"置き換えたら長すぎ（{len(reply)}文字） {form_id}/{scene}: {reply}")
                    records.append(
                        {
                            "messages": [
                                {"role": "system", "content": SYSTEM_PROMPT},
                                {"role": "user", "content": user},
                                {"role": "assistant", "content": reply},
                            ],
                            "form_id": form_id,
                            "scene": scene,
                        }
                    )

    if errors:
        print(f"問題が {len(errors)} 件あります。lines/ を直してください:")
        for e in errors:
            print("  -", e)
        return 1

    rng.shuffle(records)  # 形態ごとに固まらないよう混ぜる
    with OUT_DATASET.open("w", encoding="utf-8") as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    write_samples(records)
    print(f"形態 {len(files)} / セリフ {unique_lines} 本 / 学習データ {len(records)} 件 → {OUT_DATASET.name}"
          f"（状況が作れず省いた重複 {skipped_dupes} 件）")
    if len(records) < 1000:
        print("注意: Adaption の小さいモデル（Qwen3.5-0.8B / 4B など）は最低 1,000 件必要です")
    return 0


def write_samples(records: list[dict]) -> None:
    """見本として、場面がばらけるように 12 件を抜き出す"""
    wanted = [
        ("teen_dopa", "doparu_notice"),
        ("teen_sero", "seroru_notice"),
        ("child_dopa", "game_invite"),
        ("teen_dopa", "game_declined"),
        ("final_sero", "seroru_action"),
        ("final_dopa", "doparu_action"),
        ("teen_neutral", "reishou"),
        ("child_sero", "pet"),
        ("final_neutral", "window_ride"),
        ("baby", "evolved"),
        ("egg", "pet"),
        ("child_neutral", "working"),
    ]
    out = ["# 学習データの見本", "", "`python3 ai-training/build_dataset.py` が dataset.jsonl から自動で抜き出しています。", ""]
    for i, (fid, sc) in enumerate(wanted, 1):
        r = next((x for x in records if x["form_id"] == fid and x["scene"] == sc), None)
        if r is None:
            continue
        user = r["messages"][1]["content"].replace("\n", " / ")
        out.append(f"{i}. **{FORMS[fid][0]}・{SCENES[sc][0]}**")
        out.append(f"   - 状況: {user}")
        out.append(f"   - セリフ: {r['messages'][2]['content']}")
    out.append("")
    OUT_SAMPLES.write_text("\n".join(out), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
