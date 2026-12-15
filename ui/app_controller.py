"""Main application controller with modern dark-gaming UI, encyclopedia tab, tray, local API, and Adaption API."""

from __future__ import annotations

import logging
import math
import random
import time
import tkinter as tk
from tkinter import messagebox

from PIL import Image, ImageTk
import pystray

from core.frenemy import (
    FrenemyPlan,
    decide_frenemy_plan,
    get_foreground_hwnd,
    make_manual_frenemy_plan,
)
from core.local_api import LocalStatusServer
from core.monitor import ClassificationResult, classify_window, get_active_window_info
from core.pet_state import FORMS, FormInfo, PetState
from core.pixel_art import render_sprite, render_tray_icon
from integrations.adaption_client import AdaptionAdvice, AdaptionClient
from ui.dialogs import BreathingOverlay, DebugDialog, FrenemyToast, RulesDialog
from ui.taskbar_widget import TaskbarSpeechBubble, TaskbarWidget
from ui.win32_utils import get_taskbar_rect, keep_topmost_no_activate

logger = logging.getLogger("dopa_sero_gaki.app")

APP_TITLE = "ドパガキ＆セロガキ育成"
POLL_INTERVAL_MS = 2000
SAVE_INTERVAL_SEC = 20.0
FRENEMY_COOLDOWN_SEC = 45.0
FRENEMY_DOPA_STREAK_SEC = 20.0
FRENEMY_SERO_STREAK_SEC = 30.0
FONT_FAMILY = "Yu Gothic UI"

# Modern Dark Palette
BG_MAIN = "#0B1120"
BG_CARD = "#131C31"
BG_SUB = "#1B263B"
BORDER_SUB = "#24324B"
TEXT_PRIMARY = "#F8FAFC"
TEXT_SECONDARY = "#94A3B8"
TEXT_MUTED = "#64748B"


def format_duration(seconds: float) -> str:
    sec = int(max(0, seconds))
    h = sec // 3600
    m = (sec % 3600) // 60
    s = sec % 60
    if h > 0:
        return f"{h}時間{m:02d}分"
    if m > 0:
        return f"{m}分{s:02d}秒"
    return f"{s}秒"


def _make_silhouette(img: Image.Image) -> Image.Image:
    """Turn a sprite into a sleek dark silhouette for locked encyclopedia entries."""
    rgba = img.convert("RGBA")
    sil = Image.new("RGBA", rgba.size, (0, 0, 0, 0))
    src = rgba.load()
    dst = sil.load()
    for y in range(rgba.height):
        for x in range(rgba.width):
            if src[x, y][3] > 20:
                dst[x, y] = (30, 41, 59, 255)
    return sil


