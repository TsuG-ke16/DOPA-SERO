"""Dialog windows: RulesDialog, FrenemyToast, and DebugDialog."""

from __future__ import annotations

import tkinter as tk
from tkinter import messagebox, ttk
from typing import TYPE_CHECKING

from core.frenemy import FrenemyPlan, execute_frenemy_plan
from core.monitor import (
    DEFAULT_DOPA_KEYWORDS,
    DEFAULT_DOPA_PROCESSES,
    DEFAULT_SERO_KEYWORDS,
    DEFAULT_SERO_PROCESSES,
)
from core.pet_state import FORMS, PetState
from ui.taskbar_widget import TaskbarWidget
from ui.win32_utils import apply_toolwindow_style, keep_topmost_no_activate

if TYPE_CHECKING:
    from ui.app_controller import DopaSeroApp

FONT_FAMILY = "Yu Gothic UI"


class RulesDialog(tk.Toplevel):
    """Dialog to customize Sero / Dopa processes and window title keywords."""

    def __init__(self, parent: tk.Tk, state: PetState, on_save) -> None:
        super().__init__(parent)
        self.title("判定ルール設定 - ドパガキ＆セロガキ")
        self.geometry("560x500")
        self.resizable(True, True)
        self.configure(bg="#F8FAFC")
        self.transient(parent)
        self.grab_set()

        self.state = state
        self.on_save = on_save

        tk.Label(
            self,
            text="判定ルール設定（1行に1つ入力・大文字小文字は区別しません）",
            font=(FONT_FAMILY, 10, "bold"),
            bg="#F8FAFC",
            fg="#1E293B",
            pady=10,
        ).pack(fill="x", padx=14)

        tk.Label(
            self,
            text="※ ドパ判定が先に評価されます（例：ChromeでYouTubeを見るとドパ判定になります）",
            font=(FONT_FAMILY, 9),
            bg="#F8FAFC",
            fg="#64748B",
        ).pack(fill="x", padx=14, pady=(0, 8))

        nb = ttk.Notebook(self)
        nb.pack(fill="both", expand=True, padx=14, pady=4)

        self.txt_dopa_kw = self._add_tab(nb, "ドパ: タイトルキーワード", state.dopa_keywords)
        self.txt_dopa_proc = self._add_tab(nb, "ドパ: アプリ (.exe)", state.dopa_processes)
        self.txt_sero_kw = self._add_tab(nb, "セロ: タイトルキーワード", state.sero_keywords)
        self.txt_sero_proc = self._add_tab(nb, "セロ: アプリ (.exe)", state.sero_processes)

        btn_frame = tk.Frame(self, bg="#F8FAFC", pady=12)
        btn_frame.pack(fill="x", padx=14)

        tk.Button(
            btn_frame,
            text="初期値に戻す",
            font=(FONT_FAMILY, 9),
            bg="#E2E8F0",
            fg="#334155",
            relief="flat",
            padx=12,
            pady=6,
            cursor="hand2",
            command=self._reset_defaults,
        ).pack(side="left")

        tk.Button(
            btn_frame,
            text="キャンセル",
            font=(FONT_FAMILY, 9),
            bg="#E2E8F0",
            fg="#334155",
            relief="flat",
            padx=12,
            pady=6,
            cursor="hand2",
            command=self.destroy,
        ).pack(side="right", padx=(8, 0))

        tk.Button(
            btn_frame,
            text="保存する",
            font=(FONT_FAMILY, 9, "bold"),
            bg="#10B981",
            fg="#FFFFFF",
            relief="flat",
            padx=16,
            pady=6,
            cursor="hand2",
            command=self._save,
        ).pack(side="right")

    def _add_tab(self, nb: ttk.Notebook, label: str, items: list[str]) -> tk.Text:
        frame = tk.Frame(nb, bg="#FFFFFF", padx=8, pady=8)
        nb.add(frame, text=label)
        scroll = tk.Scrollbar(frame)
        scroll.pack(side="right", fill="y")
        text = tk.Text(
            frame,
            font=("Consolas", 10),
            yscrollcommand=scroll.set,
            relief="solid",
            bd=1,
            wrap="none",
        )
        text.pack(fill="both", expand=True)
        scroll.config(command=text.yview)
        text.insert("1.0", "\n".join(items))
        return text

    @staticmethod
    def _parse_lines(widget: tk.Text) -> list[str]:
        return [line.strip() for line in widget.get("1.0", "end").splitlines() if line.strip()]

    def _reset_defaults(self) -> None:
        if not messagebox.askyesno("確認", "判定ルールを初期値に戻しますか？", parent=self):
            return
        for widget, defaults in [
            (self.txt_dopa_kw, DEFAULT_DOPA_KEYWORDS),
            (self.txt_dopa_proc, DEFAULT_DOPA_PROCESSES),
            (self.txt_sero_kw, DEFAULT_SERO_KEYWORDS),
            (self.txt_sero_proc, DEFAULT_SERO_PROCESSES),
        ]:
            widget.delete("1.0", "end")
            widget.insert("1.0", "\n".join(defaults))

    def _save(self) -> None:
        self.state.dopa_keywords = self._parse_lines(self.txt_dopa_kw)
        self.state.dopa_processes = self._parse_lines(self.txt_dopa_proc)
        self.state.sero_keywords = self._parse_lines(self.txt_sero_kw)
        self.state.sero_processes = self._parse_lines(self.txt_sero_proc)
        self.state.save()
        self.on_save()
        self.destroy()


