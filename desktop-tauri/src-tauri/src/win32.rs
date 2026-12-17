//! Windows Win32 API helpers for active window monitoring and idle detection.
//!
//! 前は「フレネミー」用に、タブを閉じる（Ctrl+W を送る）・ウィンドウを最小化する・
//! URL を勝手に開く関数もここにあったが、「勝手に閉じる・勝手に開かない」という方針に反するので消した。
//! 消しておけば、あとからうっかり呼び戻されることもない。
//! ここに残すのは「前に出ているウィンドウを読む」と「最後に操作してからの秒数」だけ。

use std::path::Path;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
};

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub process_name: String,
    pub window_title: String,
    pub idle_seconds: f64,
}

const BROWSER_PROCESSES: &[&str] = &[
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
];

pub fn is_browser_process(proc_name: &str) -> bool {
    let lower = proc_name.trim().to_ascii_lowercase();
    BROWSER_PROCESSES.iter().any(|b| *b == lower)
}

pub fn get_idle_seconds() -> f64 {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if !GetLastInputInfo(&mut lii).as_bool() {
            return 0.0;
        }
        let tick = GetTickCount();
        let elapsed_ms = tick.wrapping_sub(lii.dwTime);
        (elapsed_ms as f64) / 1000.0
    }
}

fn get_window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

fn get_process_name(hwnd: HWND) -> String {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string()
    }
}

pub fn get_active_window_info() -> WindowInfo {
    let idle_seconds = get_idle_seconds();
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return WindowInfo {
                hwnd: 0,
                process_name: String::new(),
                window_title: String::new(),
                idle_seconds,
            };
        }
        WindowInfo {
            hwnd: hwnd.0 as isize,
            process_name: get_process_name(hwnd),
            window_title: get_window_title(hwnd),
            idle_seconds,
        }
    }
}
