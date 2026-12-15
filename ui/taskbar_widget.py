"""Taskbar Hero style persistent widget and speech bubble."""

from __future__ import annotations

import math
import random
import tkinter as tk
from typing import TYPE_CHECKING

from PIL import ImageTk

from core.pixel_art import render_sprite
from ui.win32_utils import (
    apply_toolwindow_style,
    get_taskbar_rect,
    keep_topmost_no_activate,
)

if TYPE_CHECKING:
    from ui.app_controller import DopaSeroApp

FONT_FAMILY = "Yu Gothic UI"


class TaskbarSpeechBubble(tk.Toplevel):
    """Styled speech bubble popping up directly above the taskbar character."""

    BUBBLE_W = 264

    def __init__(
        self,
        app: DopaSeroApp,
        text: str,
        accent_color: str = "#EC4899",
        duration_ms: int = 4200,
    ) -> None:
        super().__init__(app.root)
        self.app = app
        self._close_after_id: str | None = None
        self._icon_photo: ImageTk.PhotoImage | None = None
        self.title("ドパガキ＆セロガキ 吹き出し")
        self.overrideredirect(True)
        self.attributes("-topmost", True)
        self.configure(bg=accent_color)

        self.inner = tk.Frame(self, bg="#0B1120", padx=10, pady=8)
        self.inner.pack(fill="both", expand=True, padx=2, pady=2)

        top_row = tk.Frame(self.inner, bg="#0B1120")
        top_row.pack(fill="x", pady=(0, 4))

        self.icon_label = tk.Label(top_row, bg="#0B1120")
        self.icon_label.pack(side="left", padx=(0, 6))

        self.speaker_label = tk.Label(
            top_row,
            text="",
            font=(FONT_FAMILY, 8, "bold"),
            bg="#0B1120",
            fg=accent_color,
            anchor="w",
        )
        self.speaker_label.pack(side="left", fill="x", expand=True)

        self.label = tk.Label(
            self.inner,
            text=text,
            font=(FONT_FAMILY, 9),
            bg="#0B1120",
            fg="#F1F5F9",
            wraplength=self.BUBBLE_W - 28,
            justify="left",
            anchor="w",
        )
        self.label.pack(fill="x")

        self.update_content(text, accent_color, duration_ms)
        apply_toolwindow_style(self)
        keep_topmost_no_activate(self)

    def update_content(
        self,
        text: str,
        accent_color: str = "#EC4899",
        duration_ms: int = 4200,
    ) -> None:
        form = self.app.state.get_form()
        mini = render_sprite(form.form_id, frame=0, scale=1).resize((20, 20))
        self._icon_photo = ImageTk.PhotoImage(mini)
        self.icon_label.config(image=self._icon_photo)
        speaker = self.app.state.persona_title or form.name
        self.speaker_label.config(text=speaker, fg=accent_color)

        self.configure(bg=accent_color)
        self.label.config(text=text)
        self.update_idletasks()
        req_h = max(52, self.winfo_reqheight())
        wx, wy = self.app.taskbar_widget.get_anchor_xy()
        sw = self.winfo_screenwidth()
        x = wx + (TaskbarWidget.WIDGET_W - self.BUBBLE_W) // 2
        x = max(8, min(sw - self.BUBBLE_W - 8, x))
        y = max(8, wy - req_h - 6)
        self.geometry(f"{self.BUBBLE_W}x{req_h}+{x}+{y}")
        self.deiconify()
        keep_topmost_no_activate(self)

        if self._close_after_id is not None:
            try:
                self.after_cancel(self._close_after_id)
            except Exception:
                pass
        self._close_after_id = self.after(duration_ms, self.hide)

    def hide(self) -> None:
        self._close_after_id = None
        try:
            self.withdraw()
        except Exception:
            pass