class FrenemyToast(tk.Toplevel):
    """Countdown speech bubble above the taskbar widget before executing a frenemy prank."""

    TOAST_W = 264
    TOAST_H = 114

    def __init__(
        self,
        app: DopaSeroApp,
        plan: FrenemyPlan,
        on_finish,
        countdown_sec: int = 3,
    ) -> None:
        super().__init__(app.root)
        self.app = app
        self.plan = plan
        self.on_finish = on_finish
        self.remaining = max(0, int(countdown_sec))
        self.cancelled = False
        self.executed = False

        self.title("ドパガキ＆セロガキ フレネミー")
        self.overrideredirect(True)
        self.attributes("-topmost", True)
        self.configure(bg=plan.accent_color)

        inner = tk.Frame(self, bg="#0F172A", padx=10, pady=8)
        inner.pack(fill="both", expand=True, padx=2, pady=2)

        header = tk.Frame(inner, bg="#0F172A")
        header.pack(fill="x")

        tag = "🌿 おせっかいフレネミー" if plan.kind == "sero_meddle" else "😈 悪友フレネミー"
        tk.Label(
            header,
            text=tag,
            font=(FONT_FAMILY, 8, "bold"),
            bg="#0F172A",
            fg=plan.accent_color,
        ).pack(side="left")

        self.count_label = tk.Label(
            header,
            text=f"あと {self.remaining} 秒",
            font=(FONT_FAMILY, 8, "bold"),
            bg="#0F172A",
            fg="#FDE047",
        )
        self.count_label.pack(side="right")

        self.msg_label = tk.Label(
            inner,
            text=plan.warning_text,
            font=(FONT_FAMILY, 9, "bold"),
            bg="#0F172A",
            fg="#F8FAFC",
            justify="left",
            anchor="w",
            wraplength=238,
        )
        self.msg_label.pack(fill="x", pady=(4, 6))

        self.cancel_btn = tk.Button(
            inner,
            text="✋ やめて！（阻止する）",
            font=(FONT_FAMILY, 8, "bold"),
            bg="#334155",
            fg="#FFFFFF",
            activebackground="#475569",
            activeforeground="#FFFFFF",
            relief="flat",
            padx=10,
            pady=3,
            cursor="hand2",
            command=self._cancel,
        )
        self.cancel_btn.pack(anchor="e")

        self._position_above_widget()
        self.update_idletasks()
        apply_toolwindow_style(self)
        keep_topmost_no_activate(self)
        self.after(80 if self.remaining <= 0 else 1000, self._tick)

    def _position_above_widget(self) -> None:
        wx, wy = self.app.taskbar_widget.get_anchor_xy()
        sw = self.winfo_screenwidth()
        x = wx + (TaskbarWidget.WIDGET_W - self.TOAST_W) // 2
        x = max(8, min(sw - self.TOAST_W - 8, x))
        y = max(8, wy - self.TOAST_H - 8)
        self.geometry(f"{self.TOAST_W}x{self.TOAST_H}+{x}+{y}")

    def _tick(self) -> None:
        if self.cancelled or self.executed:
            return
        self.remaining -= 1
        if self.remaining > 0:
            self.count_label.config(text=f"あと {self.remaining} 秒")
            keep_topmost_no_activate(self)
            self.after(1000, self._tick)
            return

        self.executed = True
        self.cancel_btn.pack_forget()
        self.count_label.config(text="発動！", fg="#F43F5E")
        if self.plan.action_type == "breathing_break":
            self.app.show_breathing_break()
            ok, done_msg = True, self.plan.done_text
        elif self.plan.action_type == "yt_sero_calm":
            self.app.send_youtube_command("sero_calm")
            ok, done_msg = True, self.plan.done_text
        else:
            ok, done_msg = execute_frenemy_plan(self.plan)
        self.msg_label.config(text=done_msg)
        if ok:
            self.app.state.frenemy_count += 1
            self.app.state.save()
        self.app.submit_adaption_observation(
            frenemy_outcome="executed" if ok else "skipped",
            force=False,
        )
        self.app.current_dialogue = done_msg
        if self.app.root.state() != "withdrawn":
            self.app._update_ui_all()
        keep_topmost_no_activate(self)
        self.after(2600, self._close)

    def _cancel(self) -> None:
        if self.executed or self.cancelled:
            return
        self.cancelled = True
        self.cancel_btn.pack_forget()
        self.count_label.config(text="阻止された！", fg="#94A3B8")
        cancel_msg = (
            "むぅ…今回は見逃してあげる！ちゃんと作業してね？"
            if self.plan.kind == "sero_meddle"
            else "ちぇっ、バレたか〜！次は絶対開いてやるからな！"
        )
        self.msg_label.config(text=cancel_msg)
        self.app.submit_adaption_observation(
            frenemy_outcome="cancelled_by_user",
            force=False,
        )
        self.app.current_dialogue = cancel_msg
        if self.app.root.state() != "withdrawn":
            self.app._update_ui_all()
        self.after(1800, self._close)

    def _close(self) -> None:
        try:
            self.destroy()
        except Exception:
            pass
        self.on_finish()


