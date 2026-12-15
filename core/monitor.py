"""Windows active window monitor and Sero/Dopa activity classifier."""

from __future__ import annotations

import ctypes
from ctypes import wintypes
from dataclasses import dataclass
import os
from typing import Literal

ActivityType = Literal["sero", "dopa", "neutral", "idle"]


@dataclass
class WindowInfo:
    process_name: str
    window_title: str
    idle_seconds: float


@dataclass
class ClassificationResult:
    activity: ActivityType
    reason: str
    process_name: str
    window_title: str


# Default rules: Dopa is checked BEFORE Sero so that e.g. YouTube inside Chrome
# is classified as Dopa rather than neutral/Sero.
DEFAULT_DOPA_PROCESSES: list[str] = [
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "valorant.exe",
    "valorant-win64-shipping.exe",
    "r5apex.exe",
    "genshinimpact.exe",
    "starrail.exe",
    "zenlesszonezero.exe",
    "minecraft.exe",
    "minecraft.windows.exe",
    "fortniteclient-win64-shipping.exe",
    "league of legends.exe",
    "leagueclientux.exe",
    "vrchat.exe",
    "overwatch.exe",
    "osu!.exe",
    "eldenring.exe",
    "cyberpunk2077.exe",
    "palworld-win64-shipping.exe",
    "robloxplayerbeta.exe",
    "hl2.exe",
    "cs2.exe",
    "dota2.exe",
    "streetfighter6.exe",
    "monsterhunterworld.exe",
    "monsterhunterrise.exe",
    "monsterhunterwilds.exe",
    "ffxiv_dx11.exe",
    "gta5.exe",
    "terraria.exe",
    "stardew valley.exe",
    "balatro.exe",
    "factorio.exe",
    "satisfactory.exe",
    "hades.exe",
    "hades2.exe",
    "hollow_knight.exe",
    "celeste.exe",
    "umamusume.exe",
    "bluearchive.exe",
    "gbf.exe",
]

DEFAULT_DOPA_KEYWORDS: list[str] = [
    "youtube",
    "shorts",
    "tiktok",
    "twitch",
    "netflix",
    "niconico",
    "ニコニコ",
    "nicovideo",
    "twitter",
    " / x",
    "x.com",
    "instagram",
    "reddit",
    "prime video",
    "abema",
    "tver",
    "dアニメ",
    "disney+",
    "pixiv",
    "steam",
    "minecraft",
    "valorant",
    "apex legends",
    "genshin",
    "原神",
    "fortnite",
    "league of legends",
    "overwatch",
    "roblox",
    "vrchat",
    "ゲーム",
    "ガチャ",
    "切り抜き",
    "配信",
]

DEFAULT_SERO_PROCESSES: list[str] = [
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "antigravity.exe",
    "windsurf.exe",
    "zed.exe",
    "devenv.exe",
    "pycharm64.exe",
    "idea64.exe",
    "webstorm64.exe",
    "rider64.exe",
    "goland64.exe",
    "clion64.exe",
    "phpstorm64.exe",
    "rubymine64.exe",
    "datagrip64.exe",
    "studio64.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "notepad.exe",
    "vim.exe",
    "gvim.exe",
    "nvim.exe",
    "nvim-qt.exe",
    "emacs.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "obsidian.exe",
    "notion.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "onenote.exe",
    "anki.exe",
    "figma.exe",
    "blender.exe",
    "postman.exe",
    "docker desktop.exe",
    "sakura.exe",
    "hidemaru.exe",
]

DEFAULT_SERO_KEYWORDS: list[str] = [
    "google",
    "google 検索",
    "google search",
    "google ドキュメント",
    "google docs",
    "google スプレッドシート",
    "google sheets",
    "google スライド",
    "google drive",
    "google scholar",
    "github",
    "gitlab",
    "stack overflow",
    "mdn web docs",
    "qiita",
    "zenn",
    "wikipedia",
    "chatgpt",
    "claude",
    "gemini",
    "notion",
    "obsidian",
    "visual studio",
    "vs code",
    "localhost",
    "127.0.0.1",
    "documentation",
    "docs",
    "python",
    "typescript",
    "javascript",
    "rust",
    "論文",
    "勉強",
    "リファレンス",
]

# Win32 API setup
user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32

PROCESS_QUERY_LIMITED_INFORMATION = 0x1000


class LASTINPUTINFO(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.UINT),
        ("dwTime", wintypes.DWORD),
    ]


