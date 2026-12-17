//! こどもの状態（ドパの数値・見た目・ポイント・探検・きせかえ）、活動の判定、JSON への保存。
//!
//! 見た目の決め方は look.rs、探検とアイテムは explore.rs にある（どちらも OS に関係なくテストできる）。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::explore::{self, ItemInfo, Trip, EXPLORE_COST_PT};
use crate::look::{self, LookInfo, LEVEL_START};
use crate::mischief::{self, Gauges, MischiefSettings};
use crate::win32::WindowInfo;

const DOPA_PROCESSES: &[&str] = &[
    "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "valorant.exe",
    "valorant-win64-shipping.exe", "r5apex.exe", "genshinimpact.exe", "starrail.exe",
    "zenlesszonezero.exe", "minecraft.exe", "minecraft.windows.exe",
    "fortniteclient-win64-shipping.exe", "league of legends.exe", "vrchat.exe",
    "overwatch.exe", "osu!.exe", "eldenring.exe", "cyberpunk2077.exe",
    "palworld-win64-shipping.exe", "robloxplayerbeta.exe", "cs2.exe", "dota2.exe",
    "streetfighter6.exe", "monsterhunter", "ffxiv_dx11.exe", "gta5.exe",
    "terraria.exe", "balatro.exe", "factorio.exe", "umamusume.exe",
];

const DOPA_KEYWORDS: &[&str] = &[
    "youtube", "shorts", "tiktok", "twitch", "netflix", "niconico", "ニコニコ",
    "nicovideo", "twitter", " / x", "x.com", "instagram", "reddit", "prime video",
    "abema", "tver", "dアニメ", "disney+", "pixiv", "steam", "minecraft", "valorant",
    "apex legends", "genshin", "原神", "fortnite", "league of legends", "overwatch",
    "roblox", "vrchat", "ゲーム", "ガチャ", "切り抜き", "配信",
];

const SERO_PROCESSES: &[&str] = &[
    "code.exe", "cursor.exe", "antigravity.exe", "windsurf.exe", "zed.exe",
    "devenv.exe", "pycharm64.exe", "idea64.exe", "webstorm64.exe", "rider64.exe",
    "goland64.exe", "clion64.exe", "sublime_text.exe", "notepad++.exe", "notepad.exe",
    "vim.exe", "nvim.exe", "windowsterminal.exe", "powershell.exe", "pwsh.exe",
    "cmd.exe", "obsidian.exe", "notion.exe", "winword.exe", "excel.exe",
    "powerpnt.exe", "onenote.exe", "anki.exe", "figma.exe", "blender.exe",
];

const SERO_KEYWORDS: &[&str] = &[
    "google", "google 検索", "google search", "google ドキュメント", "google docs",
    "google スプレッドシート", "github", "gitlab", "stack overflow", "mdn web docs",
    "qiita", "zenn", "wikipedia", "chatgpt", "claude", "gemini", "notion",
    "obsidian", "visual studio", "vs code", "localhost", "127.0.0.1", "documentation",
    "docs", "python", "typescript", "javascript", "rust", "論文", "勉強",
];

#[derive(Debug, Clone)]
pub struct Classification {
    pub activity: String, // "sero" | "dopa" | "neutral" | "idle"
    pub reason: String,
    pub process_name: String,
    pub window_title: String,
    pub hwnd: isize,
}

/// 自分（育成画面）を見ているときの reason。lib.rs でも「自分の画面か」の判定に使うので、
/// 文字列を2か所に書いて食いちがわないように定数にしている
pub const REASON_OWN_WINDOW: &str = "育成画面を見ている";

