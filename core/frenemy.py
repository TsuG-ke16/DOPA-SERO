"""Frenemy actions: meddlesome Serogaki (closes distracting tabs) & mischievous Dopagaki (tempts user)."""

from __future__ import annotations

import ctypes
from ctypes import wintypes
from dataclasses import dataclass
import os
import random
import time
import webbrowser

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000

VK_CONTROL = 0x11
VK_W = 0x57
KEYEVENTF_KEYUP = 0x0002
SW_MINIMIZE = 6

BROWSER_PROCESSES: set[str] = {
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "arc.exe",
    "waterfox.exe",
    "floorp.exe",
}

TEMPTATION_URLS: list[tuple[str, str]] = [
    ("https://www.youtube.com/", "YouTube"),
    ("https://www.youtube.com/shorts", "YouTube Shorts"),
]

HEALTHY_URLS: list[tuple[str, str]] = [
    ("https://www.google.com/", "Google"),
    ("https://www.google.com/search?q=%E7%9B%AE%E3%81%AE%E7%96%B2%E3%82%8C+%E3%82%B9%E3%83%88%E3%83%AC%E3%83%83%E3%83%81", "目の疲れストレッチ検索"),
    ("https://www.google.com/search?q=%E3%82%BB%E3%83%AD%E3%83%88%E3%83%8B%E3%83%B3+%E5%A2%97%E3%82%84%E3%81%99+%E6%96%B9%E6%B3%95", "セロトニンを増やす方法"),
]


@dataclass
class FrenemyPlan:
    action_type: str  # "close_tab" | "minimize" | "open_youtube" | "open_google" | "breathing_break" | "yt_sero_calm"
    kind: str  # "sero_meddle" | "dopa_tempt"
    target_hwnd: int
    warning_text: str
    done_text: str
    accent_color: str


def is_browser_process(process_name: str) -> bool:
    return process_name.lower().strip() in BROWSER_PROCESSES


def get_foreground_hwnd() -> int:
    return int(user32.GetForegroundWindow() or 0)


def _get_process_name_for_hwnd(hwnd: int) -> str:
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    if not pid.value:
        return ""
    h_proc = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid.value)
    if not h_proc:
        return ""
    try:
        size = wintypes.DWORD(1024)
        buf = ctypes.create_unicode_buffer(1024)
        if kernel32.QueryFullProcessImageNameW(h_proc, 0, buf, ctypes.byref(size)):
            return os.path.basename(buf.value)
    finally:
        kernel32.CloseHandle(h_proc)
    return ""


def _get_window_title(hwnd: int) -> str:
    length = user32.GetWindowTextLengthW(hwnd)
    if length <= 0:
        return ""
    buf = ctypes.create_unicode_buffer(length + 1)
    user32.GetWindowTextW(hwnd, buf, length + 1)
    return buf.value


def find_visible_browser_hwnd() -> int:
    """Find the top-most visible browser window handle on screen."""
    found: list[int] = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def callback(hwnd, _lparam):
        if not user32.IsWindowVisible(hwnd) or user32.IsIconic(hwnd):
            return True
        proc = _get_process_name_for_hwnd(hwnd)
        if is_browser_process(proc):
            found.append(int(hwnd))
            return False
        return True

    user32.EnumWindows(EnumWindowsProc(callback), 0)
    return found[0] if found else 0


def find_visible_non_pet_hwnd() -> int:
    """Find the top-most visible normal window that is not our own pet app."""
    found: list[int] = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def callback(hwnd, _lparam):
        if not user32.IsWindowVisible(hwnd) or user32.IsIconic(hwnd):
            return True
        title = _get_window_title(hwnd)
        if not title:
            return True
        if "ドパガキ" in title and "セロガキ" in title:
            return True
        if title in ("Program Manager", "Settings"):
            return True
        found.append(int(hwnd))
        return False

    user32.EnumWindows(EnumWindowsProc(callback), 0)
    return found[0] if found else 0


def close_browser_tab(expected_hwnd: int) -> bool:
    """Safely send Ctrl+W to the target browser window (or active/visible browser)."""
    target = expected_hwnd
    if not target:
        fg = get_foreground_hwnd()
        if fg and is_browser_process(_get_process_name_for_hwnd(fg)):
            target = fg
        else:
            target = find_visible_browser_hwnd()
    if not target or not user32.IsWindow(target):
        return False

    fg = get_foreground_hwnd()
    if fg != target:
        user32.SetForegroundWindow(target)
        time.sleep(0.08)

    # Send Ctrl + W
    user32.keybd_event(VK_CONTROL, 0, 0, 0)
    user32.keybd_event(VK_W, 0, 0, 0)
    time.sleep(0.03)
    user32.keybd_event(VK_W, 0, KEYEVENTF_KEYUP, 0)
    user32.keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, 0)
    return True