class DopaSeroApp:
    """Main desktop + Taskbar Hero widget + system tray + local API controller."""

    def __init__(self, show_detail_on_start: bool = False) -> None:
        self.state = PetState.load()
        self.paused = False
        self.quitting = False
        self.active_tab = "pet"  # "pet" | "dex"
        self.last_poll_time = time.monotonic()
        self.last_save_time = time.monotonic()
        self.last_result = ClassificationResult(
            activity="neutral",
            reason="起動しました",
            process_name="",
            window_title="",
        )
        self.current_dialogue = self.state.pick_dialogue("neutral")
        self.dialogue_timer = 0
        self.anim_tick = 0
        self.pet_heart_ticks = 0
        self.dopa_streak_sec = 0.0
        self.sero_streak_sec = 0.0
        self.frenemy_cooldown_sec = FRENEMY_COOLDOWN_SEC
        self.last_frenemy_time = time.monotonic() - FRENEMY_COOLDOWN_SEC + 10.0
        self.active_toast: FrenemyToast | None = None
        self.speech_bubble: TaskbarSpeechBubble | None = None
        self._debug_dialog: DebugDialog | None = None
        self._yt_cmd_id = 0
        self._yt_cmd_action = ""
        self._last_app_label = ""
        self._prev_app_label = ""
        self._last_tray_key: tuple[str, str, bool] | None = None
        self._sprite_photo: ImageTk.PhotoImage | None = None
        self._dex_photos: list[ImageTk.PhotoImage] = []

        self.root = tk.Tk()
        self.root.title(APP_TITLE)
        self.root.geometry("410x685")
        self.root.resizable(False, False)
        self.root.configure(bg=BG_MAIN)
        self.root.protocol("WM_DELETE_WINDOW", self.hide_detail_window)

        self._set_window_icon()
        self._build_ui()

        self.taskbar_widget = TaskbarWidget(self)
        self.tray = self._create_tray_icon()
        self.tray.run_detached()

        self.status_server = LocalStatusServer(
            self._get_status_payload,
            on_event=self._on_external_event,
        )
        self.status_server.start()

        self.adaption = AdaptionClient(on_advice=self._on_adaption_advice)
        self.adaption.start()

        if show_detail_on_start:
            self.show_detail_window()
        else:
            self.root.withdraw()

        self._update_ui_all()
        self.taskbar_widget.draw()
        self.root.after(POLL_INTERVAL_MS, self._poll_loop)
        self.root.after(180, self._taskbar_anim_loop)
        self.root.after(260, self._detail_anim_loop)

    def _position_detail_above_widget(self) -> None:
        self.root.update_idletasks()
        w = self.root.winfo_width() or 410
        h = self.root.winfo_height() or 685
        sw = self.root.winfo_screenwidth()
        _tb_l, tb_t, _tb_r, _tb_b = get_taskbar_rect()

        wx, _wy = self.taskbar_widget.get_anchor_xy()
        x = max(8, min(sw - w - 8, wx + (TaskbarWidget.WIDGET_W - w) // 2))
        y = max(8, tb_t - h - 10)
        self.root.geometry(f"{w}x{h}+{x}+{y}")

    def _set_window_icon(self) -> None:
        form = self.state.get_form()
        img = render_tray_icon(form.form_id, self.last_result.activity, self.paused, size=64)
        self._win_icon = ImageTk.PhotoImage(img)
        self.root.iconphoto(True, self._win_icon)

    def _create_tray_icon(self) -> pystray.Icon:
        form = self.state.get_form()
        icon_img = render_tray_icon(form.form_id, "neutral", self.paused, size=64)
        menu = pystray.Menu(
            pystray.MenuItem("詳細ウィンドウを開く / 閉じる", self._tray_toggle_detail, default=True),
            pystray.MenuItem("🛠 デバッグモード...", self._tray_open_debug),
            pystray.MenuItem("タスクバー常駐の位置をリセット", self._tray_reset_pos),
            pystray.MenuItem(
                lambda item: "😈 フレネミー: ON" if self.state.frenemy_enabled else "😈 フレネミー: OFF",
                self._tray_toggle_frenemy,
            ),
            pystray.MenuItem(
                lambda item: "監視を再開" if self.paused else "監視を一時停止",
                self._tray_toggle_pause,
            ),
            pystray.MenuItem("判定ルール設定...", self._tray_open_rules),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem("育成データをリセット", self._tray_reset),
            pystray.MenuItem("終了", self._tray_quit),
        )
        return pystray.Icon(
            name="dopa_sero_gaki",
            icon=icon_img,
            title=self._make_tray_tooltip(),
            menu=menu,
        )

    def _get_status_payload(self) -> dict:
        form = self.state.get_form()
        return {
            "form_id": form.form_id,
            "name": form.name,
            "alignment": form.alignment,
            "stage": form.stage,
            "balance": round(self.state.balance, 2),
            "activity": self.last_result.activity,
            "paused": self.paused,
            "frenemy_enabled": self.state.frenemy_enabled,
            "dialogue": self.current_dialogue,
            "yt_command": {
                "id": self._yt_cmd_id,
                "action": self._yt_cmd_action,
            },
        }

    def _on_external_event(self, data: dict) -> None:
        message = str(data.get("message", "")).strip()
        if not message:
            return
        accent = str(data.get("accent", "#EC4899"))
        self.root.after(0, lambda: self.show_taskbar_speech(message, accent))

    def _on_adaption_advice(self, advice: AdaptionAdvice) -> None:
        def apply() -> None:
            changed = False
            if advice.persona_title:
                self.state.persona_title = advice.persona_title
                changed = True
            if advice.hobbies:
                self.state.hobbies = list(advice.hobbies)
                changed = True
            if advice.frenemy_line:
                self.state.frenemy_line = advice.frenemy_line
                changed = True
            if advice.frenemy_cooldown_sec is not None:
                self.frenemy_cooldown_sec = advice.frenemy_cooldown_sec
            if changed:
                self.state.save()
            if advice.dialogue:
                accent = "#818CF8" if advice.dialogue.startswith("😏") else self.state.get_form().accent_color
                self.show_taskbar_speech(advice.dialogue, accent)
            if self.root.state() != "withdrawn":
                self._update_ui_all()

        self.root.after(0, apply)

    def submit_adaption_observation(
        self,
        *,
        frenemy_outcome: str | None = None,
        event_context: str = "periodic",
        force: bool = False,
    ) -> None:
        form = self.state.get_form()
        self.adaption.submit_observation(
            activity=self.last_result.activity,
            form_id=form.form_id,
            form_name=form.name,
            alignment=form.alignment,
            balance=self.state.balance,
            current_app=self._last_app_label,
            previous_app=self._prev_app_label,
            top_apps=self.state.get_top_apps(limit=6),
            streak_sec=max(self.dopa_streak_sec, self.sero_streak_sec),
            frenemy_outcome=frenemy_outcome,
            event_context=event_context,
            force=force,
        )

    def show_taskbar_speech(self, text: str, accent_color: str = "#EC4899") -> None:
        self.current_dialogue = text
        if self.root.state() != "withdrawn":
            self._update_ui_all()
        if self.active_toast is not None:
            return
        if self.speech_bubble is None:
            self.speech_bubble = TaskbarSpeechBubble(self, text, accent_color=accent_color)
        else:
            self.speech_bubble.update_content(text, accent_color=accent_color)

    def send_youtube_command(self, action: str) -> None:
        self._yt_cmd_id += 1
        self._yt_cmd_action = action
        msg = {
            "speed_2x": "⚡ YouTube動画に「勝手に2倍速」指令を送ったぜ！",
            "scroll_shorts": "⚡ YouTubeに「Shortsスクロール/おすすめ再生」指令を送ったぜ！",
            "sero_calm": "🌿 YouTubeに「0.75倍速＆モノクロ化」指令を送ったよ！",
        }.get(action, "指令を送ったよ！")
        self.current_dialogue = msg
        if self.root.state() != "withdrawn":
            self._update_ui_all()

    def show_breathing_break(self) -> None:
        BreathingOverlay(self)

    def trigger_reishou(self) -> None:
        self.submit_adaption_observation(event_context="reishou", force=True)

    def _make_tray_tooltip(self) -> str:
        form = self.state.get_form()
        status = "一時停止中" if self.paused else {
            "sero": "セロ成長中",
            "dopa": "ドパ暴走中",
            "neutral": "様子見中",
            "idle": "離席中",
        }.get(self.last_result.activity, "監視中")
        bal = int(round(self.state.balance))
        sign = "+" if bal > 0 else ""
        return f"{form.name} (バランス {sign}{bal}) | {status}"

    # --- Tray Callbacks ---

    def _tray_toggle_detail(self, icon=None, item=None) -> None:
        self.root.after(0, self.toggle_detail_window)

    def _tray_open_debug(self, icon=None, item=None) -> None:
        self.root.after(0, self.open_debug_dialog)

    def _tray_reset_pos(self, icon=None, item=None) -> None:
        self.root.after(0, self.taskbar_widget.reset_position)

    def _tray_toggle_frenemy(self, icon=None, item=None) -> None:
        self.root.after(0, self.toggle_frenemy)

    def _tray_toggle_pause(self, icon=None, item=None) -> None:
        self.root.after(0, self.toggle_pause)

    def _tray_open_rules(self, icon=None, item=None) -> None:
        self.root.after(0, self.open_rules_dialog)

    def _tray_reset(self, icon=None, item=None) -> None:
        self.root.after(0, self.confirm_reset)

    def _tray_quit(self, icon=None, item=None) -> None:
        self.root.after(0, self.quit_app)

    # --- UI Construction (Modern Dark Game UI) ---

    def _build_ui(self) -> None:
        # Top Header Bar
        header = tk.Frame(self.root, bg=BG_CARD, padx=14, pady=10)
        header.pack(fill="x")

        title_wrap = tk.Frame(header, bg=BG_CARD)
        title_wrap.pack(side="left")
        tk.Label(
            title_wrap,
            text="DOPA vs SERO",
            font=(FONT_FAMILY, 11, "bold"),
            bg=BG_CARD,
            fg=TEXT_PRIMARY,
        ).pack(side="left")

        self.status_badge = tk.Label(
            header,
            text="● 様子見中",
            font=(FONT_FAMILY, 8, "bold"),
            bg=BG_SUB,
            fg=TEXT_SECONDARY,
            padx=10,
            pady=3,
        )
        self.status_badge.pack(side="right")

        tk.Button(
            header,
            text="🛠",
            font=(FONT_FAMILY, 9),
            bg=BG_SUB,
            fg="#E2E8F0",
            activebackground="#334155",
            activeforeground="#FFFFFF",
            relief="flat",
            padx=7,
            pady=2,
            cursor="hand2",
            command=self.open_debug_dialog,
        ).pack(side="right", padx=(0, 6))

        # Tab Switcher
        tab_bar = tk.Frame(self.root, bg=BG_MAIN, padx=14, pady=8)
        tab_bar.pack(fill="x")
        tab_bar.columnconfigure(0, weight=1)
        tab_bar.columnconfigure(1, weight=1)

        self.tab_pet_btn = tk.Button(
            tab_bar,
            text="🎮 育成ステージ",
            font=(FONT_FAMILY, 9, "bold"),
            bg="#2563EB",
            fg="#FFFFFF",
            relief="flat",
            pady=5,
            cursor="hand2",
            command=lambda: self._switch_tab("pet"),
        )
        self.tab_pet_btn.grid(row=0, column=0, sticky="ew", padx=(0, 4))

        self.tab_dex_btn = tk.Button(
            tab_bar,
            text="📖 図鑑・統計",
            font=(FONT_FAMILY, 9, "bold"),
            bg=BG_CARD,
            fg=TEXT_SECONDARY,
            relief="flat",
            pady=5,
            cursor="hand2",
            command=lambda: self._switch_tab("dex"),
        )
        self.tab_dex_btn.grid(row=0, column=1, sticky="ew", padx=(4, 0))

        # Main Content Area (swaps between Pet Tab and Dex Tab)
        self.content_area = tk.Frame(self.root, bg=BG_MAIN)
        self.content_area.pack(fill="both", expand=True)

        self.pet_frame = tk.Frame(self.content_area, bg=BG_MAIN)
        self.dex_frame = tk.Frame(self.content_area, bg=BG_MAIN)

        self._build_pet_tab(self.pet_frame)
        self._build_dex_tab(self.dex_frame)
        self.pet_frame.pack(fill="both", expand=True)

        # Bottom Controls Bar
        ctrl = tk.Frame(self.root, bg=BG_CARD, padx=14, pady=9)
        ctrl.pack(fill="x", side="bottom")

        tk.Button(
            ctrl, text="⚙ ルール", font=(FONT_FAMILY, 8, "bold"), bg=BG_SUB, fg=TEXT_PRIMARY,
            activebackground="#334155", activeforeground="#FFFFFF",
            relief="flat", padx=9, pady=5, cursor="hand2", command=self.open_rules_dialog,
        ).pack(side="left")

        self.frenemy_btn = tk.Button(
            ctrl, text="😈 フレネミー:ON", font=(FONT_FAMILY, 8, "bold"), bg="#451A03", fg="#FBBF24",
            relief="flat", padx=9, pady=5, cursor="hand2", command=self.toggle_frenemy,
        )
        self.frenemy_btn.pack(side="left", padx=6)

        self.pause_btn = tk.Button(
            ctrl, text="❚❚ 停止", font=(FONT_FAMILY, 8, "bold"), bg=BG_SUB, fg=TEXT_PRIMARY,
            activebackground="#334155", activeforeground="#FFFFFF",
            relief="flat", padx=9, pady=5, cursor="hand2", command=self.toggle_pause,
        )
        self.pause_btn.pack(side="left")

        tk.Button(
            ctrl, text="▼ 閉じる", font=(FONT_FAMILY, 8, "bold"), bg="#334155", fg="#FFFFFF",
            activebackground="#475569", activeforeground="#FFFFFF",
            relief="flat", padx=11, pady=5, cursor="hand2", command=self.hide_detail_window,
        ).pack(side="right")

    def _build_pet_tab(self, parent: tk.Frame) -> None:
        # Stage Canvas
        stage_wrap = tk.Frame(parent, bg=BG_MAIN)
        stage_wrap.pack(fill="x", padx=14, pady=(0, 8))

        self.stage_canvas = tk.Canvas(
            stage_wrap,
            width=382,
            height=204,
            bg="#131C31",
            highlightthickness=2,
            highlightbackground=BORDER_SUB,
            cursor="hand2",
        )
        self.stage_canvas.pack()
        self.stage_canvas.bind("<Button-1>", self._on_pet_click)

        # Speech Bubble Card (with left accent stripe)
        bubble_wrap = tk.Frame(parent, bg=BG_CARD, highlightthickness=1, highlightbackground=BORDER_SUB)
        bubble_wrap.pack(fill="x", padx=14, pady=(0, 8))

        self.bubble_accent = tk.Frame(bubble_wrap, bg="#10B981", width=4)
        self.bubble_accent.pack(side="left", fill="y")

        self.bubble_label = tk.Label(
            bubble_wrap,
            text="",
            font=(FONT_FAMILY, 9),
            bg=BG_CARD,
            fg=TEXT_PRIMARY,
            wraplength=346,
            justify="left",
            anchor="w",
            padx=10,
            pady=8,
        )
        self.bubble_label.pack(side="left", fill="both", expand=True)

        # Character Info Card
        info_card = tk.Frame(
            parent, bg=BG_CARD, padx=14, pady=10, highlightthickness=1, highlightbackground=BORDER_SUB
        )
        info_card.pack(fill="x", padx=14, pady=(0, 8))

        name_row = tk.Frame(info_card, bg=BG_CARD)
        name_row.pack(fill="x")

        self.name_label = tk.Label(
            name_row, text="", font=(FONT_FAMILY, 13, "bold"), bg=BG_CARD, fg=TEXT_PRIMARY
        )
        self.name_label.pack(side="left")

        self.stage_label = tk.Label(
            name_row, text="", font=(FONT_FAMILY, 8, "bold"), bg=BG_SUB, fg=TEXT_SECONDARY, padx=7, pady=2
        )
        self.stage_label.pack(side="right")

        self.desc_label = tk.Label(
            info_card,
            text="",
            font=(FONT_FAMILY, 8),
            bg=BG_CARD,
            fg=TEXT_SECONDARY,
            anchor="w",
            justify="left",
            wraplength=350,
        )
        self.desc_label.pack(fill="x", pady=(3, 5))

        # Persona + Hobby Pills Row
        self.persona_row = tk.Frame(info_card, bg=BG_CARD)
        self.persona_row.pack(fill="x", pady=(0, 8))

        # Balance Gauge
        bal_header = tk.Frame(info_card, bg=BG_CARD)
        bal_header.pack(fill="x")
        tk.Label(bal_header, text="◀ ドパガキ", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg="#F472B6").pack(side="left")
        self.bal_value_label = tk.Label(bal_header, text="0", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg=TEXT_PRIMARY)
        self.bal_value_label.pack(side="left", expand=True)
        tk.Label(bal_header, text="セロガキ ▶", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg="#34D399").pack(side="right")

        self.balance_canvas = tk.Canvas(info_card, width=352, height=16, bg=BG_CARD, highlightthickness=0)
        self.balance_canvas.pack(fill="x", pady=(2, 8))

        # Evolution Progress Bar
        evo_header = tk.Frame(info_card, bg=BG_CARD)
        evo_header.pack(fill="x")
        tk.Label(evo_header, text="成長ゲージ", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg=TEXT_SECONDARY).pack(side="left")
        self.evo_rem_label = tk.Label(evo_header, text="", font=(FONT_FAMILY, 8), bg=BG_CARD, fg=TEXT_MUTED)
        self.evo_rem_label.pack(side="right")

        self.evo_canvas = tk.Canvas(info_card, width=352, height=10, bg=BG_CARD, highlightthickness=0)
        self.evo_canvas.pack(fill="x", pady=(2, 0))

        # Activity & Today Stats Card
        stat_card = tk.Frame(
            parent, bg=BG_CARD, padx=14, pady=9, highlightthickness=1, highlightbackground=BORDER_SUB
        )
        stat_card.pack(fill="x", padx=14, pady=(0, 8))

        tk.Label(stat_card, text="LIVE MONITOR", font=(FONT_FAMILY, 7, "bold"), bg=BG_CARD, fg=TEXT_MUTED, anchor="w").pack(fill="x")
        self.detect_label = tk.Label(
            stat_card, text="待機中...", font=(FONT_FAMILY, 8), bg=BG_SUB, fg=TEXT_PRIMARY, anchor="w", justify="left", padx=8, pady=5
        )
        self.detect_label.pack(fill="x", pady=(3, 7))

        today_row = tk.Frame(stat_card, bg=BG_CARD)
        today_row.pack(fill="x")
        self.today_sero_label = tk.Label(today_row, text="セロ: 0秒", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg="#34D399")
        self.today_sero_label.pack(side="left")
        self.today_dopa_label = tk.Label(today_row, text="ドパ: 0秒", font=(FONT_FAMILY, 8, "bold"), bg=BG_CARD, fg="#F472B6")
        self.today_dopa_label.pack(side="right")

        self.today_bar = tk.Canvas(stat_card, width=352, height=8, bg=BG_CARD, highlightthickness=0)
        self.today_bar.pack(fill="x", pady=(3, 0))

    def _build_dex_tab(self, parent: tk.Frame) -> None:
        # Encyclopedia Card
        dex_card = tk.Frame(
            parent, bg=BG_CARD, padx=12, pady=10, highlightthickness=1, highlightbackground=BORDER_SUB
        )
        dex_card.pack(fill="x", padx=14, pady=(0, 8))

        dex_head = tk.Frame(dex_card, bg=BG_CARD)
        dex_head.pack(fill="x", pady=(0, 6))
        tk.Label(dex_head, text="📖 進化図鑑", font=(FONT_FAMILY, 10, "bold"), bg=BG_CARD, fg=TEXT_PRIMARY).pack(side="left")
        self.dex_count_label = tk.Label(dex_head, text="0 / 11", font=(FONT_FAMILY, 8, "bold"), bg=BG_SUB, fg="#38BDF8", padx=8, pady=2)
        self.dex_count_label.pack(side="right")

        self.dex_grid = tk.Frame(dex_card, bg=BG_CARD)
        self.dex_grid.pack(fill="x")

        # Adaption Top Apps & Stats Card
        apps_card = tk.Frame(
            parent, bg=BG_CARD, padx=12, pady=10, highlightthickness=1, highlightbackground=BORDER_SUB
        )
        apps_card.pack(fill="both", expand=True, padx=14, pady=(0, 8))

        apps_head = tk.Frame(apps_card, bg=BG_CARD)
        apps_head.pack(fill="x", pady=(0, 6))
        tk.Label(apps_head, text="🧠 Adaption 学習ログ (よく使うソフト)", font=(FONT_FAMILY, 9, "bold"), bg=BG_CARD, fg=TEXT_PRIMARY).pack(side="left")
        self.frenemy_stat_label = tk.Label(apps_head, text="いたずら: 0回", font=(FONT_FAMILY, 8, "bold"), bg=BG_SUB, fg="#F472B6", padx=6, pady=2)
        self.frenemy_stat_label.pack(side="right")

        self.apps_canvas = tk.Canvas(apps_card, width=352, height=130, bg=BG_CARD, highlightthickness=0)
        self.apps_canvas.pack(fill="x")

    def _switch_tab(self, tab: str) -> None:
        self.active_tab = tab
        if tab == "pet":
            self.dex_frame.pack_forget()
            self.pet_frame.pack(fill="both", expand=True)
            self.tab_pet_btn.config(bg="#2563EB", fg="#FFFFFF")
            self.tab_dex_btn.config(bg=BG_CARD, fg=TEXT_SECONDARY)
        else:
            self.pet_frame.pack_forget()
            self.dex_frame.pack(fill="both", expand=True)
            self.tab_dex_btn.config(bg="#2563EB", fg="#FFFFFF")
            self.tab_pet_btn.config(bg=BG_CARD, fg=TEXT_SECONDARY)
            self._refresh_dex_tab()

    def _refresh_dex_tab(self) -> None:
        for w in self.dex_grid.winfo_children():
            w.destroy()
        self._dex_photos.clear()

        unlocked = set(self.state.unlocked_forms)
        self.dex_count_label.config(text=f"{len(unlocked)} / {len(FORMS)} 解放済み")
        self.frenemy_stat_label.config(text=f"😈 いたずら: {self.state.frenemy_count}回")

        for idx, (fid, info) in enumerate(FORMS.items()):
            r, col = divmod(idx, 4)
            is_open = fid in unlocked
            cell = tk.Frame(
                self.dex_grid,
                bg=BG_SUB if is_open else "#0E1628",
                padx=4,
                pady=5,
                highlightthickness=1,
                highlightbackground=info.accent_color if is_open else "#1E293B",
            )
            cell.grid(row=r, column=col, sticky="nsew", padx=3, pady=3)
            self.dex_grid.columnconfigure(col, weight=1)

            sprite = render_sprite(fid, frame=0, scale=2)  # 32x32
            if not is_open:
                sprite = _make_silhouette(sprite)
            photo = ImageTk.PhotoImage(sprite)
            self._dex_photos.append(photo)

            tk.Label(cell, image=photo, bg=cell["bg"]).pack()
            tk.Label(
                cell,
                text=info.name if is_open else "？？？",
                font=(FONT_FAMILY, 7, "bold" if is_open else "normal"),
                bg=cell["bg"],
                fg=TEXT_PRIMARY if is_open else TEXT_MUTED,
            ).pack(pady=(2, 0))

        # Top Apps horizontal bars
        c = self.apps_canvas
        c.delete("all")
        top_apps = self.state.get_top_apps(limit=5)
        if not top_apps:
            c.create_text(176, 60, text="まだアプリ利用履歴がありません", fill=TEXT_MUTED, font=(FONT_FAMILY, 9))
            return

        max_sec = max(1, top_apps[0][1])
        for i, (name, sec) in enumerate(top_apps):
            y = 8 + i * 24
            c.create_text(2, y + 7, text=name[:18], anchor="w", fill=TEXT_PRIMARY, font=(FONT_FAMILY, 8))
            bar_x = 135
            bar_max_w = 155
            c.create_rectangle(bar_x, y + 2, bar_x + bar_max_w, y + 13, fill=BG_SUB, outline="")
            bw = max(6, int(bar_max_w * (sec / max_sec)))
            bar_col = "#EC4899" if i == 0 and self.state.balance < 0 else "#10B981"
            c.create_rectangle(bar_x, y + 2, bar_x + bw, y + 13, fill=bar_col, outline="")
            c.create_text(350, y + 7, text=format_duration(sec), anchor="e", fill=TEXT_SECONDARY, font=(FONT_FAMILY, 8))

    # --- Actions ---

    def show_detail_window(self) -> None:
        self._position_detail_above_widget()
        self.root.deiconify()
        self.root.lift()
        self.root.attributes("-topmost", True)
        self.root.after(150, lambda: self.root.attributes("-topmost", False))
        self._update_ui_all()
        if self.active_tab == "dex":
            self._refresh_dex_tab()

    def hide_detail_window(self) -> None:
        self.root.withdraw()
        keep_topmost_no_activate(self.taskbar_widget)

    def toggle_detail_window(self) -> None:
        if self.root.state() == "withdrawn":
            self.show_detail_window()
        else:
            self.hide_detail_window()

    def toggle_pause(self) -> None:
        self.paused = not self.paused
        self.last_poll_time = time.monotonic()
        self._update_ui_all()
        self.taskbar_widget.draw()
        self._sync_tray()

    def toggle_frenemy(self) -> None:
        self.state.frenemy_enabled = not self.state.frenemy_enabled
        self.state.save()
        self.current_dialogue = (
            "フレネミー機能 ON！油断すると勝手にタブ閉じたりしちゃうよ？"
            if self.state.frenemy_enabled
            else "フレネミー機能 OFF。おとなしく見守るね。"
        )
        self._update_ui_all()
        self._sync_tray()

    def trigger_frenemy_test(self) -> None:
        if self.active_toast is not None:
            return
        form = self.state.get_form()
        plan = decide_frenemy_plan(
            alignment=form.alignment,
            activity=self.last_result.activity,
            process_name=self.last_result.process_name,
            target_hwnd=get_foreground_hwnd(),
            force=True,
        )
        if plan:
            self._launch_frenemy_toast(plan)

    def _launch_frenemy_toast(self, plan: FrenemyPlan, countdown_sec: int = 3) -> None:
        if self.active_toast is not None:
            return
        self.last_frenemy_time = time.monotonic()
        self.dopa_streak_sec = 0.0
        self.sero_streak_sec = 0.0

        def on_finish() -> None:
            self.active_toast = None

        self.active_toast = FrenemyToast(self, plan, on_finish=on_finish, countdown_sec=countdown_sec)

    def _maybe_trigger_frenemy(
        self,
        now: float,
        dt: float,
        res: ClassificationResult,
        form: FormInfo,
    ) -> None:
        if not self.state.frenemy_enabled or self.active_toast is not None:
            return

        if res.activity == "dopa":
            self.dopa_streak_sec += dt
            self.sero_streak_sec = 0.0
        elif res.activity == "sero":
            self.sero_streak_sec += dt
            self.dopa_streak_sec = 0.0
        else:
            self.dopa_streak_sec = max(0.0, self.dopa_streak_sec - dt * 0.5)
            self.sero_streak_sec = max(0.0, self.sero_streak_sec - dt * 0.5)
            return

        if now - self.last_frenemy_time < self.frenemy_cooldown_sec:
            return

        should_roll = False
        chance = 0.0
        if res.activity == "dopa" and self.dopa_streak_sec >= FRENEMY_DOPA_STREAK_SEC:
            if form.alignment in ("sero", "neutral"):
                should_roll = True
                chance = 0.35 if form.alignment == "sero" else 0.22
        elif res.activity == "sero" and self.sero_streak_sec >= FRENEMY_SERO_STREAK_SEC:
            if form.alignment == "dopa":
                should_roll = True
                chance = 0.28

        if should_roll and random.random() < chance:
            plan = decide_frenemy_plan(
                alignment=form.alignment,
                activity=res.activity,
                process_name=res.process_name,
                target_hwnd=get_foreground_hwnd(),
                force=False,
            )
            if plan:
                if self.state.frenemy_line:
                    plan.warning_text = self.state.frenemy_line
                self._launch_frenemy_toast(plan)

    def open_rules_dialog(self) -> None:
        self.show_detail_window()
        RulesDialog(self.root, self.state, on_save=self._on_rules_saved)

    def open_debug_dialog(self) -> None:
        if self._debug_dialog is not None:
            try:
                if self._debug_dialog.winfo_exists():
                    self._debug_dialog.lift()
                    return
            except Exception:
                pass
        self._debug_dialog = DebugDialog(self)

    def debug_set_form(self, form_id: str) -> FormInfo:
        form = self.state.set_form_debug(form_id)
        self.state.save()
        self.current_dialogue = f"🛠 デバッグ変身！「{form.name}」になったよ！"
        self._update_ui_all()
        if self.active_tab == "dex":
            self._refresh_dex_tab()
        self.taskbar_widget.draw()
        self._sync_tray(force=True)
        return form

    def debug_trigger_frenemy(
        self,
        action_type: str,
        kind: str = "sero_meddle",
        countdown_sec: int = 3,
    ) -> None:
        if self.active_toast is not None:
            try:
                self.active_toast.destroy()
            except Exception:
                pass
            self.active_toast = None
        plan = make_manual_frenemy_plan(action_type, kind)
        self._launch_frenemy_toast(plan, countdown_sec=countdown_sec)

    def _on_rules_saved(self) -> None:
        self.current_dialogue = "ルールを更新したよ！これからの行動を見てるからね。"
        self._update_ui_all()

    def confirm_reset(self) -> None:
        self.show_detail_window()
        if messagebox.askyesno(
            "育成データのリセット",
            "成長段階・ポイント・今日の記録をタマゴからやり直しますか？\n（判定ルール設定は残ります）",
            parent=self.root,
        ):
            self.state.reset_growth()
            self.state.save()
            self.current_dialogue = "タマゴに戻ったよ！次はどんなガキに育つかな？"
            self._update_ui_all()
            if self.active_tab == "dex":
                self._refresh_dex_tab()
            self.taskbar_widget.draw()
            self._sync_tray(force=True)

    def _on_pet_click(self, _event=None) -> None:
        self.pet_heart_ticks = 6
        if self.adaption.enabled:
            self.current_dialogue = "……♪（なでられて反応を考え中…）"
        else:
            self.current_dialogue = self.state.pick_dialogue("pet")
        self.bubble_label.config(text=self.current_dialogue)
        self._draw_stage()
        self.submit_adaption_observation(event_context="pet_clicked", force=True)

    def quit_app(self) -> None:
        if self.quitting:
            return
        self.quitting = True
        self.state.save()
        for cleanup in (
            self.adaption.stop,
            self.status_server.stop,
            self.tray.stop,
            lambda: self.speech_bubble.destroy() if self.speech_bubble else None,
            lambda: self.active_toast.destroy() if self.active_toast else None,
            self.taskbar_widget.destroy,
        ):
            try:
                cleanup()
            except Exception:
                pass
        self.root.quit()
        self.root.destroy()

    # --- Loops ---

    def _poll_loop(self) -> None:
        if self.quitting:
            return

        now = time.monotonic()
        dt = max(0.5, min(10.0, now - self.last_poll_time))
        self.last_poll_time = now

        if not self.paused:
            try:
                info = get_active_window_info()
                res = classify_window(
                    info,
                    dopa_processes=self.state.dopa_processes,
                    dopa_keywords=self.state.dopa_keywords,
                    sero_processes=self.state.sero_processes,
                    sero_keywords=self.state.sero_keywords,
                )
                self.last_result = res
                new_label = self.state._extract_safe_app_label(res.process_name, res.reason) if res.process_name else ""
                app_switched = bool(new_label and new_label != self._last_app_label)
                if app_switched:
                    self._prev_app_label = self._last_app_label
                    self._last_app_label = new_label

                new_form, evolved = self.state.apply_activity(
                    res.activity,
                    dt,
                    process_name=res.process_name,
                    reason=res.reason,
                )

                self.dialogue_timer += 1
                if evolved:
                    self.current_dialogue = f"✨「{new_form.name}」に進化した！！ {new_form.description}"
                    self._notify_evolution(new_form)
                    self.show_taskbar_speech(f"✨ {new_form.name} に進化した！", new_form.accent_color)
                    self.submit_adaption_observation(event_context="evolved", force=True)
                elif app_switched and res.activity in ("sero", "dopa"):
                    self.submit_adaption_observation(event_context="app_switched", force=False)
                elif self.dialogue_timer >= 6:
                    self.dialogue_timer = 0
                    self.current_dialogue = self.state.pick_dialogue(res.activity)

                if now - self.last_save_time >= SAVE_INTERVAL_SEC:
                    self.state.save()
                    self.last_save_time = now
                    # Occasionally drop a dry "reishou" (cold smirk) comment during Dopa streaks
                    ctx = "reishou" if (res.activity == "dopa" and random.random() < 0.35) else "periodic"
                    self.submit_adaption_observation(event_context=ctx, force=False)

                self._maybe_trigger_frenemy(now, dt, res, new_form)
            except Exception:
                logger.exception("Error in poll loop")

        keep_topmost_no_activate(self.taskbar_widget)
        self._sync_tray()
        if self.root.state() != "withdrawn":
            self._update_ui_all()

        self.root.after(POLL_INTERVAL_MS, self._poll_loop)

    def _taskbar_anim_loop(self) -> None:
        if self.quitting:
            return
        self.taskbar_widget.step_animation()
        form = self.state.get_form()
        self.root.after(120 if form.alignment == "dopa" else 200, self._taskbar_anim_loop)

    def _detail_anim_loop(self) -> None:
        if self.quitting:
            return
        self.anim_tick += 1
        if self.pet_heart_ticks > 0:
            self.pet_heart_ticks -= 1
        if self.root.state() != "withdrawn" and self.active_tab == "pet":
            self._draw_stage()
        form = self.state.get_form()
        self.root.after(200 if form.alignment == "dopa" else 380, self._detail_anim_loop)

    def _notify_evolution(self, form: FormInfo) -> None:
        try:
            self.tray.notify(f"{form.name} に進化しました！\n{form.description}", title="ドパガキ＆セロガキ 進化！")
        except Exception:
            pass

    def _sync_tray(self, force: bool = False) -> None:
        form = self.state.get_form()
        key = (form.form_id, self.last_result.activity, self.paused)
        self.tray.title = self._make_tray_tooltip()
        if force or key != self._last_tray_key:
            self._last_tray_key = key
            icon_img = render_tray_icon(form.form_id, self.last_result.activity, self.paused, size=64)
            self.tray.icon = icon_img
            try:
                self._win_icon = ImageTk.PhotoImage(icon_img)
                self.root.iconphoto(True, self._win_icon)
            except Exception:
                pass

    # --- UI Rendering ---

    def _render_persona_pills(self, accent: str) -> None:
        for w in self.persona_row.winfo_children():
            w.destroy()

        title = self.state.persona_title or "趣味学習中"
        tk.Label(
            self.persona_row,
            text=f"🏷 {title}",
            font=(FONT_FAMILY, 8, "bold"),
            bg=BG_SUB,
            fg=accent,
            padx=7,
            pady=2,
        ).pack(side="left", padx=(0, 5))

        for h in (self.state.hobbies or ["PC観察"])[:3]:
            tk.Label(
                self.persona_row,
                text=f"#{h}",
                font=(FONT_FAMILY, 7, "bold"),
                bg="#1E293B",
                fg="#CBD5E1",
                padx=6,
                pady=2,
            ).pack(side="left", padx=(0, 4))

    def _update_ui_all(self) -> None:
        form = self.state.get_form()

        if self.paused:
            badge_text, badge_bg, badge_fg = "❚❚ 一時停止", BG_SUB, TEXT_SECONDARY
        else:
            badge_text, badge_bg, badge_fg = {
                "sero": ("● セロ成長中", "#064E3B", "#34D399"),
                "dopa": ("● ドパ暴走中", "#500724", "#F472B6"),
                "neutral": ("● 様子見中", BG_SUB, TEXT_SECONDARY),
                "idle": ("● 離席中", BG_SUB, TEXT_MUTED),
            }.get(self.last_result.activity, ("● 監視中", BG_SUB, TEXT_SECONDARY))

        self.status_badge.config(text=badge_text, bg=badge_bg, fg=badge_fg)
        self.pause_btn.config(text="▶ 再開" if self.paused else "❚❚ 停止")
        if self.state.frenemy_enabled:
            self.frenemy_btn.config(text="😈 フレネミー:ON", bg="#451A03", fg="#FBBF24")
        else:
            self.frenemy_btn.config(text="😈 フレネミー:OFF", bg=BG_SUB, fg=TEXT_MUTED)

        self.bubble_accent.config(bg=form.accent_color)
        self.bubble_label.config(text=self.current_dialogue)

        self.name_label.config(text=form.name, fg=form.accent_color)
        self.stage_label.config(text=form.title)
        self.desc_label.config(text=form.description)
        self._render_persona_pills(form.accent_color)

        bal = self.state.balance
        sign = "+" if bal > 0 else ""
        bal_desc = "セロ寄り" if bal >= 15 else ("ドパ寄り" if bal <= -15 else "中立")
        self.bal_value_label.config(text=f"{bal_desc} ({sign}{bal:.1f})")
        self._draw_balance_gauge(bal)

        ratio, rem_text = self.state.get_next_stage_progress()
        self.evo_rem_label.config(text=rem_text)
        self._draw_evo_bar(ratio, form.accent_color)

        proc = self.last_result.process_name or "-"
        title = self.last_result.window_title or "(タイトルなし)"
        if len(title) > 34:
            title = title[:33] + "…"
        self.detect_label.config(text=f"[{proc}] {title}\n→ {self.last_result.reason}")

        self.today_sero_label.config(text=f"🌿 セロ: {format_duration(self.state.today_sero_sec)}")
        self.today_dopa_label.config(text=f"⚡ ドパ: {format_duration(self.state.today_dopa_sec)}")
        self._draw_today_bar()
        if self.active_tab == "pet":
            self._draw_stage()

    def _draw_stage(self) -> None:
        c = self.stage_canvas
        c.delete("all")
        w, h = 382, 204
        form = self.state.get_form()

        if form.alignment == "dopa":
            bg = "#130726" if form.stage >= 4 else "#1E0B36"
            c.configure(bg=bg, highlightbackground="#EC4899")
            # Perspective cyber horizon & neon grid
            horizon = 132
            c.create_rectangle(0, horizon, w, h, fill="#240B42", outline="")
            for i in range(-6, 7):
                c.create_line(w // 2 + i * 24, horizon, w // 2 + i * 74, h, fill="#581C87", width=1)
            for gy in (144, 158, 176, 196):
                c.create_line(0, gy, w, gy, fill="#7E22CE", width=1)
            c.create_line(0, horizon, w, horizon, fill="#F472B6", width=2)
            # Neon synth sun
            c.create_oval(w // 2 - 42, 46, w // 2 + 42, 130, fill="#831843", outline="#EC4899", width=2)
            for sy in (78, 92, 106, 118):
                c.create_line(w // 2 - 44, sy, w // 2 + 44, sy, fill=bg, width=3)
            # Flickering cyber sparks
            for i in range(7):
                sx = (i * 59 + self.anim_tick * 11) % (w - 20) + 10
                sy = 16 + ((i * 31) % 92)
                col = "#22D3EE" if (i + self.anim_tick) % 2 == 0 else "#F472B6"
                sym = "⚡" if i % 3 == 0 else "✦"
                c.create_text(sx, sy, text=sym, fill=col, font=(FONT_FAMILY, 9, "bold"))
        elif form.alignment == "sero":
            c.configure(bg="#0C2D36", highlightbackground="#10B981")
            # Peaceful twilight/morning botanical glow
            c.create_oval(292, 18, 344, 70, fill="#FDE047", outline="#FACC15", width=2)
            # Drifting clouds
            cx1 = (self.anim_tick * 2) % (w + 80) - 40
            cx2 = (self.anim_tick * 1 + 190) % (w + 80) - 40
            c.create_oval(cx1, 28, cx1 + 54, 48, fill="#164E63", outline="")
            c.create_oval(cx2, 46, cx2 + 44, 62, fill="#155E75", outline="")
            # Rolling green hills
            c.create_oval(-60, 134, 442, 260, fill="#065F46", outline="#10B981", width=2)
            c.create_oval(60, 152, 450, 270, fill="#047857", outline="#34D399", width=1)
            for i in range(5):
                sx = 34 + i * 78
                sy = 34 + int(math.sin(self.anim_tick * 0.5 + i) * 6)
                c.create_text(sx, sy, text="✧", fill="#6EE7B7", font=(FONT_FAMILY, 10))
        else:
            c.configure(bg="#131C31", highlightbackground="#38BDF8")
            c.create_rectangle(0, 146, w, h, fill="#1B263B", outline="")
            c.create_line(0, 146, w, 146, fill="#38BDF8", width=1)
            for i in range(5):
                sx = 40 + i * 76
                sy = 26 + ((i * 19) % 60)
                c.create_text(sx, sy, text="·", fill="#64748B", font=(FONT_FAMILY, 14))

        # Ground shadow
        c.create_oval(138, 162, 244, 178, fill="#020617", outline="", stipple="gray50")

        # Character sprite
        frame = self.anim_tick % 2
        sprite_img = render_sprite(form.form_id, frame=frame, scale=8)
        self._sprite_photo = ImageTk.PhotoImage(sprite_img)
        dx = (-3 if frame == 0 else 3) if form.alignment == "dopa" else 0
        dy = (-6 if frame == 0 else 0) if form.alignment == "dopa" else (-3 if frame == 0 else 1)
        c.create_image(w // 2 + dx, 112 + dy, image=self._sprite_photo)

        # Heart effect when petted
        if self.pet_heart_ticks > 0:
            hy = 42 - (6 - self.pet_heart_ticks) * 4
            c.create_text(w // 2 + 54, hy, text="♥", fill="#F43F5E", font=(FONT_FAMILY, 16, "bold"))
            c.create_text(w // 2 - 54, hy + 8, text="♪", fill="#FDE047", font=(FONT_FAMILY, 14, "bold"))

        c.create_text(w - 10, h - 10, text="クリックでなでる", anchor="se", fill="#94A3B8", font=(FONT_FAMILY, 8))

    def _draw_balance_gauge(self, balance: float) -> None:
        c = self.balance_canvas
        c.delete("all")
        w, h = 352, 16
        mid = w / 2
        c.create_rectangle(0, 4, w, h - 4, fill=BG_SUB, outline="")
        clamped = max(-100.0, min(100.0, balance))
        px = mid + (clamped / 100.0) * mid
        if clamped > 0:
            c.create_rectangle(mid, 4, px, h - 4, fill="#10B981", outline="")
        elif clamped < 0:
            c.create_rectangle(px, 4, mid, h - 4, fill="#EC4899", outline="")
        c.create_line(mid, 1, mid, h - 1, fill="#94A3B8", width=2)
        c.create_oval(px - 6, 2, px + 6, h - 2, fill="#F8FAFC", outline="#0B1120", width=2)

    def _draw_evo_bar(self, ratio: float, color: str) -> None:
        c = self.evo_canvas
        c.delete("all")
        w, h = 352, 10
        c.create_rectangle(0, 1, w, h - 1, fill=BG_SUB, outline="")
        fill_w = max(0, min(w, int(w * ratio)))
        if fill_w > 0:
            c.create_rectangle(0, 1, fill_w, h - 1, fill=color, outline="")

    def _draw_today_bar(self) -> None:
        c = self.today_bar
        c.delete("all")
        w, h = 352, 8
        total = self.state.today_sero_sec + self.state.today_dopa_sec
        c.create_rectangle(0, 0, w, h, fill=BG_SUB, outline="")
        if total > 0:
            sero_w = int(w * (self.state.today_sero_sec / total))
            if sero_w > 0:
                c.create_rectangle(0, 0, sero_w, h, fill="#10B981", outline="")
            if sero_w < w:
                c.create_rectangle(sero_w, 0, w, h, fill="#EC4899", outline="")

    def run(self) -> None:
        self.root.mainloop()
