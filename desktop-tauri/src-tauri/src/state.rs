//! Pet growth state, activity classification, evolution forms, and JSON persistence.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::mischief::{Gauges, MischiefSettings};
use crate::win32::WindowInfo;

#[derive(Debug, Clone, Serialize)]
pub struct FormInfo {
    pub form_id: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub stage: u8,
    pub alignment: &'static str,
    pub accent_color: &'static str,
    pub description: &'static str,
}

pub const FORMS: &[FormInfo] = &[
    FormInfo {
        form_id: "egg",
        name: "なぞのタマゴ",
        title: "Stage 0 / 孵化待ち",
        stage: 0,
        alignment: "neutral",
        accent_color: "#F59E0B",
        description: "PCの使い方に反応してピクピク動いているタマゴ。",
    },
    FormInfo {
        form_id: "baby",
        name: "ベイビーガキ",
        title: "Stage 1 / 幼年期",
        stage: 1,
        alignment: "neutral",
        accent_color: "#38BDF8",
        description: "生まれたばかり。これからのPC生活で性格が決まる。",
    },
    FormInfo {
        form_id: "child_sero",
        name: "プチ・セロガキ",
        title: "Stage 2 / セロトニン芽生え",
        stage: 2,
        alignment: "sero",
        accent_color: "#10B981",
        description: "頭に小さな若葉が生えた。落ち着いて調べものが好き。",
    },
    FormInfo {
        form_id: "child_neutral",
        name: "ふつうガキ",
        title: "Stage 2 / 成長期",
        stage: 2,
        alignment: "neutral",
        accent_color: "#F59E0B",
        description: "まだどっちにも転びそう。油断するとすぐ動画を見始める。",
    },
    FormInfo {
        form_id: "child_dopa",
        name: "プチ・ドパガキ",
        title: "Stage 2 / ドーパミン覚醒",
        stage: 2,
        alignment: "dopa",
        accent_color: "#EC4899",
        description: "目がちょっとギラついてきた。ショート動画を欲している。",
    },
    FormInfo {
        form_id: "teen_sero",
        name: "セロガキ",
        title: "Stage 3 / 穏やか集中体",
        stage: 3,
        alignment: "sero",
        accent_color: "#059669",
        description: "エディターと検索で育った健全なガキ。心が穏やか。",
    },
    FormInfo {
        form_id: "teen_neutral",
        name: "バランスガキ",
        title: "Stage 3 / ほどほど体",
        stage: 3,
        alignment: "neutral",
        accent_color: "#6366F1",
        description: "作業も息抜きもほどほどにこなす器用なガキ。",
    },
    FormInfo {
        form_id: "teen_dopa",
        name: "ドパガキ",
        title: "Stage 3 / 脳汁ドバドバ体",
        stage: 3,
        alignment: "dopa",
        accent_color: "#D946EF",
        description: "ヘッドホン装備＆目がぐるぐる。強い刺激がないと耐えられない！",
    },
    FormInfo {
        form_id: "final_sero",
        name: "悟りセロガキ",
        title: "Stage 4 / セロトニン仙人",
        stage: 4,
        alignment: "sero",
        accent_color: "#0D9488",
        description: "後光が差す究極のセロガキ。深い集中と平安の境地に達した。",
    },
    FormInfo {
        form_id: "final_neutral",
        name: "調和のガキ",
        title: "Stage 4 / ワークライフ達人",
        stage: 4,
        alignment: "neutral",
        accent_color: "#4F46E5",
        description: "労働と娯楽の黄金比を体得したバランスの化身。",
    },
    FormInfo {
        form_id: "final_dopa",
        name: "限界ドパガキ",
        title: "Stage 4 / 超覚醒ゲーミング体",
        stage: 4,
        alignment: "dopa",
        accent_color: "#FF1E8E",
        description: "全身からネオン雷がほとばしる究極のドパガキ。2倍速でも遅い！",
    },
];