def minimize_window(hwnd: int) -> bool:
    """Safely minimize the target window (or top non-pet window) without losing unsaved data."""
    target = hwnd
    if not target:
        fg = get_foreground_hwnd()
        fg_title = _get_window_title(fg) if fg else ""
        if fg and not ("ドパガキ" in fg_title and "セロガキ" in fg_title):
            target = fg
        else:
            target = find_visible_non_pet_hwnd()
    if not target or not user32.IsWindow(target):
        return False
    user32.ShowWindow(target, SW_MINIMIZE)
    return True


def make_manual_frenemy_plan(action_type: str, kind: str = "sero_meddle") -> FrenemyPlan:
    """Build a FrenemyPlan for explicit debug triggering (resolves target window dynamically)."""
    if action_type == "close_tab":
        return FrenemyPlan(
            action_type="close_tab",
            kind="sero_meddle",
            target_hwnd=0,
            warning_text="【デバッグ】おせっかい発動！\nブラウザのタブを勝手に閉じるよ！",
            done_text="ブラウザのタブを閉じといたよ！",
            accent_color="#10B981",
        )
    if action_type == "open_google":
        return FrenemyPlan(
            action_type="open_google",
            kind="sero_meddle",
            target_hwnd=0,
            warning_text="【デバッグ】健全化タイム！\n勝手に Google を開いちゃうよ！",
            done_text="🌿 勝手に Google を開いといたよ！",
            accent_color="#10B981",
        )
    if action_type == "breathing_break":
        return FrenemyPlan(
            action_type="breathing_break",
            kind="sero_meddle",
            target_hwnd=0,
            warning_text="【デバッグ】強制リラックス！\n5秒間いっしょに深呼吸するよ〜！",
            done_text="🌿 ふぅ〜…深呼吸タイム発動！",
            accent_color="#10B981",
        )
    if action_type == "yt_sero_calm":
        return FrenemyPlan(
            action_type="yt_sero_calm",
            kind="sero_meddle",
            target_hwnd=0,
            warning_text="【デバッグ】刺激カット発動！\nYouTubeを0.75倍速＆モノクロにするよ！",
            done_text="🌿 YouTubeを0.75倍速＆モノクロにしといたよ〜！",
            accent_color="#10B981",
        )
    if action_type == "minimize":
        if kind == "dopa_tempt":
            return FrenemyPlan(
                action_type="minimize",
                kind="dopa_tempt",
                target_hwnd=0,
                warning_text="【デバッグ】作業ジャマしちゃうぜ！\nウィンドウを勝手に最小化するよ！",
                done_text="ガハハ！ウィンドウたたんでやったぜ！",
                accent_color="#EC4899",
            )
        return FrenemyPlan(
            action_type="minimize",
            kind="sero_meddle",
            target_hwnd=0,
            warning_text="【デバッグ】遊びすぎ注意！\nウィンドウを勝手に最小化するよ！",
            done_text="ウィンドウを最小化しといたよ！",
            accent_color="#10B981",
        )
    return FrenemyPlan(
        action_type="open_youtube",
        kind="dopa_tempt",
        target_hwnd=0,
        warning_text="【デバッグ】悪友の誘惑！\n勝手に YouTube 開いちゃうぜ！！",
        done_text="へへっ、勝手に YouTube 開いてやったぜ！",
        accent_color="#EC4899",
    )


def open_temptation_site() -> str:
    url, label = random.choice(TEMPTATION_URLS)
    webbrowser.open(url)
    return label


def open_healthy_site() -> str:
    url, label = random.choice(HEALTHY_URLS)
    webbrowser.open(url)
    return label


def execute_frenemy_plan(plan: FrenemyPlan) -> tuple[bool, str]:
    """Execute the planned frenemy action and return (succeeded, message)."""
    if plan.action_type == "close_tab":
        ok = close_browser_tab(plan.target_hwnd)
        return ok, plan.done_text if ok else "あれ、もうタブ閉じたんだ！えらいね！"
    if plan.action_type == "minimize":
        ok = minimize_window(plan.target_hwnd)
        return ok, plan.done_text if ok else "おっ、もう画面しまってたか！"
    if plan.action_type == "open_youtube":
        label = open_temptation_site()
        return True, f"へへっ、勝手に {label} 開いてやったぜ！"
    if plan.action_type == "open_google":
        label = open_healthy_site()
        return True, f"🌿 勝手に「{label}」を開いといたよ！健全にいこうね！"
    if plan.action_type in ("breathing_break", "yt_sero_calm"):
        return True, plan.done_text
    return False, "不発だった…"