class BreathingOverlay(tk.Toplevel):
    """Serogaki's wholesome 5-second forced breathing break popup."""

    def __init__(self, app: DopaSeroApp) -> None:
        super().__init__(app.root)
        self.app = app
        self.remaining = 5
        self.title("🌿 セロガキの強制深呼吸タイム")
        self.overrideredirect(True)
        self.attributes("-topmost", True)
        self.configure(bg="#10B981")

        w, h = 340, 178
        sw = self.winfo_screenwidth()
        sh = self.winfo_screenheight()
        self.geometry(f"{w}x{h}+{(sw - w) // 2}+{(sh - h) // 2}")

        inner = tk.Frame(self, bg="#0B1120", padx=18, pady=14)
        inner.pack(fill="both", expand=True, padx=3, pady=3)

        tk.Label(
            inner,
            text="🌿 セロガキのおせっかい深呼吸タイム",
            font=(FONT_FAMILY, 10, "bold"),
            bg="#0B1120",
            fg="#34D399",
        ).pack(pady=(0, 6))

        self.phase_label = tk.Label(
            inner,
            text="ゆっくり息を吸って…… (5秒)",
            font=(FONT_FAMILY, 13, "bold"),
            bg="#0B1120",
            fg="#F8FAFC",
        )
        self.phase_label.pack(pady=(4, 6))

        tk.Label(
            inner,
            text="肩の力を抜いて、少し画面から目を離そうね",
            font=(FONT_FAMILY, 8),
            bg="#0B1120",
            fg="#94A3B8",
        ).pack(pady=(0, 10))

        tk.Button(
            inner,
            text="スキップして閉じる",
            font=(FONT_FAMILY, 8),
            bg="#1E293B",
            fg="#CBD5E1",
            relief="flat",
            padx=12,
            pady=4,
            cursor="hand2",
            command=self.destroy,
        ).pack()

        apply_toolwindow_style(self)
        keep_topmost_no_activate(self)
        self.after(1000, self._tick)

    def _tick(self) -> None:
        if not self.winfo_exists():
            return
        self.remaining -= 1
        if self.remaining <= 0:
            self.destroy()
            return
        msg = (
            f"ゆっくり息を吸って…… ({self.remaining}秒)"
            if self.remaining >= 3
            else f"ふぅ〜っと吐き出して…… ({self.remaining}秒)"
        )
        self.phase_label.config(text=msg)
        self.after(1000, self._tick)


