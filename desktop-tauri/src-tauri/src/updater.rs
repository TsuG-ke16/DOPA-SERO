//! Automatic update checker and self-updater powered by GitHub Releases.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

const REPO_LATEST_API: &str = "https://api.github.com/repos/TsuG-ke16/DOPA-SERO/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str = "https://github.com/TsuG-ke16/DOPA-SERO/releases/download/";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub download_url: String,
    pub asset_name: String,
    pub release_url: String,
    pub status: String, // "idle" | "checking" | "available" | "up_to_date" | "downloading" | "installing" | "error"
    pub error: String,
}

impl Default for UpdateInfo {
    fn default() -> Self {
        Self {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            available: false,
            download_url: String::new(),
            asset_name: String::new(),
            release_url: "https://github.com/TsuG-ke16/DOPA-SERO/releases".to_string(),
            status: "idle".to_string(),
            error: String::new(),
        }
    }
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let cleaned = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = cleaned.split('.').map(|s| {
        s.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub async fn check_latest_release(client: &reqwest::Client) -> UpdateInfo {
    let mut info = UpdateInfo::default();
    let res = client
        .get(REPO_LATEST_API)
        .header("User-Agent", format!("DOPA-vs-SERO/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .send()
        .await;

    let Ok(resp) = res else {
        info.status = "error".into();
        info.error = "ネットワークエラー".into();
        return info;
    };
    if !resp.status().is_success() {
        info.status = "error".into();
        info.error = format!("HTTP {}", resp.status().as_u16());
        return info;
    }
    let Ok(v) = resp.json::<Value>().await else {
        info.status = "error".into();
        info.error = "レスポンス解析エラー".into();
        return info;
    };

    let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or(CURRENT_VERSION);
    let html_url = v
        .get("html_url")
        .and_then(|x| x.as_str())
        .unwrap_or("https://github.com/TsuG-ke16/DOPA-SERO/releases")
        .to_string();

    info.latest_version = tag.trim_start_matches('v').to_string();
    info.release_url = html_url;

    // Prefer standalone exe for instant in-place replacement, fallback to setup.exe installer
    let mut portable_url = String::new();
    let mut portable_name = String::new();
    let mut setup_url = String::new();
    let mut setup_name = String::new();

    if let Some(assets) = v.get("assets").and_then(|x| x.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            if !url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if lower == "dopa-sero-tauri.exe" || lower == "dopa-vs-sero.exe" {
                portable_url = url.to_string();
                portable_name = name.to_string();
            } else if lower.ends_with("-setup.exe") {
                setup_url = url.to_string();
                setup_name = name.to_string();
            }
        }
    }

    // If running from Program Files, prefer NSIS installer; otherwise prefer fast portable exe swap
    let in_program_files = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.to_ascii_lowercase().contains("program files")))
        .unwrap_or(false);

    if in_program_files && !setup_url.is_empty() {
        info.download_url = setup_url;
        info.asset_name = setup_name;
    } else if !portable_url.is_empty() {
        info.download_url = portable_url;
        info.asset_name = portable_name;
    } else if !setup_url.is_empty() {
        info.download_url = setup_url;
        info.asset_name = setup_name;
    }

    if is_newer_version(tag, CURRENT_VERSION) && !info.download_url.is_empty() {
        info.available = true;
        info.status = "available".into();
    } else {
        info.available = false;
        info.status = "up_to_date".into();
    }
    info
}

pub async fn download_and_install(
    client: &reqwest::Client,
    download_url: &str,
    asset_name: &str,
) -> Result<(), String> {
    if !download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX) {
        return Err("許可されていないダウンロードURLです".into());
    }

    let resp = client
        .get(download_url)
        .header("User-Agent", format!("DOPA-vs-SERO/{CURRENT_VERSION}"))
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("ダウンロード失敗: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("ダウンロードエラー: HTTP {}", resp.status().as_u16()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("読み込み失敗: {e}"))?;
    if bytes.len() < 100_000 {
        return Err("ダウンロードファイルが不正です".into());
    }

    let tmp_dir = std::env::temp_dir().join("dopa_sero_update");
    let _ = fs::create_dir_all(&tmp_dir);
    let safe_name = if asset_name.to_ascii_lowercase().ends_with("-setup.exe") {
        "DOPA-SERO-setup.exe"
    } else {
        "dopa-sero-new.exe"
    };
    let downloaded_path: PathBuf = tmp_dir.join(safe_name);
    fs::write(&downloaded_path, &bytes).map_err(|e| format!("一時ファイル保存失敗: {e}"))?;

    if safe_name.ends_with("-setup.exe") {
        Command::new(&downloaded_path)
            .spawn()
            .map_err(|e| format!("インストーラー起動失敗: {e}"))?;
        std::process::exit(0);
    }

    // Portable in-place self-replacement script
    let current_exe = std::env::current_exe().map_err(|e| format!("実行パス取得失敗: {e}"))?;
    let script_path = tmp_dir.join("apply_update.cmd");
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         move /Y \"{}\" \"{}\"\r\n\
         start \"\" \"{}\"\r\n\
         del \"%~f0\"\r\n",
        downloaded_path.display(),
        current_exe.display(),
        current_exe.display(),
    );
    fs::write(&script_path, script).map_err(|e| format!("更新スクリプト作成失敗: {e}"))?;

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    Command::new("cmd")
        .args(["/C", "start", "", "/MIN", script_path.to_str().unwrap_or("")])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("更新スクリプト起動失敗: {e}"))?;

    std::process::exit(0);
}
