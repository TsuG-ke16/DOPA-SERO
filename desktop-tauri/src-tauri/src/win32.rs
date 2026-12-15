//! Windows Win32 API helpers for active window monitoring, idle detection, and safe frenemy actions.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, keybd_event, KEYEVENTF_KEYUP, LASTINPUTINFO, VK_CONTROL, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, ShowWindow,
    SW_MINIMIZE,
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

unsafe extern "system" fn enum_browser_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let proc_name = get_process_name(hwnd);
    if is_browser_process(&proc_name) {
        let slot = &mut *(lparam.0 as *mut isize);
        *slot = hwnd.0 as isize;
        return BOOL(0);
    }
    BOOL(1)
}

pub fn find_visible_browser_hwnd() -> isize {
    let mut found: isize = 0;
    unsafe {
        let _ = EnumWindows(Some(enum_browser_cb), LPARAM((&mut found as *mut isize) as isize));
    }
    found
}

unsafe extern "system" fn enum_non_pet_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let title = get_window_title(hwnd);
    if title.is_empty() || (title.contains("ドパガキ") && title.contains("セロガキ")) {
        return BOOL(1);
    }
    if title == "Program Manager" || title == "Settings" {
        return BOOL(1);
    }
    let slot = &mut *(lparam.0 as *mut isize);
    *slot = hwnd.0 as isize;
    BOOL(0)
}

pub fn find_visible_non_pet_hwnd() -> isize {
    let mut found: isize = 0;
    unsafe {
        let _ = EnumWindows(Some(enum_non_pet_cb), LPARAM((&mut found as *mut isize) as isize));
    }
    found
}

pub fn close_browser_tab(expected_hwnd: isize) -> bool {
    let mut target = expected_hwnd;
    unsafe {
        if target == 0 {
            let fg = GetForegroundWindow();
            if !fg.0.is_null() && is_browser_process(&get_process_name(fg)) {
                target = fg.0 as isize;
            } else {
                target = find_visible_browser_hwnd();
            }
        }
        if target == 0 {
            return false;
        }
        let hwnd = HWND(target as *mut _);
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg.0 != hwnd.0 {
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(80));
        }
        keybd_event(VK_CONTROL.0 as u8, 0, Default::default(), 0);
        keybd_event(VK_W.0 as u8, 0, Default::default(), 0);
        thread::sleep(Duration::from_millis(30));
        keybd_event(VK_W.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        true
    }
}

pub fn minimize_window(expected_hwnd: isize) -> bool {
    let mut target = expected_hwnd;
    unsafe {
        if target == 0 {
            let fg = GetForegroundWindow();
            let title = if fg.0.is_null() {
                String::new()
            } else {
                get_window_title(fg)
            };
            if !fg.0.is_null() && !(title.contains("ドパガキ") && title.contains("セロガキ")) {
                target = fg.0 as isize;
            } else {
                target = find_visible_non_pet_hwnd();
            }
        }
        if target == 0 {
            return false;
        }
        let hwnd = HWND(target as *mut _);
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
        true
    }
}

pub fn open_url(url: &str) -> bool {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}