pub fn classify_window(info: &WindowInfo) -> Classification {
    if info.idle_seconds >= 90.0 {
        return Classification {
            activity: "idle".into(),
            reason: format!("離席・放置中 ({}秒操作なし)", info.idle_seconds as i64),
            process_name: info.process_name.clone(),
            window_title: info.window_title.clone(),
            hwnd: info.hwnd,
        };
    }
    let proc_l = info.process_name.trim().to_ascii_lowercase();
    let title_l = info.window_title.trim().to_lowercase();

    if proc_l.is_empty() && title_l.is_empty() {
        return Classification {
            activity: "neutral".into(),
            reason: "アクティブウィンドウなし".into(),
            process_name: info.process_name.clone(),
            window_title: info.window_title.clone(),
            hwnd: info.hwnd,
        };
    }
    if (info.window_title.contains("ドパガキ") && info.window_title.contains("セロガキ"))
        || proc_l == "dopa-sero-tauri.exe"
    {
        return Classification {
            activity: "neutral".into(),
            reason: REASON_OWN_WINDOW.into(),
            process_name: info.process_name.clone(),
            window_title: info.window_title.clone(),
            hwnd: info.hwnd,
        };
    }

    for p in DOPA_PROCESSES {
        if proc_l == *p || (p.len() >= 4 && proc_l.contains(p)) {
            return Classification {
                activity: "dopa".into(),
                reason: format!("ゲーム/娯楽アプリ ({})", info.process_name),
                process_name: info.process_name.clone(),
                window_title: info.window_title.clone(),
                hwnd: info.hwnd,
            };
        }
    }
    for k in DOPA_KEYWORDS {
        if title_l.contains(k) {
            return Classification {
                activity: "dopa".into(),
                reason: format!("誘惑キーワード検知 ({k})"),
                process_name: info.process_name.clone(),
                window_title: info.window_title.clone(),
                hwnd: info.hwnd,
            };
        }
    }
    for p in SERO_PROCESSES {
        if proc_l == *p || (p.len() >= 4 && proc_l.contains(p)) {
            return Classification {
                activity: "sero".into(),
                reason: format!("エディター/作業アプリ ({})", info.process_name),
                process_name: info.process_name.clone(),
                window_title: info.window_title.clone(),
                hwnd: info.hwnd,
            };
        }
    }
    for k in SERO_KEYWORDS {
        if title_l.contains(k) {
            return Classification {
                activity: "sero".into(),
                reason: format!("集中/調べもの検知 ({k})"),
                process_name: info.process_name.clone(),
                window_title: info.window_title.clone(),
                hwnd: info.hwnd,
            };
        }
    }

    Classification {
        activity: "neutral".into(),
        reason: "その他（様子見）".into(),
        process_name: info.process_name.clone(),
        window_title: info.window_title.clone(),
        hwnd: info.hwnd,
    }
}


#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyStats {
    pub sero_sec: f64,
    pub dopa_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PetState {
    /// ためたセロ・ドパの秒数（60秒 = 1pt）。探検に使うと減る
    pub sero_points: f64,
    pub dopa_points: f64,
    /// 昔の保存データとの互換のため残している（今は 100 - ドパの数値×2。プラスならセロ寄り）
    pub balance: f64,
    pub total_xp: f64,
    pub today_sero_sec: f64,
    pub today_dopa_sec: f64,
    pub today_neutral_sec: f64,
    /// ドパの数値 0〜100（50 がまんなか）。この数値で見た目が5段階に変わる（look.rs）
    pub dopa_level: f64,
    /// いまの見た目の id（dopa_max / dopa / neutral / sero / sero_max）
    pub look: String,
    /// ドパる・セロる全体のオン/オフ（保存データの互換のため、昔の「フレネミー」の名前のまま）
    pub frenemy_enabled: bool,
    /// ドパる・セロるした回数（同じく名前は昔のまま）
    pub frenemy_count: u64,
    /// 初回の「本当にこの子を飼いますか？」で「はい」を押したか。
    /// 前のバージョンの保存データには無いので false になり、一度だけ聞かれる
    pub adopted: bool,
    /// 刺激・落ち着きのゲージ（ドパる・セロるの元）
    pub gauges: Gauges,
    /// ドパる・セロるの設定（頻度・種類・ゲーム）
    pub mischief: MischiefSettings,
    pub app_usage_sec: HashMap<String, f64>,
    pub persona_title: String,
    pub hobbies: Vec<String>,
    pub frenemy_line: String,
    /// これまでになった見た目の id（図鑑に使う。名前は昔の「解放した形態」のまま）
    pub unlocked_forms: Vec<String>,
    /// 拾ったきせかえアイテムの id（拾った順）
    pub items_owned: Vec<String>,
    /// いま着ているアイテムの id（頭・顔に1つずつ）
    pub worn_head: Option<String>,
    pub worn_face: Option<String>,
    /// 探検に出かけている最中なら、その中身
    pub trip: Option<Trip>,
    /// この子のなまえ（空なら「この子」と呼ぶ）
    pub pet_name: String,
    /// しゃべる量 "less"（少なめ）| "normal"（ふつう）| "more"（多め）
    pub talk_level: String,
    /// タスクバーの上に小さい部屋（ミニバー）を出すか
    pub show_taskbar: bool,
    /// カスタムスキン（skins/ フォルダの透過PNG）を有効にするか
    pub custom_skins_enabled: bool,
    /// 日別のセロ/ドパ秒数（キー: "YYYY-MM-DD"、直近14日分を保持）
    pub daily_history: HashMap<String, DailyStats>,
    /// ユーザーが「きろく」画面で上書きしたアプリ分類（アプリ表示名 -> "sero" | "neutral" | "dopa"）
    pub app_overrides: HashMap<String, String>,
}