class TaskbarWidget(tk.Toplevel):
    """Taskbar Hero style compact bar sitting right on top of the Windows taskbar."""

    WIDGET_W = 240
    STAGE_W = 126

    def __init__(self, app: DopaSeroApp) -> None:
        super().__init__(app.root)
        self.app = app
        self.title("ドパガキ＆セロガキ タスクバー")
        self.overrideredirect(True)
        self.attributes("-topmost", True)
        self.configure(bg="#0F172A")

        tb_l, tb_t, tb_r, tb_b = get_taskbar_rect()
        tb_h = max(36, tb_b - tb_t)
        self.widget_h = 48 if self.app.state.dock_mode == "above" else max(36, min(48, tb_h - 4))

        self.char_x = float(self.STAGE_W // 2)
        self.char_dir = 1
        self.walk_pause = 0
        self.frame_tick = 0
        self._mini_photo: ImageTk.PhotoImage | None = None

        self._drag_start_x = 0
        self._win_start_x = 0
        self._dragged = False

        self.canvas = tk.Canvas(
            self,
            width=self.WIDGET_W,
            height=self.widget_h,
            bg="#0F172A",
            highlightthickness=0,
            cursor="hand2",
        )
        self.canvas.pack(fill="both", expand=True)

        self.canvas.bind("<ButtonPress-1>", self._on_press)
        self.canvas.bind("<B1-Motion>", self._on_drag)
        self.canvas.bind("<ButtonRelease-1>", self._on_release)
        self.canvas.bind("<Button-3>", self._on_right_click)

        self.menu = tk.Menu(self, tearoff=0)
        self.menu.add_command(label="詳細ウィンドウを開く / 閉じる", command=self.app.toggle_detail_window)
        self.menu.add_command(label="🛠 デバッグモード...", command=self.app.open_debug_dialog)
        self.menu.add_command(label="😏 冷笑してもらう", command=self.app.trigger_reishou)
        self.menu.add_separator()
        self.menu.add_command(label="😈 フレネミー機能 ON / OFF", command=self.app.toggle_frenemy)
        self.menu.add_command(label="🎲 フレネミーお試し発動", command=self.app.trigger_frenemy_test)
        self.menu.add_separator()
        self.menu.add_command(label="配置切替（タスクバー上 ⇄ タスクバー内）", command=self.toggle_dock_mode)
        self.menu.add_command(label="位置をデフォルトに戻す", command=self.reset_position)
        self.menu.add_separator()
        self.menu.add_command(label="監視を一時停止 / 再開", command=self.app.toggle_pause)
        self.menu.add_command(label="判定ルール設定...", command=self.app.open_rules_dialog)
        self.menu.add_separator()
        self.menu.add_command(label="終了", command=self.app.quit_app)

        self.position_on_taskbar()
        self.update_idletasks()
        apply_toolwindow_style(self)
        keep_topmost_no_activate(self)

    def position_on_taskbar(self) -> None:
        tb_l, tb_t, tb_r, tb_b = get_taskbar_rect()
        tb_h = max(36, tb_b - tb_t)
        self.widget_h = 48 if self.app.state.dock_mode == "above" else max(36, min(48, tb_h - 4))
        self.canvas.config(width=self.WIDGET_W, height=self.widget_h)

        default_x = max(tb_l + 12, tb_r - self.WIDGET_W - 24)
        x = self.app.state.widget_x if self.app.state.widget_x is not None else default_x
        x = max(tb_l + 4, min(tb_r - self.WIDGET_W - 4, x))

        if self.app.state.dock_mode == "above":
            y = max(0, tb_t - self.widget_h)
        else:
            y = tb_t + max(0, (tb_h - self.widget_h) // 2)

        self.geometry(f"{self.WIDGET_W}x{self.widget_h}+{x}+{y}")

    def toggle_dock_mode(self) -> None:
        self.app.state.dock_mode = "inside" if self.app.state.dock_mode == "above" else "above"
        self.app.state.save()
        self.position_on_taskbar()
        keep_topmost_no_activate(self)

    def reset_position(self) -> None:
        self.app.state.widget_x = None
        self.app.state.dock_mode = "above"
        self.app.state.save()
        self.position_on_taskbar()
        keep_topmost_no_activate(self)

    def get_anchor_xy(self) -> tuple[int, int]:
        return self.winfo_x(), self.winfo_y()

    def _on_press(self, event) -> None:
        self._drag_start_x = event.x_root
        self._win_start_x = self.winfo_x()
        self._dragged = False

    def _on_drag(self, event) -> None:
        dx = event.x_root - self._drag_start_x
        if abs(dx) >= 5:
            self._dragged = True
        if self._dragged:
            tb_l, _tb_t, tb_r, _tb_b = get_taskbar_rect()
            new_x = max(tb_l + 4, min(tb_r - self.WIDGET_W - 4, self._win_start_x + dx))
            self.geometry(f"{self.WIDGET_W}x{self.widget_h}+{new_x}+{self.winfo_y()}")

    def _on_release(self, _event) -> None:
        if self._dragged:
            self.app.state.widget_x = self.winfo_x()
            self.app.state.save()
        else:
            self.app.toggle_detail_window()

    def _on_right_click(self, event) -> None:
        try:
            self.menu.tk_popup(event.x_root, event.y_root)
        finally:
            self.menu.grab_release()

    def step_animation(self) -> None:
        self.frame_tick += 1
        form = self.app.state.get_form()
        act = self.app.last_result.activity

        if form.form_id == "egg":
            self.char_x = self.STAGE_W / 2
        elif self.app.paused or act == "idle":
            pass
        elif form.alignment == "dopa":
            speed = 4.2 if form.stage >= 3 else 3.0
            self.char_x += self.char_dir * speed
            if self.char_x <= 20:
                self.char_x = 20
                self.char_dir = 1
            elif self.char_x >= self.STAGE_W - 20:
                self.char_x = self.STAGE_W - 20
                self.char_dir = -1
        else:
            if self.walk_pause > 0:
                self.walk_pause -= 1
            else:
                self.char_x += self.char_dir * 1.4
                if self.char_x <= 20:
                    self.char_x = 20
                    self.char_dir = 1
                    self.walk_pause = random.randint(4, 10)
                elif self.char_x >= self.STAGE_W - 20:
                    self.char_x = self.STAGE_W - 20
                    self.char_dir = -1
                    self.walk_pause = random.randint(4, 10)
                elif random.random() < 0.04:
                    self.walk_pause = random.randint(3, 8)

        self.draw()

    def draw(self) -> None:
        c = self.canvas
        c.delete("all")
        w, h = self.WIDGET_W, self.widget_h
        sw = self.STAGE_W
        form = self.app.state.get_form()
        act = self.app.last_result.activity
        paused = self.app.paused

        if paused:
            border_col = "#64748B"
        elif act == "sero":
            border_col = "#10B981"
        elif act == "dopa":
            border_col = "#EC4899"
        else:
            border_col = form.accent_color

        c.create_rectangle(0, 0, w, h, fill="#111827", outline=border_col, width=2)

        if form.alignment == "dopa":
            stage_bg, floor_col, line_col = "#1E0B36", "#4C1D95", "#F472B6"
        elif form.alignment == "sero":
            stage_bg, floor_col, line_col = "#0C2D36", "#065F46", "#34D399"
        else:
            stage_bg, floor_col, line_col = "#1E293B", "#334155", "#64748B"

        c.create_rectangle(2, 2, sw, h - 2, fill=stage_bg, outline="")
        floor_y = h - 9
        c.create_rectangle(2, floor_y, sw, h - 2, fill=floor_col, outline="")
        c.create_line(2, floor_y, sw, floor_y, fill=line_col, width=1)

        if form.alignment == "dopa":
            px = 10 + ((self.frame_tick * 9) % (sw - 20))
            py = 8 + (self.frame_tick % 3) * 4
            c.create_text(px, py, text="⚡", fill="#22D3EE", font=(FONT_FAMILY, 7))
        elif form.alignment == "sero":
            px = 14 + ((self.frame_tick * 3) % (sw - 28))
            py = 9 + int(math.sin(self.frame_tick * 0.5) * 3)
            c.create_text(px, py, text="✦", fill="#6EE7B7", font=(FONT_FAMILY, 7))

        sprite_frame = (self.frame_tick // (1 if form.alignment == "dopa" else 2)) % 2
        flip = self.char_dir < 0 and form.form_id != "egg"
        sprite = render_sprite(form.form_id, frame=sprite_frame, scale=2, flip_x=flip)
        self._mini_photo = ImageTk.PhotoImage(sprite)

        bounce = 0
        if not paused and act != "idle":
            if form.alignment == "dopa":
                bounce = -3 if (self.frame_tick % 2 == 0) else 0
            elif self.walk_pause == 0:
                bounce = -1 if (sprite_frame == 1) else 0

        c.create_image(int(self.char_x), h - 20 + bounce, image=self._mini_photo)
        c.create_line(sw, 2, sw, h - 2, fill="#334155", width=1)

        hx = sw + 7
        hw = w - hx - 6

        dot_col = "#94A3B8" if paused else {
            "sero": "#10B981",
            "dopa": "#EC4899",
            "neutral": "#94A3B8",
            "idle": "#64748B",
        }.get(act, "#94A3B8")
        c.create_oval(hx, 7, hx + 7, 14, fill=dot_col, outline="")
        c.create_text(hx + 11, 10, text=form.name, anchor="w", fill="#F8FAFC", font=(FONT_FAMILY, 8, "bold"))

        bar_y = 22
        c.create_rectangle(hx, bar_y, hx + hw, bar_y + 5, fill="#334155", outline="")
        mid = hx + hw / 2
        bal = max(-100.0, min(100.0, self.app.state.balance))
        bx = mid + (bal / 100.0) * (hw / 2)
        if bal > 0:
            c.create_rectangle(mid, bar_y, bx, bar_y + 5, fill="#10B981", outline="")
        elif bal < 0:
            c.create_rectangle(bx, bar_y, mid, bar_y + 5, fill="#EC4899", outline="")
        c.create_line(mid, bar_y - 1, mid, bar_y + 6, fill="#CBD5E1", width=1)

        if paused:
            status_txt, status_col = "❚❚ 一時停止", "#94A3B8"
        elif act == "sero":
            status_txt, status_col = "🌿 セロ成長中", "#34D399"
        elif act == "dopa":
            status_txt, status_col = "⚡ ドパ暴走中", "#F472B6"
        elif act == "idle":
            status_txt, status_col = "💤 離席中", "#94A3B8"
        else:
            status_txt, status_col = "・ 様子見中", "#CBD5E1"

        c.create_text(hx, h - 9, text=status_txt, anchor="w", fill=status_col, font=(FONT_FAMILY, 7, "bold"))