def decide_frenemy_plan(
    *,
    alignment: str,
    activity: str,
    process_name: str,
    target_hwnd: int,
    force: bool = False,
) -> FrenemyPlan | None:
    """Decide whether to trigger a frenemy action based on character alignment & user activity."""
    # 1. User is doing Dopa activity -> Sero (or neutral) meddles with varied pranks!
    if activity == "dopa" and (alignment in ("sero", "neutral") or force):
        roll = random.random()
        if is_browser_process(process_name) and target_hwnd:
            if roll < 0.35:
                return FrenemyPlan(
                    action_type="close_tab",
                    kind="sero_meddle",
                    target_hwnd=target_hwnd,
                    warning_text="おせっかい発動！\n誘惑タブ、勝手に閉じるからね！",
                    done_text="タブ閉じといたよ！さあ深呼吸して作業に戻ろ！",
                    accent_color="#10B981",
                )
            if roll < 0.62:
                return FrenemyPlan(
                    action_type="yt_sero_calm",
                    kind="sero_meddle",
                    target_hwnd=target_hwnd,
                    warning_text="刺激が強すぎるよ！\n動画を0.75倍速＆モノクロにしちゃうね！",
                    done_text="🌿 0.75倍速＆モノクロにしといたよ！落ち着いて観よ〜",
                    accent_color="#10B981",
                )
            if roll < 0.82:
                return FrenemyPlan(
                    action_type="breathing_break",
                    kind="sero_meddle",
                    target_hwnd=target_hwnd,
                    warning_text="画面見すぎ注意！\n5秒だけ強制深呼吸タイムにするよ〜！",
                    done_text="🌿 ふぅ〜…深呼吸タイム！肩の力ぬいてね",
                    accent_color="#10B981",
                )
            return FrenemyPlan(
                action_type="open_google",
                kind="sero_meddle",
                target_hwnd=target_hwnd,
                warning_text="動画ばっか見ないで！\n勝手に Google を開いちゃうからね！",
                done_text="🌿 勝手に Google を開いといたよ！調べものしよ？",
                accent_color="#10B981",
            )
        if target_hwnd:
            if roll < 0.55:
                return FrenemyPlan(
                    action_type="minimize",
                    kind="sero_meddle",
                    target_hwnd=target_hwnd,
                    warning_text="遊びすぎ注意報！\n画面を勝手に最小化するよ〜！",
                    done_text="画面しまっておいたよ！少し休憩しよ？",
                    accent_color="#10B981",
                )
            return FrenemyPlan(
                action_type="breathing_break",
                kind="sero_meddle",
                target_hwnd=target_hwnd,
                warning_text="ゲーム集中しすぎ！\n5秒だけ強制深呼吸タイムだよ〜！",
                done_text="🌿 ふぅ〜…深呼吸タイム！目も休めようね",
                accent_color="#10B981",
            )

    # 2. User is doing Sero work while pet is Dopagaki -> Dopagaki tempts / interrupts!
    if activity == "sero" and alignment == "dopa":
        if random.random() < 0.65 or not target_hwnd:
            return FrenemyPlan(
                action_type="open_youtube",
                kind="dopa_tempt",
                target_hwnd=target_hwnd,
                warning_text="まじめ作業ダルくね！？\n勝手にYouTube開いちゃうぜ！！",
                done_text="へへっ、勝手にYouTube開いてやったぜ！",
                accent_color="#EC4899",
            )
        return FrenemyPlan(
            action_type="minimize",
            kind="dopa_tempt",
            target_hwnd=target_hwnd,
            warning_text="作業ばっかしてんなよ〜！\nエディター勝手にたたむぜ！！",
            done_text="ガハハ！作業画面しまってやったぜ！遊ぼうぜ！",
            accent_color="#EC4899",
        )

    # 3. Manual test trigger ("force=True") when currently neutral/sero/etc.
    if force:
        if alignment == "dopa":
            return FrenemyPlan(
                action_type="open_youtube",
                kind="dopa_tempt",
                target_hwnd=target_hwnd,
                warning_text="【お試し】ドパガキの悪だくみ！\n勝手にYouTube開いちゃうぜ！！",
                done_text="へへっ、勝手にYouTube開いてやったぜ！",
                accent_color="#EC4899",
            )
        if is_browser_process(process_name) and target_hwnd:
            return FrenemyPlan(
                action_type="close_tab",
                kind="sero_meddle",
                target_hwnd=target_hwnd,
                warning_text="【お試し】セロガキのおせっかい！\nブラウザのタブを勝手に閉じるよ！",
                done_text="タブ閉じといたよ！スッキリしたね！",
                accent_color="#10B981",
            )
        return FrenemyPlan(
            action_type="open_youtube",
            kind="dopa_tempt",
            target_hwnd=target_hwnd,
            warning_text="【お試し】フレネミー発動！\nYouTubeを勝手に開いちゃうよ！",
            done_text="勝手にYouTube開いちゃった！",
            accent_color="#F59E0B",
        )

    return None