pub fn find_form(id: &str) -> &'static FormInfo {
    FORMS.iter().find(|f| f.form_id == id).unwrap_or(&FORMS[0])
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PetState {
    pub sero_points: f64,      // total sero seconds accumulated
    pub dopa_points: f64,      // total dopa seconds accumulated
    pub balance: f64,          // kept for backwards compatibility (-100..100 derived from pt diff)
    pub total_xp: f64,
    pub today_sero_sec: f64,
    pub today_dopa_sec: f64,
    pub today_neutral_sec: f64,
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
    pub unlocked_forms: Vec<String>,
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
            frenemy_enabled: true,
            frenemy_count: 0,
            adopted: false,
            gauges: Gauges::default(),
            mischief: MischiefSettings::default(),
            app_usage_sec: HashMap::new(),
            persona_title: String::new(),
            hobbies: Vec::new(),
            frenemy_line: String::new(),
            unlocked_forms: vec!["egg".into()],
        }
    }
}

// Evolution thresholds in total points (1 point = 60 seconds of Sero or Dopa activity)
const STAGE_PT_THRESHOLDS: [u64; 5] = [0, 1, 5, 15, 45];

impl PetState {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut st: Self = serde_json::from_str(&raw).unwrap_or_default();
        st.sero_points = st.sero_points.max(0.0);
        st.dopa_points = st.dopa_points.max(0.0);
        st.total_xp = st.sero_points + st.dopa_points;
        st.sync_balance_from_points();
        let curr = st.get_form().form_id.to_string();
        if !st.unlocked_forms.contains(&curr) {
            st.unlocked_forms.push(curr);
        }
        st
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

    pub fn total_pt(&self) -> u64 {
        self.sero_pt() + self.dopa_pt()
    }

    /// Positive = Sero lead, Negative = Dopa lead
    pub fn point_diff(&self) -> i64 {
        (self.sero_pt() as i64) - (self.dopa_pt() as i64)
    }

    pub fn required_diff_for_stage(&self) -> i64 {
        match self.get_stage() {
            0 | 1 => 1,
            2 => 2,
            3 => 4,
            _ => 8,
        }
    }

    fn sync_balance_from_points(&mut self) {
        let diff = self.point_diff() as f64;
        self.balance = (diff * 10.0).clamp(-100.0, 100.0);
    }

    pub fn get_stage(&self) -> usize {
        let total = self.total_pt();
        let mut s = 0;
        for (i, th) in STAGE_PT_THRESHOLDS.iter().enumerate() {
            if total >= *th {
                s = i;
            }
        }
        s
    }

    pub fn get_next_stage_progress(&self) -> (f64, String) {
        let st = self.get_stage();
        if st >= 4 {
            return (1.0, "MAX（最終形態）".into());
        }
        let curr = STAGE_PT_THRESHOLDS[st] as f64;
        let next = STAGE_PT_THRESHOLDS[st + 1] as f64;
        let total_f = (self.sero_points + self.dopa_points) / 60.0;
        let ratio = ((total_f - curr) / (next - curr).max(1.0)).clamp(0.0, 1.0);
        let rem_pt = STAGE_PT_THRESHOLDS[st + 1].saturating_sub(self.total_pt());
        let text = format!("次の進化まで あと {} pt", rem_pt.max(1));
        (ratio, text)
    }

    pub fn get_form(&self) -> &'static FormInfo {
        let diff = self.point_diff();
        match self.get_stage() {
            0 => find_form("egg"),
            1 => find_form("baby"),
            2 => {
                if diff >= 2 {
                    find_form("child_sero")
                } else if diff <= -2 {
                    find_form("child_dopa")
                } else {
                    find_form("child_neutral")
                }
            }
            3 => {
                if diff >= 4 {
                    find_form("teen_sero")
                } else if diff <= -4 {
                    find_form("teen_dopa")
                } else {
                    find_form("teen_neutral")
                }
            }
            _ => {
                if diff >= 8 {
                    find_form("final_sero")
                } else if diff <= -8 {
                    find_form("final_dopa")
                } else {
                    find_form("final_neutral")
                }
            }
        }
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

