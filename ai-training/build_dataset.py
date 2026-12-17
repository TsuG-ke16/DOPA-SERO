"""DOPA-SERO のセリフ学習データ（Adaption 用 jsonl）を作るスクリプト。

使い方:  python3 ai-training/build_dataset.py
入力:    ai-training/lines/<state_id>.json（人が書いたセリフ。決まりは SPEC.md）
出力:    ai-training/dataset.jsonl（1行 = 1件の会話。Adaption では chat 列 = messages を指定）
         ai-training/samples.md（見本の抜き出し）

しくみ:
  キャラはこども1人で、ドパの数値によって見た目が5段階に変わる。
  1本のセリフに「いまの状況」（見た目・ドパの数値・アプリ名・時間帯など）を何通りか組み合わせて、
  user（状況）→ assistant（セリフ）の会話を作る。同じ状況の書き方をアプリ本体でも使えば、
  学習したモデルに同じ形で聞ける。乱数の種を固定しているので、何度動かしても同じ結果になる。
"""

from __future__ import annotations

import difflib
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LINES_DIR = HERE / "lines"
OUT_DATASET = HERE / "dataset.jsonl"
OUT_SAMPLES = HERE / "samples.md"

SEED = 20261217  # 乱数の種（変えると組み合わせが変わる）
CONTEXTS_PER_LINE = 3  # 1本のセリフに何通りの状況をつけるか（見た目が5つに減ったので、1,000件をこえるよう3通り）
MAX_CHARS = 40  # セリフの最大文字数
PLACEHOLDER_LEN = 8  # {app}/{game}/{item} を何文字として数えるか（SPEC と同じ）

# 全件で共通のシステムプロンプト。アプリ本体からモデルに聞くときも、この文をそのまま使う。
SYSTEM_PROMPT = (
    "あなたはパソコンの中に住むこどものキャラです。ドパの数値によって見た目と口調が5段階に変わります。"
    "与えられた見た目と場面に合わせて、その見た目の口調で、40文字以内の日本語のセリフを1つだけ返してください。"
    "ユーザーの入力やファイルの中身は知りません。"
)

# 見た目（5段階）。名前と、ドパの数値（0〜100）の範囲。ドパ側から順に並べる
#   数値の範囲は学習用の目安。アプリ本体のしきい値に合わせて変えてよい（変えたらデータを作り直す）
STATES = {
    "dopa_max": ("ドパ暴走", (90, 100)),
    "dopa": ("ドパ寄り", (65, 89)),
    "neutral": ("まんなか", (36, 64)),
    "sero": ("セロ寄り", (11, 35)),
    "sero_max": ("セロ極み", (0, 10)),
}
ORDER = list(STATES)  # ドパ側 → セロ側