impl Default for PetState {
    fn default() -> Self {
        Self {
            sero_points: 0.0,
            dopa_points: 0.0,
            balance: 0.0,
            total_xp: 0.0,
            today_sero_sec: 0.0,
            today_dopa_sec: 0.0,
            today_neutral_sec: 0.0,
            dopa_level: LEVEL_START,
            look: "neutral".into(),
            frenemy_enabled: true,
            frenemy_count: 0,
            adopted: false,
            gauges: Gauges::default(),
            mischief: MischiefSettings::default(),
            app_usage_sec: HashMap::new(),
            persona_title: String::new(),
            hobbies: Vec::new(),
            frenemy_line: String::new(),
            unlocked_forms: vec!["neutral".into()],
            items_owned: Vec::new(),
            worn_head: None,
            worn_face: None,
            trip: None,
            pet_name: String::new(),
            talk_level: "normal".into(),
            show_taskbar: true,
            custom_skins_enabled: true,
            daily_history: HashMap::new(),
            app_overrides: HashMap::new(),
        }
    }
}

/// なまえの長さの上限（文字数）。部屋の見出しや吹き出しに収まる長さ
pub const PET_NAME_MAX: usize = 12;
pub const TALK_LEVELS: &[&str] = &["less", "normal", "more"];

/// なまえをととのえる：前後の空白と改行・制御文字を取り、長すぎるところは切る
pub fn clean_pet_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(PET_NAME_MAX)
        .collect()
}

/// 見た目が変わったときの知らせ（lib.rs がセリフを出すのに使う）
pub struct LookChange {
    pub prev: &'static LookInfo,
    pub next: &'static LookInfo,
}

/// 探検から帰ってきたときの知らせ
pub struct TripResult {
    pub item: &'static ItemInfo,
    /// 初めて拾ったものか（もう持っていたものなら false）
    pub new_item: bool,
}

