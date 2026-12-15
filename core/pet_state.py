"""Pet growth, evolution, dialogue, and JSON persistence."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import date, datetime
import json
from pathlib import Path
import random
from typing import Any

from core.monitor import (
    ActivityType,
    DEFAULT_DOPA_KEYWORDS,
    DEFAULT_DOPA_PROCESSES,
    DEFAULT_SERO_KEYWORDS,
    DEFAULT_SERO_PROCESSES,
)

SAVE_PATH = Path(__file__).resolve().parent.parent / "save_data.json"


@dataclass(frozen=True)
class FormInfo:
    form_id: str
    name: str
    title: str
    stage: int  # 0..4
    alignment: str  # "neutral" | "sero" | "dopa"
    accent_color: str
    bg_color: str
    description: str


FORMS: dict[str, FormInfo] = {
    "egg": FormInfo(
        form_id="egg",
        name="なぞのタマゴ",
        title="Stage 0 / 孵化待ち",
        stage=0,
        alignment="neutral",
        accent_color="#F59E0B",
        bg_color="#FFFBEB",
        description="PCの使い方に反応してピクピク動いているタマゴ。",
    ),
    "baby": FormInfo(
        form_id="baby",
        name="ベイビーガキ",
        title="Stage 1 / 幼年期",
        stage=1,
        alignment="neutral",
        accent_color="#38BDF8",
        bg_color="#F0F9FF",
        description="生まれたばかり。これからのPC生活で性格が決まる。",
    ),
    "child_sero": FormInfo(
        form_id="child_sero",
        name="プチ・セロガキ",
        title="Stage 2 / セロトニン芽生え",
        stage=2,
        alignment="sero",
        accent_color="#10B981",
        bg_color="#ECFDF5",
        description="頭に小さな若葉が生えた。落ち着いて調べものが好き。",
    ),
    "child_neutral": FormInfo(
        form_id="child_neutral",
        name="ふつうガキ",
        title="Stage 2 / 成長期",
        stage=2,
        alignment="neutral",
        accent_color="#F59E0B",
        bg_color="#FFFBEB",
        description="まだどっちにも転びそう。油断するとすぐ動画を見始める。",
    ),
    "child_dopa": FormInfo(
        form_id="child_dopa",
        name="プチ・ドパガキ",
        title="Stage 2 / ドーパミン覚醒",
        stage=2,
        alignment="dopa",
        accent_color="#EC4899",
        bg_color="#FDF2F8",
        description="目がちょっとギラついてきた。ショート動画を欲している。",
    ),
    "teen_sero": FormInfo(
        form_id="teen_sero",
        name="セロガキ",
        title="Stage 3 / 穏やか集中体",
        stage=3,
        alignment="sero",
        accent_color="#059669",
        bg_color="#ECFDF5",
        description="エディターと検索で育った健全なガキ。心が穏やか。",
    ),
    "teen_neutral": FormInfo(
        form_id="teen_neutral",
        name="バランスガキ",
        title="Stage 3 / ほどほど体",
        stage=3,
        alignment="neutral",
        accent_color="#6366F1",
        bg_color="#EEF2FF",
        description="作業も息抜きもほどほどにこなす器用なガキ。",
    ),
    "teen_dopa": FormInfo(
        form_id="teen_dopa",
        name="ドパガキ",
        title="Stage 3 / 脳汁ドバドバ体",
        stage=3,
        alignment="dopa",
        accent_color="#D946EF",
        bg_color="#FAF5FF",
        description="ヘッドホン装備＆目がぐるぐる。強い刺激がないと耐えられない！",
    ),
    "final_sero": FormInfo(
        form_id="final_sero",
        name="悟りセロガキ",
        title="Stage 4 / セロトニン仙人",
        stage=4,
        alignment="sero",
        accent_color="#0D9488",
        bg_color="#F0FDFA",
        description="後光が差す究極のセロガキ。深い集中と平安の境地に達した。",
    ),
    "final_neutral": FormInfo(
        form_id="final_neutral",
        name="調和のガキ",
        title="Stage 4 / ワークライフ達人",
        stage=4,
        alignment="neutral",
        accent_color="#4F46E5",
        bg_color="#EEF2FF",
        description="労働と娯楽の黄金比を体得したバランスの化身。",
    ),
    "final_dopa": FormInfo(
        form_id="final_dopa",
        name="限界ドパガキ",
        title="Stage 4 / 超覚醒ゲーミング体",
        stage=4,
        alignment="dopa",
        accent_color="#FF1E8E",
        bg_color="#1A0B2E",
        description="全身からネオン雷がほとばしる究極のドパガキ。2倍速でも遅い！",
    ),
}

# Evolution XP thresholds (in active seconds)
STAGE_THRESHOLDS: list[tuple[int, float]] = [
    (0, 0.0),
    (1, 30.0),      # 30 sec -> Baby
    (2, 180.0),     # 3 min  -> Child
    (3, 900.0),     # 15 min -> Teen (セロガキ / ドパガキ)
    (4, 3600.0),    # 60 min -> Final (悟りセロガキ / 限界ドパガキ)
]

DIALOGUES: dict[str, dict[str, list[str]]] = {
    "egg": {
        "sero": ["……ぽかぽかする（セロの気配）", "カタカタ…静かで落ち着くね"],
        "dopa": ["ビクッ！？ なんか激しい音がする！", "ゴロゴロ…刺激が強すぎる！"],
        "neutral": ["……（もうすぐ生まれそう）", "ピクッ…パソコンの音きこえるよ"],
        "idle": ["zzz…（あたたかい）"],
        "pet": ["コロコロッ♪（嬉しそう）"],
    },
    "baby": {
        "sero": ["わぁ、カタカタお仕事かっこいい！", "しらべもの、たのしいね！"],
        "dopa": ["うわぁ！キラキラしてる！！もっと見たい！", "ゲーム！？すごーい！！"],
        "neutral": ["きょろきょろ…いま何してるの？", "おなかすいたな〜"],
        "idle": ["すやぁ…（おひるね中）"],
        "pet": ["えへへ♪ もっとなでて！"],
    },
    "sero": {
        "sero": [
            "いい集中だね。深呼吸していこう。",
            "コードも調べものも、一歩ずつが大事だよ。",
            "セロトニンがじんわり満ちてくる〜♪",
            "朝日を浴びたみたいに頭がスッキリしてる！",
            "その調子！コツコツが一番つよいんだよね。",
        ],
        "dopa": [
            "おっと、少し刺激が強い画面かも？ほどほどにね。",
            "うっ…頭がチカチカする…息抜きはタイマーかけよう？",
            "ちょっとだけなら大丈夫、終わったら戻ろうね。",
        ],
        "neutral": [
            "お水飲んだ？たまには肩を回そうね。",
            "穏やかな時間だね〜。",
            "今日もいい一日にしよう。",
        ],
        "idle": ["休憩も大事だよね。目を休めておいで〜。"],
        "pet": ["ふふ、ありがとう。心がぽかぽかするよ。", "なでなで最高〜♪ セロトニンUP！"],
    },
    "dopa": {
        "dopa": [
            "うおおお！！脳汁ドバドバ！！最高！！",
            "2倍速でいこうぜ！！次！次の動画！！",
            "あと1試合だけ！マジであと1回だけ！！",
            "ギャハハ！止まんねぇ！！もっと刺激くれ！！",
            "通知！サムネ！ショート！全部くれ！！",
        ],
        "sero": [
            "うげぇ…文字ばっかじゃん…動画見ようぜ〜",
            "まじめ作業ダルいよぉ…ちょっとだけYouTube開こ？",
            "ぐぬぬ…このままじゃセロガキに戻っちまう…！",
        ],
        "neutral": [
            "ヒマ！！なんかないの！？ゲーム起動しよ！！",
            "ソワソワ…ソワソワ…スマホ触りたい…",
        ],
        "idle": ["おい！！放置すんな！！退屈で死ぬ！！"],
        "pet": ["うおっ！？くすぐってぇな！！もっといけ！！", "ナデナデRTA走れ！！"],
    },
    "neutral": {
        "sero": ["おっ、ちゃんと作業してる！えらいね！", "このままセロガキ目指す？"],
        "dopa": ["おっ、楽しそうなことしてるね！やりすぎ注意だよ？", "ドパの気配がするぞ〜"],
        "neutral": ["のんびりやってこー。", "次は作業する？それとも遊ぶ？"],
        "idle": ["おやすみ中〜。"],
        "pet": ["わーい！ありがと！", "えへへ、うれしいな。"],
    },
}


@dataclass
class PetState:
    sero_points: float = 0.0
    dopa_points: float = 0.0
    balance: float = 0.0  # -100 (full dopa) to +100 (full sero)
    total_xp: float = 0.0
    today_date: str = field(default_factory=lambda: date.today().isoformat())
    today_sero_sec: float = 0.0
    today_dopa_sec: float = 0.0
    today_neutral_sec: float = 0.0
    dopa_processes: list[str] = field(default_factory=lambda: list(DEFAULT_DOPA_PROCESSES))
    dopa_keywords: list[str] = field(default_factory=lambda: list(DEFAULT_DOPA_KEYWORDS))
    sero_processes: list[str] = field(default_factory=lambda: list(DEFAULT_SERO_PROCESSES))
    sero_keywords: list[str] = field(default_factory=lambda: list(DEFAULT_SERO_KEYWORDS))
    recent_log: list[dict[str, str]] = field(default_factory=list)
    widget_x: int | None = None
    dock_mode: str = "above"  # "above" (sitting on taskbar) | "inside" (in taskbar)
    frenemy_enabled: bool = True
    frenemy_count: int = 0
    app_usage_sec: dict[str, float] = field(default_factory=dict)
    persona_title: str = ""
    hobbies: list[str] = field(default_factory=list)
    frenemy_line: str = ""
    unlocked_forms: list[str] = field(default_factory=lambda: ["egg"])

    def ensure_today(self) -> None:
        today = date.today().isoformat()
        if self.today_date != today:
            self.today_date = today
            self.today_sero_sec = 0.0
            self.today_dopa_sec = 0.0
            self.today_neutral_sec = 0.0

    def get_stage(self) -> int:
        stage = 0
        for st, threshold in STAGE_THRESHOLDS:
            if self.total_xp >= threshold:
                stage = st
        return stage

    def get_next_stage_progress(self) -> tuple[float, str]:
        """Return (0..1 progress, label text) to next evolution stage."""
        stage = self.get_stage()
        if stage >= 4:
            return 1.0, "MAX（最終形態）"
        curr_th = STAGE_THRESHOLDS[stage][1]
        next_th = STAGE_THRESHOLDS[stage + 1][1]
        ratio = max(0.0, min(1.0, (self.total_xp - curr_th) / max(1.0, next_th - curr_th)))
        rem_sec = max(0, int(next_th - self.total_xp))
        if rem_sec >= 60:
            rem_text = f"次の進化まで 約{rem_sec // 60}分{rem_sec % 60:02d}秒"
        else:
            rem_text = f"次の進化まで {rem_sec}秒"
        return ratio, rem_text

    def get_form(self) -> FormInfo:
        stage = self.get_stage()
        if stage == 0:
            return FORMS["egg"]
        if stage == 1:
            return FORMS["baby"]
        if stage == 2:
            if self.balance >= 15.0:
                return FORMS["child_sero"]
            if self.balance <= -15.0:
                return FORMS["child_dopa"]
            return FORMS["child_neutral"]
        if stage == 3:
            if self.balance >= 25.0:
                return FORMS["teen_sero"]
            if self.balance <= -25.0:
                return FORMS["teen_dopa"]
            return FORMS["teen_neutral"]
        # stage == 4
        if self.balance >= 35.0:
            return FORMS["final_sero"]
        if self.balance <= -35.0:
            return FORMS["final_dopa"]
        return FORMS["final_neutral"]

    def apply_activity(
        self,
        activity: ActivityType,
        dt_seconds: float,
        process_name: str = "",
        reason: str = "",
    ) -> tuple[FormInfo, bool]:
        """Update state based on activity over dt_seconds. Returns (new_form, evolved)."""
        self.ensure_today()
        prev_form_id = self.get_form().form_id

        if activity == "sero":
            self.sero_points += dt_seconds
            self.total_xp += dt_seconds
            self.today_sero_sec += dt_seconds
            # Serotonin rises steadily
            self.balance = min(100.0, self.balance + dt_seconds * 0.45)
        elif activity == "dopa":
            self.dopa_points += dt_seconds
            self.total_xp += dt_seconds
            self.today_dopa_sec += dt_seconds
            # Dopamine spikes faster (addictive!)
            self.balance = max(-100.0, self.balance - dt_seconds * 0.65)
        elif activity == "neutral":
            self.total_xp += dt_seconds * 0.35
            self.today_neutral_sec += dt_seconds
            # Gently drift slightly toward 0 when neutral
            if abs(self.balance) > 1.0:
                drift = dt_seconds * 0.03
                self.balance = self.balance - drift if self.balance > 0 else self.balance + drift
        # idle does not change xp or balance

        if activity in ("sero", "dopa") and process_name:
            # Record privacy-safe app/service label for Adaption profiling
            label = self._extract_safe_app_label(process_name, reason)
            if label:
                self.app_usage_sec[label] = round(self.app_usage_sec.get(label, 0.0) + dt_seconds, 1)
                if len(self.app_usage_sec) > 40:
                    top_items = sorted(self.app_usage_sec.items(), key=lambda kv: kv[1], reverse=True)[:40]
                    self.app_usage_sec = dict(top_items)

            now_str = datetime.now().strftime("%H:%M:%S")
            if not self.recent_log or (
                self.recent_log[0].get("proc") != process_name
                or self.recent_log[0].get("act") != activity
            ):
                self.recent_log.insert(
                    0,
                    {
                        "time": now_str,
                        "act": activity,
                        "proc": process_name,
                        "reason": reason,
                    },
                )
                self.recent_log = self.recent_log[:25]

        new_form = self.get_form()
        if new_form.form_id not in self.unlocked_forms:
            self.unlocked_forms.append(new_form.form_id)
        return new_form, (new_form.form_id != prev_form_id)

    def pick_dialogue(self, activity: ActivityType | str) -> str:
        form = self.get_form()
        if form.form_id in ("egg", "baby"):
            bucket = DIALOGUES[form.form_id]
        else:
            bucket = DIALOGUES.get(form.alignment, DIALOGUES["neutral"])
        lines = bucket.get(activity) or bucket.get("neutral") or ["……"]
        return random.choice(lines)

    @staticmethod
    def _extract_safe_app_label(process_name: str, reason: str) -> str:
        """Convert process/reason to a privacy-safe label (never includes raw window titles)."""
        proc = process_name.strip()
        if "(" in reason and ")" in reason and proc.lower() in (
            "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"
        ):
            inner = reason.split("(", 1)[1].rsplit(")", 1)[0].strip()
            if inner:
                return inner[:32]
        return proc[:40]

    def get_top_apps(self, limit: int = 6) -> list[tuple[str, int]]:
        items = sorted(self.app_usage_sec.items(), key=lambda kv: kv[1], reverse=True)[:limit]
        return [(name, int(sec)) for name, sec in items]

    def reset_growth(self) -> None:
        self.sero_points = 0.0
        self.dopa_points = 0.0
        self.balance = 0.0
        self.total_xp = 0.0
        self.today_sero_sec = 0.0
        self.today_dopa_sec = 0.0
        self.today_neutral_sec = 0.0
        self.recent_log = []
        self.app_usage_sec = {}
        self.persona_title = ""
        self.hobbies = []
        self.frenemy_line = ""
        self.unlocked_forms = ["egg"]

    def set_form_debug(self, form_id: str) -> FormInfo:
        """Directly jump to any form for debug/preview purposes."""
        form = FORMS.get(form_id, FORMS["egg"])
        xp_map = {0: 0.0, 1: 45.0, 2: 240.0, 3: 1000.0, 4: 4000.0}
        self.total_xp = xp_map.get(form.stage, 0.0)
        if form.alignment == "sero":
            self.balance = 60.0 if form.stage >= 4 else (40.0 if form.stage == 3 else 25.0)
        elif form.alignment == "dopa":
            self.balance = -60.0 if form.stage >= 4 else (-40.0 if form.stage == 3 else -25.0)
        else:
            self.balance = 0.0
        res = self.get_form()
        if res.form_id not in self.unlocked_forms:
            self.unlocked_forms.append(res.form_id)
        return res

    def to_dict(self) -> dict[str, Any]:
        return {
            "sero_points": round(self.sero_points, 2),
            "dopa_points": round(self.dopa_points, 2),
            "balance": round(self.balance, 2),
            "total_xp": round(self.total_xp, 2),
            "today_date": self.today_date,
            "today_sero_sec": round(self.today_sero_sec, 2),
            "today_dopa_sec": round(self.today_dopa_sec, 2),
            "today_neutral_sec": round(self.today_neutral_sec, 2),
            "dopa_processes": self.dopa_processes,
            "dopa_keywords": self.dopa_keywords,
            "sero_processes": self.sero_processes,
            "sero_keywords": self.sero_keywords,
            "recent_log": self.recent_log,
            "widget_x": self.widget_x,
            "dock_mode": self.dock_mode,
            "frenemy_enabled": self.frenemy_enabled,
            "frenemy_count": self.frenemy_count,
            "app_usage_sec": self.app_usage_sec,
            "persona_title": self.persona_title,
            "hobbies": self.hobbies,
            "frenemy_line": self.frenemy_line,
            "unlocked_forms": self.unlocked_forms,
        }

    def save(self, path: Path = SAVE_PATH) -> None:
        try:
            tmp = path.with_suffix(".json.tmp")
            tmp.write_text(
                json.dumps(self.to_dict(), ensure_ascii=False, indent=2),
                encoding="utf-8",
            )
            tmp.replace(path)
        except OSError:
            pass

    @classmethod
    def load(cls, path: Path = SAVE_PATH) -> PetState:
        if not path.exists():
            return cls()
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(data, dict):
                return cls()
            dock = str(data.get("dock_mode", "above"))
            if dock not in ("above", "inside"):
                dock = "above"
            raw_wx = data.get("widget_x")
            widget_x = int(raw_wx) if isinstance(raw_wx, (int, float)) else None
            state = cls(
                sero_points=max(0.0, float(data.get("sero_points", 0.0))),
                dopa_points=max(0.0, float(data.get("dopa_points", 0.0))),
                balance=max(-100.0, min(100.0, float(data.get("balance", 0.0)))),
                total_xp=max(0.0, float(data.get("total_xp", 0.0))),
                today_date=str(data.get("today_date", date.today().isoformat())),
                today_sero_sec=max(0.0, float(data.get("today_sero_sec", 0.0))),
                today_dopa_sec=max(0.0, float(data.get("today_dopa_sec", 0.0))),
                today_neutral_sec=max(0.0, float(data.get("today_neutral_sec", 0.0))),
                dopa_processes=[str(x) for x in data.get("dopa_processes", DEFAULT_DOPA_PROCESSES)],
                dopa_keywords=[str(x) for x in data.get("dopa_keywords", DEFAULT_DOPA_KEYWORDS)],
                sero_processes=[str(x) for x in data.get("sero_processes", DEFAULT_SERO_PROCESSES)],
                sero_keywords=[str(x) for x in data.get("sero_keywords", DEFAULT_SERO_KEYWORDS)],
                recent_log=list(data.get("recent_log", []))[:25],
                widget_x=widget_x,
                dock_mode=dock,
                frenemy_enabled=bool(data.get("frenemy_enabled", True)),
                frenemy_count=max(0, int(data.get("frenemy_count", 0))),
                app_usage_sec={
                    str(k)[:40]: max(0.0, float(v))
                    for k, v in (data.get("app_usage_sec") or {}).items()
                } if isinstance(data.get("app_usage_sec"), dict) else {},
                persona_title=str(data.get("persona_title", ""))[:40],
                hobbies=[str(x)[:18] for x in (data.get("hobbies") or [])][:4]
                if isinstance(data.get("hobbies"), list) else [],
                frenemy_line=str(data.get("frenemy_line", ""))[:100],
                unlocked_forms=[str(x) for x in (data.get("unlocked_forms") or ["egg"]) if str(x) in FORMS],
            )
            state.ensure_today()
            curr_id = state.get_form().form_id
            if curr_id not in state.unlocked_forms:
                state.unlocked_forms.append(curr_id)
            return state
        except Exception:
            return cls()