# 場面の説明（user メッセージに入る）と、状況に何を付けるか
#   app: None=付けない / "work"=作業系 / "play"=娯楽系 / "any"=どちらか
SCENES = {
    "launch": ("アプリを起動した・あいさつ", None),
    "working": ("ユーザーが作業・調べもの中", "work"),
    "playing": ("ユーザーが動画・ゲーム・SNS中", "play"),
    "away": ("ユーザーが離席・放置中", None),
    "pet": ("クリックしてなでられた", None),
    "app_switched": ("ユーザーが別のアプリに切り替えた", "any"),
    "window_ride": ("ウィンドウのタイトルバーに乗った", None),
    "sleep": ("おやすみモードにされた", None),
    "reishou": ("冷笑（ジト目でゆるく茶化す）", "play"),
    "look_to_dopa": ("ドパ側に動いて、この見た目に変わった", None),
    "look_to_sero": ("セロ側に動いて、この見た目に変わった", None),
    "explore_dopa_go": ("ドパポイントで探検に出かける", None),
    "explore_sero_go": ("セロポイントで探検に出かける", None),
    "explore_back": ("探検から帰ってきた", None),
    "explore_rare": ("探検でめずらしいものを見つけた", None),
    "dressup": ("きせかえアイテムを着せてもらった", None),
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
WORK_APPS = ["VS Code", "Word", "Excel", "Notion", "Google検索", "PowerPoint", "IntelliJ", "Cursor", "Obsidian", "PDF"]
# 「調べもの」「おべんきょう」「静か」の話をしているセリフには、こちらだけを付ける
STUDY_APPS = ["Google検索", "PDF", "Notion", "Word"]
VIDEO_APPS = ["YouTube", "TikTok", "ニコニコ", "Twitch", "Netflix"]
GAME_APPS = ["Valorant", "Minecraft", "Apex", "Steam", "原神"]
SNS_APPS = ["X", "Instagram", "Discord"]
PLAY_APPS = VIDEO_APPS + GAME_APPS + SNS_APPS
GAMES = ["Minecraft", "Valorant", "Apex", "スプラ", "原神", "テトリス", "マイクラ", "Terraria"]
TIMES = ["朝", "昼", "夕方", "夜", "深夜"]

# きせかえアイテム（ぜんぶ作り物）。アプリの desktop-tauri/src-tauri/src/explore.rs の ITEMS と同じ名前。
#   ドパ探検とセロ探検で拾えるものが分かれる。
#   めずらしいもの（RARE_*）は、ドパ暴走のドパ探検・セロ極みのセロ探検でだけ拾える
#   頭と顔の2か所に付ける。名前は8文字以内（SPEC の数え方と合わせる）
#   explore.rs の名前を変えたら、ここも同じに直して作り直す
DOPA_ITEMS = ["キャップ", "ねこみみ", "サングラス", "ハート"]
SERO_ITEMS = ["ニット", "リボン", "めがね", "ばんそうこう"]
RARE_DOPA_ITEMS = ["おうかん", "ほっぺ星"]
RARE_SERO_ITEMS = ["ふたば", "マスク"]
ALL_ITEMS = DOPA_ITEMS + SERO_ITEMS + RARE_DOPA_ITEMS + RARE_SERO_ITEMS

# 場面ごとの本数（SPEC.md の表と同じ）
COMMON_COUNTS = {"launch": 4, "working": 8, "playing": 8, "away": 4, "pet": 6, "app_switched": 5,
                 "window_ride": 4, "sleep": 3, "reishou": 5,
                 "explore_dopa_go": 3, "explore_sero_go": 3, "explore_back": 6, "dressup": 3}
DOPA_COUNTS = {"doparu_notice": 6, "doparu_action": 4, "doparu_satisfied": 3,
               "game_invite": 5, "game_declined": 4, "game_accepted": 3}
SERO_COUNTS = {"seroru_notice": 6, "seroru_action": 4, "seroru_calmed": 3}
DOPA_SIDE = ("dopa_max", "dopa", "neutral")  # ドパる・ゲームのお誘いを持つ
SERO_SIDE = ("sero_max", "sero", "neutral")  # セロるを持つ


def expected_counts(state_id: str) -> dict[str, int]:
    """その見た目が書くべき場面と本数"""
    counts = dict(COMMON_COUNTS)
    if state_id == "dopa_max":
        counts.update({"look_to_dopa": 6, "explore_rare": 3})
    elif state_id == "sero_max":
        counts.update({"look_to_sero": 6, "explore_rare": 3})
    else:
        counts.update({"look_to_dopa": 4, "look_to_sero": 4})
    if state_id in DOPA_SIDE:
        counts.update(DOPA_COUNTS)
    if state_id in SERO_SIDE:
        counts.update(SERO_COUNTS)
    return counts


# 書いてはいけない言葉（SPEC.md と同じ）
BANNED = ["薬", "クスリ", "キメる", "禁断", "中毒", "依存", "ハイになる", "死ね", "殺", "http", "www.", "URL", "進化", "最終形態"]
# 探検の場面で使わない言葉（ユーザーのPCの中を探したように読めるもの）
EXPLORE_BANNED = ["フォルダ", "ファイル", "デスクトップ", "パソコンの中", "PCの中", "ゴミ箱", "ダウンロード", "ドキュメント"]
# 探検の行き先を見分ける言葉（ドパ探検＝にぎやか、セロ探検＝静か）
DOPA_PLACE_WORDS = ["ネオンの街", "ネオン街", "ネオンのまち", "ゲームセンター", "ゲーセン", "にぎやか", "街", "のまち"]
SERO_PLACE_WORDS = ["森", "もり", "原っぱ", "はらっぱ"]
# 置き換え記号を使ってよい場面
APP_OK = {"working", "playing", "app_switched", "reishou", "doparu_notice", "seroru_notice"}
GAME_OK = {"game_invite", "game_accepted"}
ITEM_SCENES = {"explore_back", "explore_rare", "dressup"}  # {item} を必ず使う場面


def char_len(text: str) -> int:
    """置き換え記号を8文字として数えた長さ"""
    t = text
    for ph in ("{app}", "{game}", "{item}"):
        t = t.replace(ph, "あ" * PLACEHOLDER_LEN)
    return len(t)


def check_line(state_id: str, scene: str, line: str) -> list[str]:
    """1本のセリフが決まりを守っているか調べ、問題の説明を返す（空なら合格）"""
    errs = []
    where = f"{state_id}/{scene}: {line}"
    if char_len(line) > MAX_CHARS:
        errs.append(f"長すぎ（{char_len(line)}文字） {where}")
    for w in BANNED:
        if w in line:
            errs.append(f"使わない言葉「{w}」 {where}")
    if scene.startswith("explore_"):
        for w in EXPLORE_BANNED:
            if w in line:
                errs.append(f"探検で使わない言葉「{w}」 {where}")
    if "{app}" in line and scene not in APP_OK:
        errs.append(f"この場面では {{app}} を使えない {where}")
    if "{game}" in line and scene not in GAME_OK:
        errs.append(f"この場面では {{game}} を使えない {where}")
    if "{item}" in line and scene not in ITEM_SCENES:
        errs.append(f"この場面では {{item}} を使えない {where}")
    if scene in ITEM_SCENES and "{item}" not in line:
        errs.append(f"この場面では {{item}} が必要 {where}")
    leftover = line.replace("{app}", "").replace("{game}", "").replace("{item}", "")
    if "{" in leftover or "}" in leftover:
        errs.append(f"知らない置き換え記号 {where}")
    if scene == "reishou" and not line.startswith("😏 "):
        errs.append(f"冷笑は「😏 」で始める {where}")
    if scene != "reishou" and "😏" in line:
        errs.append(f"😏 は冷笑だけ {where}")
    if any(is_emoji(c) and c != "😏" for c in line):
        errs.append(f"😏 以外の絵文字 {where}")
    if scene in ("explore_dopa_go", "explore_rare") and state_id != "sero_max" and has_any(line, SERO_PLACE_WORDS):
        errs.append(f"ドパ探検なのに静かな場所の言葉 {where}")
    if (scene == "explore_sero_go" or (scene == "explore_rare" and state_id == "sero_max")) and has_any(line, DOPA_PLACE_WORDS):
        errs.append(f"セロ探検なのににぎやかな場所の言葉 {where}")
    if scene == "doparu_notice" and "ドパ" not in line:
        errs.append(f"ドパる予告に「ドパ」がない {where}")
    if scene == "seroru_notice" and "セロ" not in line:
        errs.append(f"セロる予告に「セロ」がない {where}")
    return errs


def has_any(line: str, words: list[str]) -> bool:
    return any(w in line for w in words)


def is_emoji(c: str) -> bool:
    """絵文字か（♪ は記号としてOK）"""
    o = ord(c)
    if c == "♪":
        return False
    return 0x1F300 <= o <= 0x1FAFF or 0x2600 <= o <= 0x27BF or 0x2B00 <= o <= 0x2BFF


def normalize(line: str) -> str:
    """似ているかを比べるために、カタカナをひらがなにし、記号と置き換え記号を消す"""
    t = "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in line)
    for ph in ("{app}", "{game}", "{item}", "😏"):
        t = t.replace(ph, "")
    t = t.replace("ぅ", "う").replace("ぁ", "あ").replace("ぇ", "え").replace("ぉ", "お")
    return "".join(c for c in t if c not in "！？!?…〜。、ー・「」 　")


def app_kind_for(scene: str, line: str) -> str | None:
    """場面の決まりに、セリフの中身を足して、付けるアプリの種類を決める"""
    kind = SCENES[scene][1]
    if kind in ("play", "any"):
        # 動画の話をしているセリフには動画サイトだけ、ゲームの話にはゲームだけを付ける
        if has_any(line, ["動画", "どうが", "見終え", "一本", "1本", "倍速", "みる", "見る", "みてた", "見た",
                          "見ちゃ", "みちゃ", "みたい", "見たい", "みすぎ", "見すぎ", "つぎのも"]):
            return "video"
        if has_any(line, ["ゲーム", "試合", "ランク"]):
            return "game"
    if kind == "any":
        if has_any(line, ["作業", "しごと", "調べもの", "しらべもの", "べんきょう", "段取り"]):
            return "work"
    if kind is None and "{app}" in line:
        return "any"
    if kind == "work" and has_any(line, ["調べもの", "しらべもの", "べんきょう", "勉強", "静か", "しずか", "おちつく", "落ち着く"]):
        return "study"
    return kind


LONG_WORDS = ["長", "ずっと", "ずーっと", "続", "まだ", "区切", "おわら", "おしまい", "終わり", "こんな時間",
              "限界", "うずうず", "耐え", "震え", "しおしお", "休", "やすむ", "やすも", "つかれ", "疲れ", "目を"]


def durations_for(state_id: str, scene: str, line: str) -> list[int]:
    """「続けている時間」の候補。長さを言っているセリフや予告・冷笑には長めだけを使う"""
    if scene in ("doparu_notice", "seroru_notice", "reishou") or has_any(line, LONG_WORDS):
        return [45, 60, 75, 90, 120]
    # ドパ側が作業を、セロ側が動画やゲームを見ているときは、もともと退屈・そわそわしている
    if (state_id in ("dopa_max", "dopa") and scene == "working") or (state_id in ("sero_max", "sero") and scene == "playing"):
        return [20, 30, 45, 60, 90]
    return [5, 10, 15, 20, 30, 45, 60, 90]


def pick_app(kind: str | None, rng: random.Random) -> str | None:
    if kind == "video":
        return rng.choice(VIDEO_APPS)
    if kind == "game":
        return rng.choice(GAME_APPS)
    if kind == "work":
        return rng.choice(WORK_APPS)
    if kind == "study":
        return rng.choice(STUDY_APPS)
    if kind == "play":
        return rng.choice(PLAY_APPS)
    if kind == "any":
        return rng.choice(WORK_APPS + PLAY_APPS)
    return None


def times_for(scene: str, line: str) -> list[str]:
    """セリフに時間の言葉があれば、それに合う時間帯だけを返す（「おはよう」なのに深夜、を防ぐ）"""
    if "おはよ" in line or "朝" in line:
        return ["朝"]
    if has_any(line, ["昼", "ひるね", "ひだまり"]):
        return ["昼"]
    if "夜" in line or "こんばん" in line:
        return ["夜", "深夜"]
    if has_any(line, ["今日", "きょう", "本日", "幕開け", "おきた", "起きた"]):
        return ["朝", "昼", "夕方"]
    if scene == "launch":
        return ["朝", "昼", "夕方", "夜"]
    return TIMES


def previous_state(state_id: str, scene: str) -> str:
    """見た目が変わる場面で、ひとつ前の見た目。ドパ側に動いたなら、ひとつセロ側から来た"""
    i = ORDER.index(state_id)
    return ORDER[i + 1] if scene == "look_to_dopa" else ORDER[i - 1]


def trip_for(state_id: str, scene: str, line: str, rng: random.Random) -> str:
    """探検で使ったポイント（"ドパ" か "セロ"）。セリフに行き先が出ていればそれに合わせる"""
    if scene == "explore_rare":
        return "ドパ" if state_id == "dopa_max" else "セロ"
    if has_any(line, DOPA_PLACE_WORDS):
        return "ドパ"
    if has_any(line, SERO_PLACE_WORDS):
        return "セロ"
    return rng.choice(["ドパ", "セロ"])


def pick_item(state_id: str, scene: str, trip: str | None, rng: random.Random) -> str:
    """拾ったもの・着せたものの名前"""
    if scene == "explore_rare":
        return rng.choice(RARE_DOPA_ITEMS if trip == "ドパ" else RARE_SERO_ITEMS)
    if scene == "explore_back":
        return rng.choice(DOPA_ITEMS if trip == "ドパ" else SERO_ITEMS)
    return rng.choice(ALL_ITEMS)  # dressup: これまでに拾ったどれか


def make_user_message(state_id: str, scene: str, rng: random.Random, line: str) -> tuple[str, dict]:
    """状況の文（user メッセージ）と、セリフの置き換えに使う値を作る"""
    name, (lo, hi) = STATES[state_id]
    # 見た目が変わった直後は、いま越えたしきい値の近くの数値にする
    if scene == "look_to_dopa":
        dopa = rng.randint(lo, lo + 4)
    elif scene == "look_to_sero":
        dopa = rng.randint(hi - 4, hi)
    else:
        dopa = rng.randint(lo, hi)
    app = pick_app(app_kind_for(scene, line), rng)
    game = rng.choice(GAMES) if scene.startswith("game_") else None

    rows = [
        f"見た目: {name}（{state_id}）",
        f"ドパの数値: {dopa}",
        f"場面: {SCENES[scene][0]}",
    ]
    if scene in ("look_to_dopa", "look_to_sero"):
        rows.append(f"前の見た目: {STATES[previous_state(state_id, scene)][0]}")
    trip = None
    if scene == "explore_dopa_go":
        trip = "ドパ"
    elif scene == "explore_sero_go":
        trip = "セロ"
    elif scene in ("explore_back", "explore_rare"):
        trip = trip_for(state_id, scene, line, rng)
    if trip:
        rows.append(f"使ったポイント: {trip}")
    item = pick_item(state_id, scene, trip, rng) if scene in ITEM_SCENES else None
    if item:
        rows.append(f"{'着せたもの' if scene == 'dressup' else '拾ったもの'}: {item}")
    if app:
        rows.append(f"いまのアプリ: {app}")
        if scene in ("working", "playing", "doparu_notice", "seroru_notice", "reishou"):
            rows.append(f"続けている時間: {rng.choice(durations_for(state_id, scene, line))}分")
    if game:
        rows.append(f"登録ゲーム: {game}")
    rows.append(f"時間帯: {rng.choice(times_for(scene, line))}")
    return "\n".join(rows), {"app": app, "game": game, "item": item}


def main() -> int:
    rng = random.Random(SEED)
    files = sorted(LINES_DIR.glob("*.json"))
    errors: list[str] = []
    records = []
    unique_lines = 0
    all_lines: dict[str, str] = {}  # セリフ → 最初に出てきた見た目/場面（見た目をまたぐ重複を見る）
    skipped_dupes = 0
    seen_states: set[str] = set()
    norm_lines: list[tuple[str, str, str]] = []  # 似ているセリフを探すため

    for path in files:
        data = json.loads(path.read_text(encoding="utf-8"))
        state_id = data["state_id"]
        if state_id not in STATES:
            errors.append(f"知らない見た目 {state_id}（{path.name}）")
            continue
        seen_states.add(state_id)
        seen: set[str] = set()
        expected = expected_counts(state_id)
        for scene in expected.keys() | data["lines"].keys():
            got = len(data["lines"].get(scene, []))
            if scene not in expected:
                errors.append(f"{state_id} は場面 {scene} を持てない")
            elif got != expected[scene]:
                errors.append(f"本数ちがい {state_id}/{scene}: {got}本（決まりは{expected[scene]}本）")
            elif sum("{app}" in x for x in data["lines"][scene]) * 2 > got:
                errors.append(f"{{app}} が半分より多い {state_id}/{scene}")
        for scene, lines in data["lines"].items():
            if scene not in SCENES:
                errors.append(f"知らない場面 {state_id}/{scene}")
                continue
            if scene not in expected:
                continue  # 持てない場面（上でエラーにしてある）。状況が作れないので飛ばす
            for line in lines:
                errors += check_line(state_id, scene, line)
                if line in seen:
                    errors.append(f"同じセリフが2回 {state_id}/{scene}: {line}")
                seen.add(line)
                if line in all_lines and not all_lines[line].startswith(state_id + "/"):
                    errors.append(f"ほかの見た目と同じセリフ {state_id}/{scene} と {all_lines[line]}: {line}")
                all_lines.setdefault(line, f"{state_id}/{scene}")
                norm_lines.append((normalize(line), f"{state_id}/{scene}", line))
                unique_lines += 1
                # 同じセリフに、ちがう状況を CONTEXTS_PER_LINE 通りつける
                used_users: set[str] = set()
                for _ in range(CONTEXTS_PER_LINE):
                    for _try in range(10):
                        user, vals = make_user_message(state_id, scene, rng, line)
                        if user not in used_users:
                            break
                    if user in used_users:
                        # 状況のちがいが作れなかった。同じ件を2回入れない
                        skipped_dupes += 1
                        continue
                    used_users.add(user)
                    reply = line
                    for key in ("app", "game", "item"):
                        if vals[key]:
                            reply = reply.replace("{" + key + "}", vals[key])
                    if len(reply) > MAX_CHARS + 2:
                        errors.append(f"置き換えたら長すぎ（{len(reply)}文字） {state_id}/{scene}: {reply}")
                    records.append(
                        {
                            "messages": [
                                {"role": "system", "content": SYSTEM_PROMPT},
                                {"role": "user", "content": user},
                                {"role": "assistant", "content": reply},
                            ],
                            "state_id": state_id,
                            "scene": scene,
                        }
                    )

    # 見た目をまたいで、ほぼ同じセリフ（記号やカタカナのちがいだけ）を探す
    for i, (na, wa, la) in enumerate(norm_lines):
        for nb, wb, lb in norm_lines[i + 1:]:
            if wa.split("/")[0] != wb.split("/")[0] and difflib.SequenceMatcher(None, na, nb).ratio() >= 0.8:
                errors.append(f"ほかの見た目とほぼ同じ {wa}「{la}」と {wb}「{lb}」")

    for missing in sorted(set(STATES) - seen_states):
        errors.append(f"見た目 {missing} のファイルがない")

    if errors:
        print(f"問題が {len(errors)} 件あります。lines/ を直してください:")
        for e in errors:
            print("  -", e)
        return 1

    rng.shuffle(records)  # 見た目ごとに固まらないよう混ぜる
    with OUT_DATASET.open("w", encoding="utf-8") as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    write_samples(records)
    print(f"見た目 {len(files)} / セリフ {unique_lines} 本 / 学習データ {len(records)} 件 → {OUT_DATASET.name}"
          f"（状況が作れず省いた重複 {skipped_dupes} 件）")
    if len(records) < 1000:
        print("注意: Adaption の小さいモデル（Qwen3.5-0.8B / 4B など）は最低 1,000 件必要です")
    return 0


def write_samples(records: list[dict]) -> None:
    """見本として、見た目と場面がばらけるように 15 件を抜き出す"""
    wanted = [
        ("dopa_max", "look_to_dopa"),
        ("dopa_max", "explore_rare"),
        ("dopa_max", "doparu_notice"),
        ("dopa", "look_to_sero"),
        ("dopa", "game_invite"),
        ("dopa", "explore_sero_go"),
        ("neutral", "working"),
        ("neutral", "explore_back"),
        ("neutral", "reishou"),
        ("sero", "look_to_dopa"),
        ("sero", "seroru_notice"),
        ("sero", "dressup"),
        ("sero_max", "look_to_sero"),
        ("sero_max", "explore_back"),
        ("sero_max", "seroru_action"),
    ]
    out = ["# 学習データの見本", "", "`python3 ai-training/build_dataset.py` が dataset.jsonl から自動で抜き出しています。", ""]
    for i, (sid, sc) in enumerate(wanted, 1):
        r = next((x for x in records if x["state_id"] == sid and x["scene"] == sc), None)
        if r is None:
            continue
        user = r["messages"][1]["content"].replace("\n", " / ")
        out.append(f"{i}. **{STATES[sid][0]}・{SCENES[sc][0]}**")
        out.append(f"   - 状況: {user}")
        out.append(f"   - セリフ: {r['messages'][2]['content']}")
    out.append("")
    OUT_SAMPLES.write_text("\n".join(out), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