impl PetState {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut st: Self = serde_json::from_str(&raw).unwrap_or_default();
        st.normalize();
        st
    }

    /// 読みこんだ値をととのえる（昔の保存データ・手で書きかえたデータでもおかしくならないように）
    fn normalize(&mut self) {
        self.sero_points = self.sero_points.max(0.0);
        self.dopa_points = self.dopa_points.max(0.0);
        self.total_xp = self.sero_points + self.dopa_points;
        if !self.dopa_level.is_finite() {
            self.dopa_level = LEVEL_START;
        }
        self.dopa_level = self.dopa_level.clamp(0.0, 100.0);
        // 昔の形態名（egg・teen_dopa など）や知らない id は、ドパの数値から決め直す
        if !look::is_look_id(&self.look) {
            self.look = look::look_for(self.dopa_level).look_id.to_string();
        }
        // 図鑑は5つの見た目だけにする（昔の形態名は捨てる）
        let mut kept: Vec<String> = Vec::new();
        for id in self.unlocked_forms.drain(..) {
            if look::is_look_id(&id) && !kept.contains(&id) {
                kept.push(id);
            }
        }
        self.unlocked_forms = kept;
        self.mark_seen();
        // 前のバージョンのアイテム id は新しい id に読みかえる。知らないアイテム・同じアイテムの重なりは捨てる
        let upgrade = |id: String| explore::legacy_item_id(&id).map(str::to_string).unwrap_or(id);
        self.worn_head = self.worn_head.take().map(upgrade);
        self.worn_face = self.worn_face.take().map(upgrade);
        let mut seen: Vec<String> = Vec::new();
        for id in self.items_owned.drain(..).map(upgrade) {
            if explore::find_item(&id).is_some() && !seen.contains(&id) {
                seen.push(id);
            }
        }
        self.items_owned = seen;
        for slot in ["head", "face"] {
            let ok = self.worn(slot).is_some_and(|id| {
                explore::find_item(id).is_some_and(|i| i.slot == slot) && self.items_owned.iter().any(|o| o == id)
            });
            if !ok {
                *self.worn_mut(slot) = None;
            }
        }
        self.pet_name = clean_pet_name(&self.pet_name);
        if !TALK_LEVELS.contains(&self.talk_level.as_str()) {
            self.talk_level = "normal".into();
        }
        if self.trip.as_ref().is_some_and(|t| t.side != "dopa" && t.side != "sero") {
            self.trip = None;
        }
        self.sync_balance();
    }

    pub fn save(&self, path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, path);
            }
        }
    }

    /// 1 point per 60 seconds of Sero activity
    pub fn sero_pt(&self) -> u64 {
        (self.sero_points.max(0.0) / 60.0).floor() as u64
    }

    /// 1 point per 60 seconds of Dopa activity
    pub fn dopa_pt(&self) -> u64 {
        (self.dopa_points.max(0.0) / 60.0).floor() as u64
    }

    /// Seconds toward the next Sero point (0..59)
    pub fn sero_sec_mod(&self) -> u64 {
        (self.sero_points.max(0.0) as u64) % 60
    }

    /// Seconds toward the next Dopa point (0..59)
    pub fn dopa_sec_mod(&self) -> u64 {
        (self.dopa_points.max(0.0) as u64) % 60
    }

    fn sync_balance(&mut self) {
        self.balance = (100.0 - self.dopa_level * 2.0).clamp(-100.0, 100.0);
    }

    fn mark_seen(&mut self) {
        if !self.unlocked_forms.contains(&self.look) {
            self.unlocked_forms.push(self.look.clone());
        }
    }

    /// いまの見た目
    pub fn get_look(&self) -> &'static LookInfo {
        look::find_look(&self.look)
    }

    /// ドパの数値を変えて、見た目を決め直す。force なら、さかい目のゆとりを使わずにその数値の見た目にする
    fn set_level(&mut self, level: f64, force: bool) -> Option<LookChange> {
        self.dopa_level = level.clamp(0.0, 100.0);
        self.sync_balance();
        let prev = self.get_look();
        let next = if force { look::look_for(self.dopa_level) } else { look::next_look(&self.look, self.dopa_level) };
        if next.look_id == prev.look_id {
            return None;
        }
        self.look = next.look_id.to_string();
        self.mark_seen();
        Some(LookChange { prev, next })
    }

    pub fn extract_safe_app_label(process_name: &str, reason: &str) -> String {
        let proc = process_name.trim();
        let lower = proc.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe"
        ) {
            if let (Some(a), Some(b)) = (reason.find('('), reason.rfind(')')) {
                if b > a + 1 {
                    return reason[a + 1..b].trim().chars().take(32).collect();
                }
            }
        }
        proc.chars().take(40).collect()
    }

    /// 2秒ごとに呼ぶ。ポイントをため、ドパの数値を動かす。見た目が変わったらそれを返す
    pub fn apply_activity(&mut self, activity: &str, dt: f64, process_name: &str, reason: &str) -> Option<LookChange> {
        match activity {
            "sero" => {
                self.sero_points += dt;
                self.today_sero_sec += dt;
                self.record_daily("sero", dt);
            }
            "dopa" => {
                self.dopa_points += dt;
                self.today_dopa_sec += dt;
                self.record_daily("dopa", dt);
            }
            "neutral" => {
                self.today_neutral_sec += dt;
            }
            _ => {}
        }
        self.total_xp = self.sero_points + self.dopa_points;

        if (activity == "sero" || activity == "dopa") && !process_name.is_empty() {
            let label = Self::extract_safe_app_label(process_name, reason);
            if !label.is_empty() {
                *self.app_usage_sec.entry(label).or_insert(0.0) += dt;
            }
        }

        let level = look::step_level(self.dopa_level, activity, dt);
        self.set_level(level, false)
    }

    pub fn add_debug_points(&mut self, kind: &str, pts: i64) {
        let delta_sec = (pts as f64) * 60.0;
        if kind == "sero" {
            self.sero_points = (self.sero_points + delta_sec).max(0.0);
        } else {
            self.dopa_points = (self.dopa_points + delta_sec).max(0.0);
        }
        self.total_xp = self.sero_points + self.dopa_points;
    }

    /// デバッグ用：ドパの数値をすぐ変える（見た目もその数値のものにする）
    pub fn set_level_debug(&mut self, level: f64) -> Option<LookChange> {
        self.set_level(level, true)
    }

    pub fn get_top_apps(&self, limit: usize) -> Vec<(String, u64)> {
        let mut items: Vec<(String, u64)> = self
            .app_usage_sec
            .iter()
            .map(|(k, v)| (k.clone(), *v as u64))
            .collect();
        items.sort_by(|a, b| b.1.cmp(&a.1));
        items.truncate(limit);
        items
    }

    /// JST (+09:00) 基準で今日から `offset_days` 日ずらした日付キー ("YYYY-MM-DD") と曜日ラベルを返す
    pub fn local_day_key(offset_days: i64) -> (String, &'static str) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let jst_days = (secs + 9 * 3600).div_euclid(86400) + offset_days;
        // Howard Hinnant civil_from_days
        let z = jst_days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = (z - era * 146097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        // 1970-01-01 は木曜日 (index 3 in 月=0..日=6)
        const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];
        let wd = WEEKDAYS[(jst_days + 3).rem_euclid(7) as usize];
        (format!("{year:04}-{m:02}-{d:02}"), wd)
    }

    pub fn record_daily(&mut self, activity: &str, dt: f64) {
        let (key, _) = Self::local_day_key(0);
        let entry = self.daily_history.entry(key).or_default();
        if activity == "sero" {
            entry.sero_sec += dt;
        } else if activity == "dopa" {
            entry.dopa_sec += dt;
        }
        if self.daily_history.len() > 21 {
            let mut keys: Vec<String> = self.daily_history.keys().cloned().collect();
            keys.sort();
            for old in keys.into_iter().take(self.daily_history.len().saturating_sub(14)) {
                self.daily_history.remove(&old);
            }
        }
    }

    /// ユーザーのアプリ分類上書きを適用する
    pub fn apply_app_override(&self, res: &mut Classification) {
        if res.process_name.is_empty() || res.reason == REASON_OWN_WINDOW {
            return;
        }
        let label = Self::extract_safe_app_label(&res.process_name, &res.reason);
        if let Some(cat) = self.app_overrides.get(&label) {
            if matches!(cat.as_str(), "sero" | "neutral" | "dopa") {
                res.activity = cat.clone();
            }
        }
    }

    /// 直近7日間（古い順 → 今日）の日別セロ/ドパ秒数を返す
    pub fn get_week_report(&self) -> Vec<serde_json::Value> {
        (-6..=0)
            .map(|offset| {
                let (date, label) = Self::local_day_key(offset);
                let st = self.daily_history.get(&date);
                let (sero_sec, dopa_sec) = if let Some(s) = st {
                    (s.sero_sec as u64, s.dopa_sec as u64)
                } else if offset == 0 {
                    (self.today_sero_sec as u64, self.today_dopa_sec as u64)
                } else {
                    (0, 0)
                };
                serde_json::json!({
                    "date": date,
                    "label": label,
                    "sero_sec": sero_sec,
                    "dopa_sec": dopa_sec,
                })
            })
            .collect()
    }

    /// よく使うアプリ一覧（現在の分類つき。タップで分類を変更可能）
    pub fn get_app_report(&self, limit: usize) -> Vec<serde_json::Value> {
        self.get_top_apps(limit)
            .into_iter()
            .map(|(name, sec)| {
                let category = if let Some(ov) = self.app_overrides.get(&name) {
                    ov.clone()
                } else {
                    let lower = name.to_ascii_lowercase();
                    if DOPA_KEYWORDS.iter().any(|k| lower.contains(k))
                        || DOPA_PROCESSES.iter().any(|p| p.trim_end_matches(".exe") == lower)
                    {
                        "dopa".to_string()
                    } else if SERO_KEYWORDS.iter().any(|k| lower.contains(k))
                        || SERO_PROCESSES.iter().any(|p| p.trim_end_matches(".exe") == lower)
                    {
                        "sero".to_string()
                    } else {
                        "neutral".to_string()
                    }
                };
                serde_json::json!({
                    "name": name,
                    "sec": sec,
                    "category": category,
                })
            })
            .collect()
    }

    /// 最初からやり直す（ポイント・ドパの数値・図鑑・きせかえ・探検を全部消す。飼っていることと設定は残す）
    pub fn reset_growth(&mut self) {
        self.sero_points = 0.0;
        self.dopa_points = 0.0;
        self.total_xp = 0.0;
        self.today_sero_sec = 0.0;
        self.today_dopa_sec = 0.0;
        self.today_neutral_sec = 0.0;
        self.app_usage_sec.clear();
        self.persona_title.clear();
        self.hobbies.clear();
        self.frenemy_line.clear();
        self.dopa_level = LEVEL_START;
        self.look = "neutral".into();
        self.unlocked_forms = vec!["neutral".into()];
        self.items_owned.clear();
        self.worn_head = None;
        self.worn_face = None;
        self.trip = None;
        self.sync_balance();
    }

    // ───────── 探検ときせかえ ─────────

    pub fn worn(&self, slot: &str) -> Option<&String> {
        if slot == "head" { self.worn_head.as_ref() } else { self.worn_face.as_ref() }
    }

    fn worn_mut(&mut self, slot: &str) -> &mut Option<String> {
        if slot == "head" { &mut self.worn_head } else { &mut self.worn_face }
    }

    /// ポイントを使って探検に出かける。side は "dopa" | "sero"。now は UNIX 秒。
    /// 出かけられないときは、画面に出す理由を Err で返す
    pub fn start_trip(&mut self, side: &str, now: u64) -> Result<&Trip, String> {
        if side != "dopa" && side != "sero" {
            return Err("探検の行き先が分かりません".into());
        }
        if self.trip.is_some() {
            return Err("いまは探検に出かけています".into());
        }
        let have = if side == "dopa" { self.dopa_pt() } else { self.sero_pt() };
        if have < EXPLORE_COST_PT {
            let label = if side == "dopa" { "ドパ" } else { "セロ" };
            return Err(format!("{label}ポイントが足りません（{EXPLORE_COST_PT}pt いります）"));
        }
        let cost = (EXPLORE_COST_PT as f64) * 60.0;
        if side == "dopa" {
            self.dopa_points = (self.dopa_points - cost).max(0.0);
        } else {
            self.sero_points = (self.sero_points - cost).max(0.0);
        }
        self.total_xp = self.sero_points + self.dopa_points;
        let trip = Trip::new(side, &self.look, now);
        Ok(self.trip.insert(trip))
    }

    /// 帰ってくる時刻になっていたら、アイテムを1つ拾って帰ってくる
    pub fn finish_trip_if_due(&mut self, now: u64, rng: &mut dyn FnMut() -> f64) -> Option<TripResult> {
        if !self.trip.as_ref().is_some_and(|t| t.is_due(now)) {
            return None;
        }
        let trip = self.trip.take()?;
        let item = explore::pick_item(&trip, &self.items_owned, rng);
        let new_item = !self.items_owned.iter().any(|o| o == item.id);
        if new_item {
            self.items_owned.push(item.id.to_string());
        }
        Some(TripResult { item, new_item })
    }

    /// デバッグ用：探検をすぐ帰ってこさせる
    pub fn finish_trip_now(&mut self, rng: &mut dyn FnMut() -> f64) -> Option<TripResult> {
        let t = self.trip.as_mut()?;
        t.return_at = t.started_at;
        let due = t.return_at;
        self.finish_trip_if_due(due, rng)
    }

    /// 持っているアイテムを着せる（同じ場所に着ていたものと入れかわる）
    pub fn wear(&mut self, item_id: &str) -> Result<&'static ItemInfo, String> {
        let Some(item) = explore::find_item(item_id) else {
            return Err("そのアイテムはありません".into());
        };
        if !self.items_owned.iter().any(|o| o == item_id) {
            return Err("まだ拾っていないアイテムです".into());
        }
        *self.worn_mut(item.slot) = Some(item.id.to_string());
        Ok(item)
    }

    /// 頭か顔のアイテムを外す
    pub fn take_off(&mut self, slot: &str) {
        if slot == "head" || slot == "face" {
            *self.worn_mut(slot) = None;
        }
    }

    // ───────── セリフ ─────────

    /// いまの見た目で、場面 scene のセリフを1つ選ぶ（pet_lines.json から）
    pub fn pick_line(&self, scene: &str, app: &str, item: &str) -> Option<String> {
        let mut rng = rand::rng();
        mischief::pick_look_line(&self.look, scene, app, item, &mut || rng.random::<f64>())
    }

    /// ふだんのひとこと。activity に合う場面のセリフを選ぶ。
    /// どちらでもない画面（"neutral"）のときは合う場面が無いので None（今のセリフのままにする）
    pub fn pick_dialogue(&self, activity: &str, app: &str) -> Option<String> {
        let scene = match activity {
            "sero" => "working",
            "dopa" => "playing",
            "idle" => "away",
            "launch" => "launch",
            _ => return None,
        };
        self.pick_line(scene, app, "")
    }
}

