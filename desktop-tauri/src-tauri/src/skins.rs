//! Custom user skins & wearables loader from `<app_data_dir>/skins/`.
//!
//! Supported PNGs (128x128 transparent PNG recommended):
//! - Character body skins:
//!   - `kid.png` (fallback for all 5 looks)
//!   - `dopa_max.png`, `dopa.png`, `neutral.png`, `sero.png`, `sero_max.png` (per-look overrides)
//! - Custom wearables (automatically added to the Closet UI):
//!   - `hat_<name>.png` (head slot)
//!   - `face_<name>.png` (face slot)

use std::collections::HashMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_SKIN_BYTES: u64 = 2 * 1024 * 1024; // 2 MB
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const LOOK_IDS: [&str; 5] = ["dopa_max", "dopa", "neutral", "sero", "sero_max"];

const README_TEXT: &str = "\
DOPA vs SERO カスタムスキン フォルダ
========================================

このフォルダに透過 PNG（おすすめサイズ: 128x128）を入れるだけで、
部屋・デスクトップペット・タスクバーの見た目を自由に変えられます！

【1. キャラ本体の差し替え】
  - kid.png       : 全5段階の見た目をまとめて差し替え
  - dopa_max.png  : ドパ暴走のときだけ差し替え
  - dopa.png      : ドパ寄りのときだけ差し替え
  - neutral.png   : まんなかのときだけ差し替え
  - sero.png      : セロ寄りのときだけ差し替え
  - sero_max.png  : セロ極みのときだけ差し替え

【2. オリジナルきせかえアイテムの追加】
  - hat_名前.png  : 頭（ぼうし）枠に自動追加（例: hat_tako.png）
  - face_名前.png : 顔（めがね等）枠に自動追加（例: face_star2.png）

※ ファイル名は半角英数字・ハイフン(-)・アンダースコア(_)と .png のみ対応です。
※ ファイルを消すか、設定画面でカスタムスキンを OFF にするといつでも元に戻せます。
";

#[derive(Debug, Clone, Serialize)]
pub struct CustomSkinItem {
    pub id: String,
    pub name: String,
    pub slot: &'static str,
    pub file: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScannedSkins {
    pub looks: HashMap<String, String>,
    pub items: Vec<CustomSkinItem>,
}

pub fn skins_dir(settings_dir: &Path) -> PathBuf {
    settings_dir.join("skins")
}

pub fn ensure_skins_dir(settings_dir: &Path) -> PathBuf {
    let dir = skins_dir(settings_dir);
    let _ = fs::create_dir_all(&dir);
    let readme = dir.join("README.txt");
    if !readme.exists() {
        let _ = fs::write(&readme, README_TEXT);
    }
    dir
}

pub fn is_valid_skin_filename(name: &str) -> bool {
    if name.len() < 5 || name.len() > 64 {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".png") {
        return false;
    }
    let stem = &name[..name.len() - 4];
    !stem.is_empty()
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn read_skin_png(settings_dir: &Path, filename: &str) -> Option<Vec<u8>> {
    if !is_valid_skin_filename(filename) {
        return None;
    }
    let path = skins_dir(settings_dir).join(filename);
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SKIN_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    if bytes.len() < 8 || &bytes[..8] != PNG_MAGIC {
        return None;
    }
    Some(bytes)
}

pub fn scan_skins(settings_dir: &Path) -> ScannedSkins {
    let dir = skins_dir(settings_dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return ScannedSkins::default();
    };

    let mut files: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SKIN_BYTES {
                return None;
            }
            let name = e.file_name().to_str()?.to_string();
            if is_valid_skin_filename(&name) {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    files.sort();

    let mut out = ScannedSkins::default();
    let has_fallback_kid = files.iter().find(|f| f.eq_ignore_ascii_case("kid.png")).cloned();

    for look_id in LOOK_IDS {
        let target = format!("{look_id}.png");
        if let Some(exact) = files.iter().find(|f| f.eq_ignore_ascii_case(&target)) {
            out.looks.insert(look_id.to_string(), exact.clone());
        } else if let Some(ref kid) = has_fallback_kid {
            out.looks.insert(look_id.to_string(), kid.clone());
        }
    }

    for file in &files {
        let stem = &file[..file.len() - 4];
        let lower = stem.to_ascii_lowercase();
        let (slot, raw_name) = if lower.starts_with("hat_") && stem.len() > 4 {
            ("head", &stem[4..])
        } else if lower.starts_with("face_") && stem.len() > 5 {
            ("face", &stem[5..])
        } else {
            continue;
        };
        let display = raw_name.replace('_', " ");
        out.items.push(CustomSkinItem {
            id: format!("custom:{stem}"),
            name: display,
            slot,
            file: file.clone(),
        });
    }

    out
}

pub fn open_skins_folder(settings_dir: &Path) -> Result<String, String> {
    let dir = ensure_skins_dir(settings_dir);
    let dir_str = dir.to_string_lossy().to_string();
    Command::new("explorer.exe")
        .arg(&dir_str)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("フォルダを開けませんでした: {e}"))?;
    Ok(dir_str)
}