    pub fn apply_activity(&mut self, activity: &str, dt: f64, process_name: &str, reason: &str) -> (&'static FormInfo, bool) {
        let prev = self.get_form().form_id;
        match activity {
            "sero" => {
                self.sero_points += dt;
                self.today_sero_sec += dt;
            }
            "dopa" => {
                self.dopa_points += dt;
                self.today_dopa_sec += dt;
            }
            "neutral" => {
                self.today_neutral_sec += dt;
            }
            _ => {}
        }
        self.total_xp = self.sero_points + self.dopa_points;
        self.sync_balance_from_points();

        if (activity == "sero" || activity == "dopa") && !process_name.is_empty() {
            let label = Self::extract_safe_app_label(process_name, reason);
            if !label.is_empty() {
                *self.app_usage_sec.entry(label).or_insert(0.0) += dt;
            }
        }

        let form = self.get_form();
        let fid = form.form_id.to_string();
        if !self.unlocked_forms.contains(&fid) {
            self.unlocked_forms.push(fid);
        }
        (form, form.form_id != prev)
    }

    pub fn add_debug_points(&mut self, kind: &str, pts: i64) -> &'static FormInfo {
        let delta_sec = (pts as f64) * 60.0;
        if kind == "sero" {
            self.sero_points = (self.sero_points + delta_sec).max(0.0);
        } else {
            self.dopa_points = (self.dopa_points + delta_sec).max(0.0);
        }
        self.total_xp = self.sero_points + self.dopa_points;
        self.sync_balance_from_points();
        let form = self.get_form();
        let fid = form.form_id.to_string();
        if !self.unlocked_forms.contains(&fid) {
            self.unlocked_forms.push(fid);
        }
        form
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

    pub fn set_form_debug(&mut self, form_id: &str) -> &'static FormInfo {
        let target = find_form(form_id);
        let (s_pt, d_pt): (u64, u64) = match (target.stage, target.alignment) {
            (0, _) => (0, 0),
            (1, _) => (1, 1),
            (2, "sero") => (5, 1),
            (2, "dopa") => (1, 5),
            (2, _) => (3, 3),
            (3, "sero") => (14, 4),
            (3, "dopa") => (4, 14),
            (3, _) => (8, 8),
            (_, "sero") => (35, 15),
            (_, "dopa") => (15, 35),
            (_, _) => (24, 24),
        };
        self.sero_points = (s_pt as f64) * 60.0;
        self.dopa_points = (d_pt as f64) * 60.0;
        self.total_xp = self.sero_points + self.dopa_points;
        self.sync_balance_from_points();
        let res = self.get_form();
        let fid = res.form_id.to_string();
        if !self.unlocked_forms.contains(&fid) {
            self.unlocked_forms.push(fid);
        }
        res
    }

    pub fn reset_growth(&mut self) {
        self.sero_points = 0.0;
        self.dopa_points = 0.0;
        self.balance = 0.0;
        self.total_xp = 0.0;
        self.today_sero_sec = 0.0;
        self.today_dopa_sec = 0.0;
        self.today_neutral_sec = 0.0;
        self.app_usage_sec.clear();
        self.persona_title.clear();
        self.hobbies.clear();
        self.frenemy_line.clear();
        self.unlocked_forms = vec!["egg".into()];
    }

    pub fn pick_dialogue(&self, activity: &str) -> String {
        let mut rng = rand::rng();
        let align = self.get_form().alignment;
        let pool: &[&str] = match (align, activity) {
            ("dopa", "dopa") => &[
                "うおおお！！脳汁ドバドバ！！最高！！",
                "2倍速でいこうぜ！！次！次の動画！！",
                "あと1試合だけ！マジであと1回だけ！！",
            ],
            ("dopa", _) => &[
                "ヒマ！！なんかないの！？動画見ようぜ！！",
                "ソワソワ…ソワソワ…刺激が足りねぇ…",
            ],
            ("sero", "sero") => &[
                "いい集中だね。深呼吸していこう。",
                "セロトニンがじんわり満ちてくる〜♪",
                "その調子！コツコツが一番つよいんだよね。",
            ],
            ("sero", "dopa") => &[
                "おっと、少し刺激が強い画面かも？ほどほどにね。",
                "息抜きはタイマーかけようね〜。",
            ],
            _ => &[
                "のんびりやってこー。",
                "おっ、いま何してるの？",
                "お水飲んだ？たまには肩を回そうね。",
            ],
        };
        pool[rng.random_range(0..pool.len())].to_string()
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
