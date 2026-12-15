"""Adaption Labs SDK client for dynamic character personality, hobbies, and contextual dialogue.

Uses the official `adaption` Python SDK (`client.responses.create`).
Configure via environment variables or `.env`:
  ADAPTION_API_KEY=your-api-key
  ADAPTION_MODEL=qwen3.5-397b   # or stack:<your-stack-slug>
"""

from __future__ import annotations

from dataclasses import dataclass, field
import json
import logging
import os
import queue
import random
import re
import threading
import time
from typing import Any, Callable

try:
    from adaption import Adaption
except Exception:  # pragma: no cover
    Adaption = None  # type: ignore[assignment]

logger = logging.getLogger("dopa_sero_gaki.adaption")

DEFAULT_MODEL = "gemma-4-26b-a4b-it"
CONTROL_CHARS_RE = re.compile(r"[\x00-\x1f\x7f]")
JSON_BLOCK_RE = re.compile(r"\{.*\}", re.DOTALL)

SYSTEM_INSTRUCTIONS = """あなたはWindowsタスクバーに常駐する育成キャラ「ドパガキ＆セロガキ」の頭脳です。
プレイヤーがPCで使っているアプリ・ゲーム履歴と現在の状態（セロ寄り=穏やか集中 / ドパ寄り=ハイテンション刺激中毒）に合わせて、
キャラクターの「二つ名」「趣味タグ」「今の状況に刺さる一言セリフ」「フレネミー発動時の煽り」を適応させてください。

必ず以下のJSONオブジェクトのみを出力してください（前後に余計な文章や説明を書かないこと）:
{
  "persona_title": "16文字以内のユニークな二つ名（例: 深夜のランク沼ドパガキ / 穏やかPythonセロガキ）",
  "hobbies": ["趣味タグ1", "趣味タグ2", "趣味タグ3"],
  "dialogue": "42文字以内でキャラになりきった日本語の一言セリフ（直前のアプリ切り替えや遊んでるゲームに触れる）",
  "frenemy_line": "36文字以内でフレネミー発動時の短い煽り・おせっかいメッセージ",
  "frenemy_cooldown_sec": 45
}
"""


@dataclass(frozen=True)
class AdaptionAdvice:
    """Normalized personality & dialogue adaptation returned from Adaption API."""

    persona_title: str = ""
    hobbies: list[str] = field(default_factory=list)
    dialogue: str = ""
    frenemy_line: str = ""
    frenemy_cooldown_sec: float | None = None
    source: str = "adaption_api"  # "adaption_api" | "local_fallback"


def _clean_text(raw: Any, max_len: int) -> str:
    text = CONTROL_CHARS_RE.sub(" ", str(raw or "")).strip()
    return text[:max_len]


def parse_adaption_json(raw_text: str) -> AdaptionAdvice | None:
    """Safely extract and validate AdaptionAdvice from model output text."""
    if not raw_text:
        return None
    match = JSON_BLOCK_RE.search(raw_text)
    if not match:
        return None
    try:
        data = json.loads(match.group(0))
    except json.JSONDecodeError:
        return None
    if not isinstance(data, dict):
        return None

    persona = _clean_text(data.get("persona_title"), 24)
    raw_hobbies = data.get("hobbies")
    hobbies: list[str] = []
    if isinstance(raw_hobbies, list):
        for item in raw_hobbies[:4]:
            tag = _clean_text(item, 14).lstrip("#")
            if tag:
                hobbies.append(tag)
    dialogue = _clean_text(data.get("dialogue"), 70)
    frenemy_line = _clean_text(data.get("frenemy_line"), 60)

    cd_raw = data.get("frenemy_cooldown_sec")
    cooldown: float | None = None
    if isinstance(cd_raw, (int, float)):
        cooldown = max(15.0, min(300.0, float(cd_raw)))

    if not (persona or hobbies or dialogue):
        return None

    return AdaptionAdvice(
        persona_title=persona,
        hobbies=hobbies,
        dialogue=dialogue,
        frenemy_line=frenemy_line,
        frenemy_cooldown_sec=cooldown,
        source="adaption_api",
    )