pub fn resolve_data_dir() -> PathBuf {
    // Prefer current working directory if it contains .env or save_data.json, otherwise exe dir
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("save_data.json").exists() || cwd.join(".env").exists() || cwd.join("desktop-tauri").exists() {
            return cwd;
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(v: f64) -> impl FnMut() -> f64 {
        move || v
    }

    #[test]
    fn 昔の保存データを読んでもおかしくならない() {
        // 進化があったころの保存データ（look・dopa_level が無く、形態名が昔のもの）
        let raw = r#"{"sero_points": 600.0, "dopa_points": -5.0, "balance": 40.0, "adopted": true,
            "unlocked_forms": ["egg", "baby", "teen_dopa", "neutral", "neutral"], "items_owned": ["nope", "headphones", "hat_cap"],
            "worn_head": "headphones", "worn_face": "acorn_hat", "talk_level": "loud", "pet_name": "  ぽち\n  "}"#;
        let mut st: PetState = serde_json::from_str(raw).unwrap();
        st.normalize();
        assert_eq!(st.dopa_points, 0.0);
        assert_eq!(st.dopa_level, LEVEL_START);
        assert_eq!(st.look, "neutral");
        assert_eq!(st.unlocked_forms, vec!["neutral".to_string()]);
        // 前の id（headphones）は新しい id（hat_cap）に読みかわり、重なった分は1つにまとまる
        assert_eq!(st.items_owned, vec!["hat_cap".to_string()]);
        assert_eq!(st.worn_head.as_deref(), Some("hat_cap"));
        assert_eq!(st.talk_level, "normal");
        assert_eq!(st.pet_name, "ぽち");
        assert!(st.show_taskbar);
        // 顔の場所に頭のアイテム（しかも持っていない）は外す
        assert_eq!(st.worn_face, None);
        // 知らない見た目の id は、ドパの数値から決め直す
        let mut st: PetState = serde_json::from_str(r#"{"look": "final_dopa", "dopa_level": 95.0}"#).unwrap();
        st.normalize();
        assert_eq!(st.look, "dopa_max");
        assert!(st.unlocked_forms.contains(&"dopa_max".to_string()));
    }

    #[test]
    fn ドパの画面が続くと見た目が一段ずつ変わり戻りもする() {
        let mut st = PetState::default();
        let mut seen = vec![st.look.clone()];
        for _ in 0..2000 {
            if let Some(c) = st.apply_activity("dopa", 2.0, "", "") {
                // 一度に一段ずつ（まんなか→ドパ寄り→ドパ暴走）
                assert_eq!((c.next.rank - c.prev.rank).abs(), 1, "{} -> {}", c.prev.look_id, c.next.look_id);
                seen.push(c.next.look_id.to_string());
            }
        }
        assert_eq!(seen, vec!["neutral", "dopa", "dopa_max"]);
        assert_eq!(st.dopa_level, 100.0);
        // ポイントはドパ側にたまっている
        assert!(st.dopa_pt() > 0);
        // 作業の画面に戻ると、セロ側へ戻っていく
        let mut back = Vec::new();
        for _ in 0..4000 {
            if let Some(c) = st.apply_activity("sero", 2.0, "", "") {
                back.push(c.next.look_id.to_string());
            }
        }
        assert_eq!(back, vec!["dopa", "neutral", "sero", "sero_max"]);
        // 図鑑には5つとも入っている
        assert_eq!(st.unlocked_forms.len(), 5);
    }

    #[test]
    fn 探検中に閉じても保存から読み直して帰ってこられる() {
        let dir = std::env::temp_dir().join(format!("dopa_sero_trip_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("save_data.json");
        let mut st = PetState::default();
        st.add_debug_points("sero", 6);
        let ret = st.start_trip("sero", 5000).unwrap().return_at;
        st.save(&path);
        // アプリを閉じている間に帰る時刻が過ぎた、という想定で読み直す
        let mut back = PetState::load(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.trip.as_ref().map(|t| t.side.as_str()), Some("sero"));
        assert_eq!(back.sero_pt(), 1, "読み直してもポイントは戻らない");
        let r = back.finish_trip_if_due(ret + 3600, &mut fixed(0.0)).unwrap();
        assert_eq!(r.item.side, "sero");
        assert!(back.trip.is_none());
    }

    #[test]
    fn ポイントを使って探検しアイテムを持ち帰る() {
        let mut st = PetState::default();
        // ポイントが足りないと出かけられない
        assert!(st.start_trip("dopa", 1000).is_err());
        st.add_debug_points("dopa", 7);
        assert!(st.start_trip("nope", 1000).is_err());
        let ret = st.start_trip("dopa", 1000).unwrap().return_at;
        assert_eq!(ret, 1000 + explore::EXPLORE_TRIP_SEC);
        assert_eq!(st.dopa_pt(), 2, "5pt 使った");
        // 出かけている間はもう一度は出かけられない
        st.add_debug_points("sero", 10);
        assert!(st.start_trip("sero", 1001).is_err());
        // 時刻前は帰ってこない
        assert!(st.finish_trip_if_due(ret - 1, &mut fixed(0.0)).is_none());
        assert!(st.trip.is_some());
        let r = st.finish_trip_if_due(ret, &mut fixed(0.0)).unwrap();
        assert!(r.new_item);
        assert_eq!(r.item.side, "dopa");
        assert!(st.trip.is_none());
        assert_eq!(st.items_owned, vec![r.item.id.to_string()]);
        // 着せる・外す
        let it = st.wear(r.item.id).unwrap();
        assert_eq!(st.worn(it.slot).map(|s| s.as_str()), Some(it.id));
        st.take_off(it.slot);
        assert_eq!(st.worn(it.slot), None);
        // 持っていないものは着られない
        assert!(st.wear("moon_glasses").is_err());
        assert!(st.wear("nope").is_err());
    }

    #[test]
    fn デバッグで探検をすぐ終わらせられる() {
        let mut st = PetState::default();
        assert!(st.finish_trip_now(&mut fixed(0.0)).is_none());
        st.add_debug_points("sero", 5);
        st.start_trip("sero", 5000).unwrap();
        let r = st.finish_trip_now(&mut fixed(0.0)).unwrap();
        assert_eq!(r.item.side, "sero");
        assert!(st.trip.is_none());
    }

    #[test]
    fn 最初からやり直すと見た目もきせかえも消える() {
        let mut st = PetState::default();
        st.set_level_debug(5.0);
        st.items_owned.push("hat_cap".into());
        st.worn_head = Some("hat_cap".into());
        st.pet_name = "ぽち".into();
        st.add_debug_points("dopa", 5);
        st.start_trip("dopa", 10).unwrap();
        st.reset_growth();
        assert_eq!(st.look, "neutral");
        assert_eq!(st.dopa_level, LEVEL_START);
        assert!(st.items_owned.is_empty() && st.worn_head.is_none() && st.trip.is_none());
        assert_eq!(st.unlocked_forms, vec!["neutral".to_string()]);
        // なまえは消さない（「さいしょからそだてなおす」はポイントときせかえを消すもの）
        assert_eq!(st.pet_name, "ぽち");
    }

    #[test]
    fn なまえは空白と改行を取って長さをそろえる() {
        assert_eq!(clean_pet_name("  ドパ\tまる\n"), "ドパまる");
        assert_eq!(clean_pet_name("あいうえおかきくけこさしすせそ").chars().count(), PET_NAME_MAX);
        assert_eq!(clean_pet_name("   "), "");
    }

    #[test]
    fn ふだんのセリフは場面に合わせて選ぶ() {
        let st = PetState::default();
        assert!(st.pick_dialogue("sero", "Code").is_some());
        assert!(st.pick_dialogue("launch", "").is_some());
        assert!(st.pick_dialogue("neutral", "").is_none());
    }
}