class DebugDialog(tk.Toplevel):
    """Debug panel to freely switch Serogaki/Dopagaki forms and trigger any frenemy action."""

    def __init__(self, app: DopaSeroApp) -> None:
        super().__init__(app.root)
        self.app = app
        self.title("🛠 デバッグモード - ドパガキ＆セロガキ")
        self.geometry("430x815")
        self.resizable(False, False)
        self.configure(bg="#0F172A")
        self.attributes("-topmost", True)

        tk.Label(
            self,
            text="🛠 デバッグモード",
            font=(FONT_FAMILY, 12, "bold"),
            bg="#0F172A",
            fg="#F8FAFC",
            pady=10,
        ).pack(fill="x")

        sec1 = tk.LabelFrame(
            self,
            text=" キャラ形態の選択（即変身） ",
            font=(FONT_FAMILY, 9, "bold"),
            bg="#1E293B",
            fg="#E2E8F0",
            padx=10,
            pady=8,
            bd=1,
            relief="solid",
        )
        sec1.pack(fill="x", padx=14, pady=(0, 10))

        quick_grid = tk.Frame(sec1, bg="#1E293B")
        quick_grid.pack(fill="x", pady=(0, 8))
        quick_grid.columnconfigure(0, weight=1)
        quick_grid.columnconfigure(1, weight=1)

        for idx, (label, fid, color) in enumerate([
            ("🌿 セロガキ", "teen_sero", "#059669"),
            ("⚡ ドパガキ", "teen_dopa", "#DB2777"),
            ("✨ 悟りセロガキ", "final_sero", "#0D9488"),
            ("🔥 限界ドパガキ", "final_dopa", "#A21CAF"),
        ]):
            r, col = divmod(idx, 2)
            tk.Button(
                quick_grid,
                text=label,
                font=(FONT_FAMILY, 9, "bold"),
                bg=color,
                fg="#FFFFFF",
                relief="flat",
                pady=6,
                cursor="hand2",
                command=lambda f=fid: self._select_form(f),
            ).grid(row=r, column=col, sticky="ew", padx=3, pady=3)

        all_row = tk.Frame(sec1, bg="#1E293B")
        all_row.pack(fill="x", pady=(2, 6))
        tk.Label(
            all_row,
            text="全形態から選択:",
            font=(FONT_FAMILY, 8),
            bg="#1E293B",
            fg="#CBD5E1",
        ).pack(side="left")

        self._form_labels = [f"{info.name} ({fid})" for fid, info in FORMS.items()]
        self._form_ids = list(FORMS.keys())
        curr_idx = self._form_ids.index(self.app.state.get_form().form_id)
        self.form_var = tk.StringVar(value=self._form_labels[curr_idx])

        combo = ttk.Combobox(
            all_row,
            textvariable=self.form_var,
            values=self._form_labels,
            state="readonly",
            width=24,
        )
        combo.pack(side="left", padx=6)
        combo.bind("<<ComboboxSelected>>", self._on_combo_select)

        bal_row = tk.Frame(sec1, bg="#1E293B")
        bal_row.pack(fill="x", pady=(4, 0))
        tk.Label(
            bal_row,
            text="バランス (-100ドパ ⇄ +100セロ):",
            font=(FONT_FAMILY, 8),
            bg="#1E293B",
            fg="#CBD5E1",
        ).pack(anchor="w")

        self.bal_scale = tk.Scale(
            bal_row,
            from_=-100,
            to=100,
            orient="horizontal",
            bg="#1E293B",
            fg="#F8FAFC",
            highlightthickness=0,
            troughcolor="#334155",
            command=self._on_balance_slide,
        )
        self.bal_scale.set(int(round(self.app.state.balance)))
        self.bal_scale.pack(fill="x")

        sec2 = tk.LabelFrame(
            self,
            text=" フレネミーアクションを選んで発動 ",
            font=(FONT_FAMILY, 9, "bold"),
            bg="#1E293B",
            fg="#E2E8F0",
            padx=10,
            pady=8,
            bd=1,
            relief="solid",
        )
        sec2.pack(fill="x", padx=14, pady=(0, 10))

        cd_row = tk.Frame(sec2, bg="#1E293B")
        cd_row.pack(fill="x", pady=(0, 8))
        tk.Label(
            cd_row,
            text="発動タイミング:",
            font=(FONT_FAMILY, 8),
            bg="#1E293B",
            fg="#CBD5E1",
        ).pack(side="left")

        self.countdown_var = tk.IntVar(value=3)
        tk.Radiobutton(
            cd_row,
            text="3秒カウントダウン",
            variable=self.countdown_var,
            value=3,
            bg="#1E293B",
            fg="#F8FAFC",
            selectcolor="#0F172A",
            activebackground="#1E293B",
            activeforeground="#F8FAFC",
            font=(FONT_FAMILY, 8),
        ).pack(side="left", padx=(8, 4))
        tk.Radiobutton(
            cd_row,
            text="即発動 (0秒)",
            variable=self.countdown_var,
            value=0,
            bg="#1E293B",
            fg="#FDE047",
            selectcolor="#0F172A",
            activebackground="#1E293B",
            activeforeground="#FDE047",
            font=(FONT_FAMILY, 8, "bold"),
        ).pack(side="left")

        for label, act_type, kind, color in [
            ("🌿 ブラウザのタブを勝手に閉じる (Ctrl+W)", "close_tab", "sero_meddle", "#059669"),
            ("🌿 5秒間の強制深呼吸タイムを発動", "breathing_break", "sero_meddle", "#10B981"),
            ("🌿 勝手に Google / ストレッチ検索を開く", "open_google", "sero_meddle", "#0D9488"),
            ("🌿 ウィンドウを勝手に最小化 (セロおせっかい)", "minimize", "sero_meddle", "#0F766E"),
            ("😈 勝手に YouTube を開く (ドパ誘惑)", "open_youtube", "dopa_tempt", "#DB2777"),
            ("😈 ウィンドウを勝手に最小化 (ドパ邪魔)", "minimize", "dopa_tempt", "#9333EA"),
        ]:
            tk.Button(
                sec2,
                text=label,
                font=(FONT_FAMILY, 8, "bold"),
                bg=color,
                fg="#FFFFFF",
                relief="flat",
                pady=4,
                anchor="w",
                padx=10,
                cursor="hand2",
                command=lambda a=act_type, k=kind: self._trigger_action(a, k),
            ).pack(fill="x", pady=2)

        for label, yt_cmd, color in [
            ("🌿 YouTubeを 0.75倍速＆モノクロ化 (拡張連携)", "sero_calm", "#047857"),
            ("⚡ YouTube動画を勝手に 2倍速にする (拡張連携)", "speed_2x", "#EA580C"),
            ("⚡ Shortsスクロール / おすすめ勝手に再生 (拡張連携)", "scroll_shorts", "#E11D48"),
        ]:
            tk.Button(
                sec2,
                text=label,
                font=(FONT_FAMILY, 8, "bold"),
                bg=color,
                fg="#FFFFFF",
                relief="flat",
                pady=4,
                anchor="w",
                padx=10,
                cursor="hand2",
                command=lambda c=yt_cmd: self.app.send_youtube_command(c),
            ).pack(fill="x", pady=2)

        tk.Label(
            sec2,
            text="※ タブ閉じは開いているブラウザ（Chrome/Edge等）を自動検出して実行します",
            font=(FONT_FAMILY, 7),
            bg="#1E293B",
            fg="#94A3B8",
            wraplength=375,
            justify="left",
        ).pack(fill="x", pady=(4, 0))

        # --- Section 3: Adaption API ---
        sec3 = tk.LabelFrame(
            self,
            text=" 🧠 Adaption API（趣味・言動の動的適応） ",
            font=(FONT_FAMILY, 9, "bold"),
            bg="#1E293B",
            fg="#E2E8F0",
            padx=10,
            pady=6,
            bd=1,
            relief="solid",
        )
        sec3.pack(fill="x", padx=14, pady=(0, 8))

        api_state = (
            f"● API接続準備OK (model: {self.app.adaption.model})"
            if self.app.adaption.enabled
            else "○ ローカルモード（.env に ADAPTION_API_KEY を設定で有効化）"
        )
        tk.Label(
            sec3,
            text=api_state,
            font=(FONT_FAMILY, 8),
            bg="#1E293B",
            fg="#34D399" if self.app.adaption.enabled else "#94A3B8",
            anchor="w",
        ).pack(fill="x", pady=(0, 4))

        btn_row = tk.Frame(sec3, bg="#1E293B")
        btn_row.pack(fill="x")
        btn_row.columnconfigure(0, weight=1)
        btn_row.columnconfigure(1, weight=1)

        tk.Button(
            btn_row,
            text="🧠 趣味・セリフ更新",
            font=(FONT_FAMILY, 8, "bold"),
            bg="#2563EB",
            fg="#FFFFFF",
            relief="flat",
            pady=5,
            cursor="hand2",
            command=lambda: self.app.submit_adaption_observation(force=True),
        ).grid(row=0, column=0, sticky="ew", padx=(0, 3))

        tk.Button(
            btn_row,
            text="😏 今すぐ冷笑してもらう",
            font=(FONT_FAMILY, 8, "bold"),
            bg="#6366F1",
            fg="#FFFFFF",
            relief="flat",
            pady=5,
            cursor="hand2",
            command=self.app.trigger_reishou,
        ).grid(row=0, column=1, sticky="ew", padx=(3, 0))

        tk.Button(
            self,
            text="閉じる",
            font=(FONT_FAMILY, 9),
            bg="#334155",
            fg="#FFFFFF",
            relief="flat",
            padx=18,
            pady=6,
            cursor="hand2",
            command=self.destroy,
        ).pack(pady=(2, 10))

    def _select_form(self, form_id: str) -> None:
        form = self.app.debug_set_form(form_id)
        self.bal_scale.set(int(round(self.app.state.balance)))
        idx = self._form_ids.index(form.form_id)
        self.form_var.set(self._form_labels[idx])

    def _on_combo_select(self, _event=None) -> None:
        idx = self._form_labels.index(self.form_var.get())
        self._select_form(self._form_ids[idx])

    def _on_balance_slide(self, value: str) -> None:
        self.app.state.balance = float(value)
        if self.app.state.total_xp < 200.0:
            self.app.state.total_xp = 1000.0
        self.app.state.save()
        self.app._update_ui_all()
        self.app.taskbar_widget.draw()
        self.app._sync_tray(force=True)
        idx = self._form_ids.index(self.app.state.get_form().form_id)
        self.form_var.set(self._form_labels[idx])

    def _trigger_action(self, action_type: str, kind: str) -> None:
        self.app.debug_trigger_frenemy(
            action_type=action_type,
            kind=kind,
            countdown_sec=self.countdown_var.get(),
        )