def derive_local_persona(top_apps: list[tuple[str, int]], alignment: str) -> AdaptionAdvice:
    """Lightweight offline fallback when ADAPTION_API_KEY is unset or unreachable."""
    joined = " ".join(name.lower() for name, _ in top_apps)
    hobbies: list[str] = []
    if any(k in joined for k in ("valorant", "apex", "overwatch", "cs2", "fortnite")):
        hobbies.append("FPS")
    if any(k in joined for k in ("minecraft", "terraria", "factorio", "palworld")):
        hobbies.append("クラフト")
    if any(k in joined for k in ("code.exe", "cursor", "antigravity", "pycharm", "github", "python")):
        hobbies.append("コーディング")
    if any(k in joined for k in ("youtube", "tiktok", "twitch", "niconico", "shorts")):
        hobbies.append("動画視聴")
    if any(k in joined for k in ("blender", "figma", "photoshop")):
        hobbies.append("クリエイティブ")
    if any(k in joined for k in ("google", "docs", "notion", "obsidian", "wikipedia")):
        hobbies.append("調べもの")

    if not hobbies:
        hobbies = ["PC観察"]

    primary = hobbies[0]
    if alignment == "dopa":
        title = f"{primary}沼ドパガキ"
        dialogue = f"{primary}の刺激たまんねぇ！！もっとやろうぜ！！"
    elif alignment == "sero":
        title = f"穏やか{primary}セロガキ"
        dialogue = f"{primary}いい感じだね。深呼吸して続けよう。"
    else:
        title = f"{primary}見習いガキ"
        dialogue = f"いまは{primary}が気になってるよ〜。"

    return AdaptionAdvice(
        persona_title=title,
        hobbies=hobbies[:3],
        dialogue=dialogue,
        frenemy_line="",
        source="local_fallback",
    )


def _extract_output_text(response: Any) -> str:
    """Extract assistant message text safely from an Adaption Responses API response."""
    text = getattr(response, "output_text", None)
    if isinstance(text, str) and text.strip():
        return text
    output = getattr(response, "output", None)
    if isinstance(output, list):
        msg_parts: list[str] = []
        fallback_parts: list[str] = []
        for item in output:
            item_type = getattr(item, "type", "")
            content = getattr(item, "content", None)
            if isinstance(content, list):
                for block in content:
                    t = getattr(block, "text", None)
                    btype = getattr(block, "type", "")
                    if isinstance(t, str) and t.strip():
                        if item_type == "message" or btype == "output_text":
                            msg_parts.append(t)
                        elif btype != "reasoning_text":
                            fallback_parts.append(t)
        if msg_parts:
            return "\n".join(msg_parts)
        if fallback_parts:
            return "\n".join(fallback_parts)
    return ""


