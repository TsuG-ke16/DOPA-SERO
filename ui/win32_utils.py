"""Windows Win32 helpers for DPI awareness, taskbar geometry, and overlay styling."""

from __future__ import annotations

import ctypes
from ctypes import wintypes
import tkinter as tk

GWL_EXSTYLE = -20
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_APPWINDOW = 0x00040000
HWND_TOPMOST = -1
SWP_NOMOVE = 0x0002
SWP_NOSIZE = 0x0001
SWP_NOACTIVATE = 0x0010
GA_ROOT = 2
SPI_GETWORKAREA = 0x0030

user32 = ctypes.windll.user32


def enable_dpi_awareness() -> None:
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(1)
    except Exception:
        pass


def get_taskbar_rect() -> tuple[int, int, int, int]:
    """Return (left, top, right, bottom) of the primary Windows taskbar."""
    sw = user32.GetSystemMetrics(0)
    sh = user32.GetSystemMetrics(1)
    hwnd = user32.FindWindowW("Shell_TrayWnd", None)
    if hwnd:
        rect = wintypes.RECT()
        if user32.GetWindowRect(hwnd, ctypes.byref(rect)):
            if rect.right > rect.left and rect.bottom > rect.top:
                return rect.left, rect.top, rect.right, rect.bottom
    wa = wintypes.RECT()
    if user32.SystemParametersInfoW(SPI_GETWORKAREA, 0, ctypes.byref(wa), 0):
        if wa.bottom < sh:
            return wa.left, wa.bottom, wa.right, sh
    return 0, sh - 48, sw, sh


def get_root_hwnd(widget: tk.Misc) -> int:
    wid = widget.winfo_id()
    root_hwnd = user32.GetAncestor(wid, GA_ROOT)
    return root_hwnd or wid


def apply_toolwindow_style(widget: tk.Misc) -> None:
    """Hide overlay widget from Alt+Tab and taskbar app list."""
    try:
        hwnd = get_root_hwnd(widget)
        style = user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
        style = (style | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW
        user32.SetWindowLongW(hwnd, GWL_EXSTYLE, style)
    except Exception:
        pass


def keep_topmost_no_activate(widget: tk.Misc) -> None:
    """Keep overlay topmost without stealing focus from the user's active app."""
    try:
        hwnd = get_root_hwnd(widget)
        user32.SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    except Exception:
        pass