def get_idle_seconds() -> float:
    """Return seconds since last keyboard or mouse input on Windows."""
    lii = LASTINPUTINFO()
    lii.cbSize = ctypes.sizeof(LASTINPUTINFO)
    if not user32.GetLastInputInfo(ctypes.byref(lii)):
        return 0.0
    tick_count = kernel32.GetTickCount()
    # Handle 32-bit wrap-around safely
    elapsed_ms = (tick_count - lii.dwTime) & 0xFFFFFFFF
    return elapsed_ms / 1000.0


def get_active_window_info() -> WindowInfo:
    """Get the currently focused window's process name, title, and idle time."""
    idle = get_idle_seconds()
    hwnd = user32.GetForegroundWindow()
    if not hwnd:
        return WindowInfo(process_name="", window_title="", idle_seconds=idle)

    # Window title
    length = user32.GetWindowTextLengthW(hwnd)
    title = ""
    if length > 0:
        buf = ctypes.create_unicode_buffer(length + 1)
        user32.GetWindowTextW(hwnd, buf, length + 1)
        title = buf.value

    # Process ID -> executable name
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    proc_name = ""
    if pid.value:
        h_proc = kernel32.OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION, False, pid.value
        )
        if h_proc:
            try:
                buf_size = wintypes.DWORD(1024)
                exe_buf = ctypes.create_unicode_buffer(1024)
                if kernel32.QueryFullProcessImageNameW(
                    h_proc, 0, exe_buf, ctypes.byref(buf_size)
                ):
                    proc_name = os.path.basename(exe_buf.value)
            finally:
                kernel32.CloseHandle(h_proc)

    return WindowInfo(process_name=proc_name, window_title=title, idle_seconds=idle)


def classify_window(
    info: WindowInfo,
    *,
    dopa_processes: list[str] | None = None,
    dopa_keywords: list[str] | None = None,
    sero_processes: list[str] | None = None,
    sero_keywords: list[str] | None = None,
    idle_threshold_sec: float = 90.0,
) -> ClassificationResult:
    """Classify the current window as sero, dopa, neutral, or idle."""
    if info.idle_seconds >= idle_threshold_sec:
        return ClassificationResult(
            activity="idle",
            reason=f"離席・放置中 ({int(info.idle_seconds)}秒操作なし)",
            process_name=info.process_name,
            window_title=info.window_title,
        )

    proc_l = info.process_name.lower().strip()
    title_l = info.window_title.lower().strip()

    if not proc_l and not title_l:
        return ClassificationResult(
            activity="neutral",
            reason="アクティブウィンドウなし",
            process_name=info.process_name,
            window_title=info.window_title,
        )

    # Ignore our own pet window so checking the pet doesn't skew stats
    if "ドパガキ" in info.window_title and "セロガキ" in info.window_title:
        return ClassificationResult(
            activity="neutral",
            reason="育成画面を見ている",
            process_name=info.process_name,
            window_title=info.window_title,
        )

    d_procs = [p.lower().strip() for p in (dopa_processes or DEFAULT_DOPA_PROCESSES) if p.strip()]
    d_keys = [k.lower().strip() for k in (dopa_keywords or DEFAULT_DOPA_KEYWORDS) if k.strip()]
    s_procs = [p.lower().strip() for p in (sero_processes or DEFAULT_SERO_PROCESSES) if p.strip()]
    s_keys = [k.lower().strip() for k in (sero_keywords or DEFAULT_SERO_KEYWORDS) if k.strip()]

    # 1. Check Dopa processes
    for p in d_procs:
        if proc_l == p or (len(p) >= 4 and p in proc_l):
            return ClassificationResult(
                activity="dopa",
                reason=f"ゲーム/娯楽アプリ ({info.process_name})",
                process_name=info.process_name,
                window_title=info.window_title,
            )

    # 2. Check Dopa keywords in window title (takes priority over browser/Google)
    for k in d_keys:
        if k in title_l:
            return ClassificationResult(
                activity="dopa",
                reason=f"誘惑キーワード検知 ({k})",
                process_name=info.process_name,
                window_title=info.window_title,
            )

    # 3. Check Sero processes (editors, terminals, office, note apps)
    for p in s_procs:
        if proc_l == p or (len(p) >= 4 and p in proc_l):
            return ClassificationResult(
                activity="sero",
                reason=f"エディター/作業アプリ ({info.process_name})",
                process_name=info.process_name,
                window_title=info.window_title,
            )

    # 4. Check Sero keywords in window title (Google, GitHub, docs, etc.)
    for k in s_keys:
        if k in title_l:
            return ClassificationResult(
                activity="sero",
                reason=f"集中/調べもの検知 ({k})",
                process_name=info.process_name,
                window_title=info.window_title,
            )

    return ClassificationResult(
        activity="neutral",
        reason="その他（様子見）",
        process_name=info.process_name,
        window_title=info.window_title,
    )