class AdaptionClient:
    """Non-blocking Adaption Labs Responses API client with local fallback."""

    def __init__(
        self,
        *,
        api_key: str | None = None,
        model: str | None = None,
        timeout_sec: float = 25.0,
        min_call_interval_sec: float = 45.0,
        on_advice: Callable[[AdaptionAdvice], None] | None = None,
    ) -> None:
        self.api_key = (api_key if api_key is not None else os.environ.get("ADAPTION_API_KEY", "")).strip()
        self.model = (model if model is not None else os.environ.get("ADAPTION_MODEL", DEFAULT_MODEL)).strip() or DEFAULT_MODEL
        self.use_memory = os.environ.get("ADAPTION_AGENTIC_MEMORY", "true").lower() != "false"
        self.use_self_improvement = os.environ.get("ADAPTION_SELF_IMPROVEMENT", "true").lower() != "false"
        self.timeout_sec = timeout_sec
        self.min_call_interval_sec = min_call_interval_sec
        self.on_advice = on_advice

        self._client = None
        if self.api_key and Adaption is not None:
            try:
                self._client = Adaption(api_key=self.api_key)
            except Exception as exc:
                logger.warning("Failed to initialize Adaption SDK client: %s", exc)

        self._queue: queue.Queue[dict[str, Any]] = queue.Queue(maxsize=16)
        self._stop_event = threading.Event()
        self._thread: threading.Thread | None = None
        self._last_call_ts = 0.0
        self._recent_dialogues: list[str] = []
        self.last_error: str = ""
        self.last_source: str = "uninitialized"

    @property
    def enabled(self) -> bool:
        return self._client is not None

    def start(self) -> None:
        if self._thread is not None:
            return
        self._stop_event.clear()
        self._thread = threading.Thread(target=self._worker, daemon=True)
        self._thread.start()
        if self.enabled:
            logger.info("AdaptionClient started (model=%s, memory=%s)", self.model, self.use_memory)
        else:
            logger.info("AdaptionClient started in local-fallback mode (set ADAPTION_API_KEY to enable API)")

    def stop(self) -> None:
        self._stop_event.set()

    def submit_observation(
        self,
        *,
        activity: str,
        form_id: str,
        form_name: str,
        alignment: str,
        balance: float,
        current_app: str,
        previous_app: str = "",
        top_apps: list[tuple[str, int]] | None = None,
        streak_sec: float = 0.0,
        frenemy_outcome: str | None = None,
        event_context: str = "periodic",
        force: bool = False,
    ) -> None:
        """Enqueue a privacy-safe observation (never sends raw window titles)."""
        now = time.monotonic()
        if not force and (now - self._last_call_ts < self.min_call_interval_sec):
            return

        payload: dict[str, Any] = {
            "activity": activity,
            "form_id": form_id,
            "form_name": form_name,
            "alignment": alignment,
            "balance": round(balance, 1),
            "current_app": current_app or "なし",
            "previous_app": previous_app or "なし",
            "top_apps": top_apps or [],
            "streak_sec": int(streak_sec),
            "frenemy_outcome": frenemy_outcome or "なし",
            "event_context": event_context,
            "force": force,
        }
        try:
            self._queue.put_nowait(payload)
        except queue.Full:
            pass

    def _worker(self) -> None:
        while not self._stop_event.is_set():
            try:
                payload = self._queue.get(timeout=1.0)
            except queue.Empty:
                continue

            self._last_call_ts = time.monotonic()
            advice: AdaptionAdvice | None = None

            if self._client is not None:
                try:
                    advice = self._call_adaption_api(payload)
                    self.last_error = ""
                except Exception as exc:
                    self.last_error = str(exc)
                    logger.warning("Adaption API call failed (falling back locally): %s", exc)

            if advice is None:
                advice = derive_local_persona(payload.get("top_apps", []), payload.get("alignment", "neutral"))
                if payload.get("event_context") == "pet_clicked":
                    primary = advice.hobbies[0] if advice.hobbies else "PC"
                    dopa_lines = [
                        f"うおっなでんなよ！{primary}の集中切れるだろ！（もっとやって）",
                        f"くすぐってぇな！！{primary}の続きやろうぜ！！",
                        f"ナデナデRTA始まった！？{primary}よりテンション上がるぜ！",
                        f"へへっ、調子出てきた！{primary}無双いける気がする！！",
                    ]
                    sero_lines = [
                        f"えへへ、ありがとう！{primary}も頑張れそうだよ♪",
                        f"なでなで最高〜！{primary}がはかどるね。",
                        f"ふふ、心がぽかぽかするよ。{primary}も一歩ずつだね。",
                        f"ありがとう！深呼吸してまた{primary}に戻ろうか。",
                    ]
                    pet_line = random.choice(dopa_lines if payload.get("alignment") == "dopa" else sero_lines)
                    advice = AdaptionAdvice(
                        persona_title=advice.persona_title,
                        hobbies=advice.hobbies,
                        dialogue=pet_line,
                        frenemy_line=advice.frenemy_line,
                        source="local_fallback",
                    )
                elif payload.get("event_context") == "reishou":
                    primary = advice.hobbies[0] if advice.hobbies else "PC"
                    reishou_lines = [
                        f"へー、まだ{primary}やってるんだ（笑） 必死でえらいねｗ",
                        f"今日も{primary}に時間溶かしてるの、さすがに完成度高いね（棒）",
                        f"おっ、{primary}ガチ勢じゃんｗ まあ無理しない方がいいよ",
                        f"それ見て満足してるの、逆にコスパいい生き方だね（笑）",
                    ]
                    advice = AdaptionAdvice(
                        persona_title=advice.persona_title,
                        hobbies=advice.hobbies,
                        dialogue=f"😏 {random.choice(reishou_lines)}",
                        frenemy_line=advice.frenemy_line,
                        source="local_fallback",
                    )

            if advice.dialogue:
                self._recent_dialogues.append(advice.dialogue)
                self._recent_dialogues = self._recent_dialogues[-5:]

            self.last_source = advice.source
            if self.on_advice:
                try:
                    self.on_advice(advice)
                except Exception:
                    logger.exception("Error in on_advice callback")

    def _call_adaption_api(self, payload: dict[str, Any]) -> AdaptionAdvice | None:
        top_summary = ", ".join(
            f"{name}({max(1, sec // 60)}分)" if sec >= 60 else f"{name}({sec}秒)"
            for name, sec in payload.get("top_apps", [])
        ) or "まだ記録が少ない"

        event_hint = {
            "pet_clicked": "プレイヤーがキャラクターをクリックして頭をなでてくれました！なでられた嬉しさやツンデレ反応を、最近の趣味・ゲーム/作業と絡めて返してください。",
            "reishou": "【冷笑モード発動】達観したジト目・ニヤリ顔で、プレイヤーの今の行動や趣味・アプリ切り替えをユーモラスに冷笑する一言を返してください（例：『へー、まだそれやってるんだｗ』『おすすめに人生預けてるのコスパいいね（笑）』のような、クスッと笑えて傷つけすぎないネット冷笑系）。dialogueの先頭に😏を付けてください。",
            "evolved": "キャラクターが新しく進化した瞬間です！進化の喜びを語ってください。",
            "app_switched": "プレイヤーが作業・ゲームを切り替えたところです。",
        }.get(payload.get("event_context", "periodic"), "定期チェックです。")

        recent_hint = ""
        if self._recent_dialogues:
            joined_recent = " / ".join(self._recent_dialogues[-4:])
            recent_hint = f"\n直近に言ったセリフ（これらとは別の新しい言い回しにして）: {joined_recent}"

        user_prompt = (
            f"イベント: {event_hint}\n"
            f"現在の形態: {payload['form_name']} (alignment={payload['alignment']}, balance={payload['balance']})\n"
            f"今の活動判定: {payload['activity']} (連続{payload['streak_sec']}秒)\n"
            f"直前の切り替え: {payload['previous_app']} -> {payload['current_app']}\n"
            f"よく使うソフト/ゲーム上位: {top_summary}\n"
            f"直近のフレネミー結果: {payload['frenemy_outcome']}"
            f"{recent_hint}\n"
            "このプレイヤーのPC生活に染まったキャラとしてJSONのみ返してください。"
        )

        is_stack_model = self.model.startswith("stack/") or self.model.startswith("stack:")
        kwargs: dict[str, Any] = {
            "model": self.model,
            "instructions": SYSTEM_INSTRUCTIONS,
            "input": user_prompt,
            "max_output_tokens": 2048,
            "temperature": 0.9,
            "timeout": self.timeout_sec,
        }
        if is_stack_model:
            kwargs["agentic_memory"] = self.use_memory
            kwargs["self_improvement"] = self.use_self_improvement

        resp = self._client.responses.create(**kwargs)
        raw_text = _extract_output_text(resp)
        return parse_adaption_json(raw_text)
