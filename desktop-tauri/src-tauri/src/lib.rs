#![recursion_limit = "256"]

mod adaption;
mod autostart;
mod desktop_pet;
mod explore;
mod local_api;
mod look;
mod mischief;
mod pet_sim;
mod skins;
mod state;
mod updater;
mod win32;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use rand::Rng;
use serde_json::{json, Value};
use tauri::{Manager, PhysicalPosition};

use crate::adaption::{
    fetch_adaption_advice, fetch_souvenir_story, local_souvenir_fallback, migrate_settings,
    AdaptionConfig, AdaptionObservation, AdaptionSettings, SouvenirRequest, SouvenirStory,
    DEFAULT_MODEL,
};
use crate::desktop_pet::DesktopPetCtl;
use crate::mischief::{
    is_meeting_app, is_windows_abs_path, parse_settings_input, validate_game, GameEntry, MischiefEngine, TickCtx,
    YT_KINDS,
};
use crate::explore::{EXPLORE_COST_PT, EXPLORE_TRIP_SEC, ITEMS};
use crate::look::LOOKS;
use crate::state::{
    classify_window, clean_pet_name, resolve_data_dir, Classification, LookChange, PetState, TripResult, REASON_OWN_WINDOW,
    TALK_LEVELS,
};
use crate::updater::{check_latest_release, download_and_install, UpdateInfo};
use crate::win32::{get_active_window_info, is_browser_process};

pub struct RuntimeInner {
    pub state: PetState,
    pub save_path: PathBuf,
    pub paused: bool,
    pub last_result: Classification,
    pub current_dialogue: String,
    pub dialogue_accent: String,
    pub dialogue_seq: u64,
    pub dopa_streak_sec: f64,
    pub sero_streak_sec: f64,
    pub last_app_label: String,
    pub prev_app_label: String,
    pub yt_cmd_id: u64,
    pub yt_cmd_action: String,
    /// ドパる・セロるの進行役（吹き出し・デスクトップの動きもここが持つ）
    pub mischief: MischiefEngine,
    pub recent_dialogues: Vec<String>,
    /// いちばん最近に見た目が変わったときの、前の見た目の名前（Adaption に渡す）
    pub prev_look_name: String,
    pub last_adaption_ts: Instant,
    pub update_info: UpdateInfo,
    pub focus: FocusSession,
    pub souvenir: Option<SouvenirStory>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct FocusSession {
    pub active: bool,
    pub paused: bool,
    pub total_sec: u64,
    pub remaining_sec: u64,
    pub reward_pt: u64,
    pub distracted: bool,
}

/// いまの UNIX 秒（探検の帰る時刻に使う。アプリを閉じても続くように、起動からの秒数ではなくこちら）
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// セリフを出す（ロックを持っている人用）。直近のセリフも覚えておく（Adaption に同じことを言わせないため）
fn say(g: &mut RuntimeInner, text: String, accent: String) {
    g.current_dialogue = text.clone();
    g.dialogue_accent = accent;
    g.dialogue_seq += 1;
    g.recent_dialogues.push(text);
    if g.recent_dialogues.len() > 5 {
        g.recent_dialogues.remove(0);
    }
}

pub struct AppRuntime {
    pub inner: Mutex<RuntimeInner>,
    /// save_data.json / .env を置くフォルダ（cwd か exe の隣）
    pub data_dir: PathBuf,
    /// adaption_settings.json を置くフォルダ。setup で %APPDATA%\com.dopasero.pet に決まる
    /// （それまでは data_dir）。インストーラー版は exe の隣に書けないことがあるため分けている
    pub settings_dir: RwLock<PathBuf>,
    /// 設定画面から保存したら差し替えるので RwLock（読むのは多い・書くのはまれ）
    pub adaption_cfg: RwLock<AdaptionConfig>,
    pub http_client: reqwest::Client,
    pub last_event_ts: Mutex<Instant>,
    /// アプリを起動した時刻。ドパる・セロるの時間（クールダウンなど）はここからの秒数で数える。
    /// inner の外に置いて、ロックを取らずに読めるようにしている
    pub started_at: Instant,
    /// デスクトップペットが今デスクトップに出ているか（出ている間は部屋・タスクバーから隠す）
    pub desktop_pet_shown: std::sync::atomic::AtomicBool,
}

impl AppRuntime {
    pub fn new() -> Arc<Self> {
        let data_dir = resolve_data_dir();
        let save_path = data_dir.join("save_data.json");
        // ここでは .env だけで作る。設定ファイルは setup で init_settings_dir が読む
        let adaption_cfg = AdaptionConfig::load_env(&data_dir);
        let state = PetState::load(&save_path);
        let init_dialogue = state.pick_dialogue("launch", "").unwrap_or_else(|| "のんびりやってこー。".into());
        let init_accent = state.get_look().accent_color.to_string();

        Arc::new(Self {
            inner: Mutex::new(RuntimeInner {
                state,
                save_path,
                paused: false,
                last_result: Classification {
                    activity: "neutral".into(),
                    reason: "起動しました".into(),
                    process_name: String::new(),
                    window_title: String::new(),
                    hwnd: 0,
                },
                current_dialogue: init_dialogue,
                dialogue_accent: init_accent,
                dialogue_seq: 1,
                dopa_streak_sec: 0.0,
                sero_streak_sec: 0.0,
                last_app_label: String::new(),
                prev_app_label: String::new(),
                yt_cmd_id: 0,
                yt_cmd_action: String::new(),
                mischief: MischiefEngine::new(),
                recent_dialogues: Vec::new(),
                prev_look_name: String::new(),
                last_adaption_ts: Instant::now() - Duration::from_secs(60),
                update_info: UpdateInfo::default(),
                focus: FocusSession::default(),
                souvenir: None,
            }),
            settings_dir: RwLock::new(data_dir.clone()),
            data_dir,
            adaption_cfg: RwLock::new(adaption_cfg),
            http_client: reqwest::Client::new(),
            last_event_ts: Mutex::new(Instant::now() - Duration::from_secs(5)),
            started_at: Instant::now(),
            desktop_pet_shown: std::sync::atomic::AtomicBool::new(false),
        })
    }

    pub fn current_settings_dir(&self) -> PathBuf {
        self.settings_dir.read().unwrap().clone()
    }

    /// 起動してからの秒数（ドパる・セロるの時計）。ロックを取らないので、どこからでも呼べる
    pub fn now_sec(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    pub fn set_dialogue(&self, text: String, accent: Option<String>) {
        let mut g = self.inner.lock().unwrap();
        let acc = accent.unwrap_or_else(|| g.state.get_look().accent_color.to_string());
        say(&mut g, text, acc);
    }

    /// Adaption はクラウドプロキシ経由で常時オン（ローカルキーがあれば直接接続）
    pub fn adaption_enabled(&self) -> bool {
        true
    }

    pub fn spawn_adaption(self: &Arc<Self>, event_context: &str, force: bool) {
        let obs = {
            let mut g = self.inner.lock().unwrap();
            let now = Instant::now();
            if !force && now.duration_since(g.last_adaption_ts) < Duration::from_secs(45) {
                return;
            }
            g.last_adaption_ts = now;
            let look = g.state.get_look();
            AdaptionObservation {
                activity: g.last_result.activity.clone(),
                look_name: look.name.to_string(),
                prev_look_name: if event_context == "look_changed" { g.prev_look_name.clone() } else { String::new() },
                alignment: look.alignment.to_string(),
                dopa_level: g.state.dopa_level.round().clamp(0.0, 100.0) as u8,
                current_app: g.last_app_label.clone(),
                previous_app: g.prev_app_label.clone(),
                top_apps: g.state.get_top_apps(6),
                today_sero_sec: g.state.today_sero_sec as u64,
                today_dopa_sec: g.state.today_dopa_sec as u64,
                streak_sec: g.dopa_streak_sec.max(g.sero_streak_sec) as u64,
                event_context: event_context.to_string(),
                recent_dialogues: g.recent_dialogues.clone(),
            }
        };

        // spawn 前に設定をコピーしておく（読み取りロックはこの行の終わりで外れる）。
        // ロックを持ったまま await すると、その間設定の保存が待たされてしまう。
        let cfg = self.adaption_cfg.read().unwrap().clone();
        let rt = Arc::clone(self);
        tokio::spawn(async move {
            let advice = fetch_adaption_advice(&rt.http_client, &cfg, &obs).await;
            let mut g = rt.inner.lock().unwrap();
            let mut changed = false;
            if !advice.persona_title.is_empty() {
                g.state.persona_title = advice.persona_title;
                changed = true;
            }
            if !advice.hobbies.is_empty() {
                g.state.hobbies = advice.hobbies;
                changed = true;
            }
            if !advice.frenemy_line.is_empty() {
                g.state.frenemy_line = advice.frenemy_line;
                changed = true;
            }
            if changed {
                let p = g.save_path.clone();
                g.state.save(&p);
            }
            if !advice.dialogue.is_empty() {
                let acc = if advice.dialogue.starts_with("😏") {
                    "#818CF8".to_string()
                } else {
                    g.state.get_look().accent_color.to_string()
                };
                g.current_dialogue = advice.dialogue.clone();
                g.dialogue_accent = acc;
                g.dialogue_seq += 1;
                g.recent_dialogues.push(advice.dialogue);
                if g.recent_dialogues.len() > 5 {
                    g.recent_dialogues.remove(0);
                }
            }
        });
    }

    pub fn get_status_json(&self) -> Value {
        // Adaption の設定は inner のロックを取る前に読んでおく（ロックを入れ子にしない）
        let (
            adaption_enabled,
            adaption_model,
            adaption_model_source,
            adaption_key_source,
            adaption_key_hint,
        ) = {
            let cfg = self.adaption_cfg.read().unwrap();
            (
                cfg.enabled(),
                cfg.model.clone(),
                cfg.model_source.as_str(),
                cfg.key_source.as_str(),
                cfg.key_hint(),
            )
        };
        let g = self.inner.lock().unwrap();
        let look = g.state.get_look();
        let level = g.state.dopa_level.round().clamp(0.0, 100.0) as i64;
        // 見た目の図鑑。seen は一度でもなった見た目
        let looks: Vec<Value> = LOOKS
            .iter()
            .map(|l| {
                json!({
                    "look_id": l.look_id,
                    "name": l.name,
                    "title": l.title,
                    "alignment": l.alignment,
                    "min": l.min,
                    "max": l.max,
                    "accent_color": l.accent_color,
                    "seen": g.state.unlocked_forms.iter().any(|u| u == l.look_id),
                })
            })
            .collect();
        // きせかえのアイテム。持っていないもののなまえも見せる（何が拾えるか分かるように）
        let mut items: Vec<Value> = ITEMS
            .iter()
            .map(|it| {
                json!({
                    "id": it.id,
                    "name": it.name,
                    "slot": it.slot,
                    "side": it.side,
                    "rare": it.rare,
                    "owned": g.state.items_owned.iter().any(|o| o == it.id),
                })
            })
            .collect();
        let settings_dir = self.current_settings_dir();
        let scanned_skins = skins::scan_skins(&settings_dir);
        let skins_enabled = g.state.custom_skins_enabled;
        if skins_enabled {
            for ci in &scanned_skins.items {
                items.push(json!({
                    "id": ci.id,
                    "name": ci.name,
                    "slot": ci.slot,
                    "side": "custom",
                    "rare": false,
                    "owned": true,
                    "custom": true,
                    "file": ci.file,
                }));
            }
        }
        let custom_skins = json!({
            "enabled": skins_enabled,
            "dir": skins::skins_dir(&settings_dir).to_string_lossy().to_string(),
            "looks": if skins_enabled { scanned_skins.looks.clone() } else { std::collections::HashMap::new() },
            "look_count": scanned_skins.looks.len(),
            "item_count": scanned_skins.items.len(),
        });
        let explore = g.state.trip.as_ref().map(|t| {
            json!({
                "side": t.side,
                "remaining_sec": t.remaining(unix_now()),
                "total_sec": t.return_at.saturating_sub(t.started_at),
                "rare_ok": t.rare_ok,
            })
        });
        let top_apps: Vec<Value> = g
            .state
            .get_top_apps(5)
            .into_iter()
            .map(|(name, sec)| json!({"name": name, "sec": sec}))
            .collect();

        json!({
            "look_id": look.look_id,
            "name": look.name,
            "title": look.title,
            "description": look.description,
            "alignment": look.alignment,
            "accent_color": look.accent_color,
            "dopa_level": level,
            "balance": (g.state.balance * 100.0).round() / 100.0,
            "dopa_pt": g.state.dopa_pt(),
            "sero_pt": g.state.sero_pt(),
            "dopa_sec_mod": g.state.dopa_sec_mod(),
            "sero_sec_mod": g.state.sero_sec_mod(),
            "looks": looks,
            "items": items,
            "worn": {"head": g.state.worn_head, "face": g.state.worn_face},
            "explore": explore,
            "explore_cost": EXPLORE_COST_PT,
            "explore_trip_sec": EXPLORE_TRIP_SEC,
            "activity": g.last_result.activity,
            "process_name": g.last_result.process_name,
            "window_title": g.last_result.window_title.chars().take(48).collect::<String>(),
            "reason": g.last_result.reason,
            "paused": g.paused,
            "frenemy_enabled": g.state.frenemy_enabled,
            "frenemy_count": g.state.frenemy_count,
            "dialogue": g.current_dialogue,
            "dialogue_accent": g.dialogue_accent,
            "dialogue_seq": g.dialogue_seq,
            "persona_title": g.state.persona_title,
            "hobbies": g.state.hobbies,
            "top_apps": top_apps,
            "today_sero_sec": g.state.today_sero_sec as u64,
            "today_dopa_sec": g.state.today_dopa_sec as u64,
            "adaption_enabled": adaption_enabled,
            "adaption_model": adaption_model,
            "adaption_model_source": adaption_model_source,
            "adaption_default_model": DEFAULT_MODEL,
            "adaption_key_source": adaption_key_source,
            "adaption_key_hint": adaption_key_hint,
            "adopted": g.state.adopted,
            "pet_name": g.state.pet_name,
            "talk_level": g.state.talk_level,
            "show_taskbar": g.state.show_taskbar,
            "desktop_pet_shown": self.desktop_pet_shown.load(std::sync::atomic::Ordering::SeqCst),
            "custom_skins": custom_skins,
            "focus": g.focus,
            "souvenir": g.souvenir.as_ref().filter(|s| unix_now().saturating_sub(s.at_ts) <= 90),
            "report": {
                "today_sero_sec": g.state.today_sero_sec as u64,
                "today_dopa_sec": g.state.today_dopa_sec as u64,
                "week": g.state.get_week_report(),
                "apps": g.state.get_app_report(8),
            },
            "mischief": g.mischief.status_json(
                &g.state.mischief,
                g.state.frenemy_enabled,
                &g.state.gauges,
                g.state.frenemy_count,
            ),
            "bubble": g.mischief.bubble_json(),
            "update_info": g.update_info,
            "yt_command": {
                "id": g.yt_cmd_id,
                "action": g.yt_cmd_action,
            }
        })
    }

    pub fn spawn_update_check(self: &Arc<Self>) {
        {
            let mut g = self.inner.lock().unwrap();
            if g.update_info.status == "downloading" || g.update_info.status == "installing" {
                return;
            }
            g.update_info.status = "checking".into();
            g.update_info.error.clear();
        }
        let rt = Arc::clone(self);
        tokio::spawn(async move {
            let info = check_latest_release(&rt.http_client).await;
            let mut g = rt.inner.lock().unwrap();
            if info.available {
                g.current_dialogue = format!(
                    "🆕 新バージョン v{} が届いてるよ！上のボタンからアップデートしてね！",
                    info.latest_version
                );
                g.dialogue_accent = "#38BDF8".into();
                g.dialogue_seq += 1;
            }
            g.update_info = info;
        });
    }

    pub fn spawn_apply_update(self: &Arc<Self>) -> bool {
        let (url, name) = {
            let mut g = self.inner.lock().unwrap();
            if !g.update_info.available || g.update_info.download_url.is_empty() {
                return false;
            }
            if g.update_info.status == "downloading" || g.update_info.status == "installing" {
                return true;
            }
            g.update_info.status = "downloading".into();
            g.update_info.error.clear();
            (
                g.update_info.download_url.clone(),
                g.update_info.asset_name.clone(),
            )
        };
        let rt = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = download_and_install(&rt.http_client, &url, &name).await {
                let mut g = rt.inner.lock().unwrap();
                g.update_info.status = "error".into();
                g.update_info.error = err;
            }
        });
        true
    }

    pub fn handle_action(self: &Arc<Self>, data: &Value) -> Value {
        let action = data.get("action").and_then(|x| x.as_str()).unwrap_or("");
        match action {
            "pet" => {
                let adaption_enabled = self.adaption_cfg.read().unwrap().enabled();
                if adaption_enabled {
                    self.set_dialogue("……♪（なでられて反応を考え中…）".into(), None);
                }
                self.spawn_adaption("pet_clicked", true);
                json!({"ok": true})
            }
            "adapt_now" => {
                self.spawn_adaption("periodic", true);
                json!({"ok": true})
            }
            "toggle_pause" => {
                let mut g = self.inner.lock().unwrap();
                g.paused = !g.paused;
                json!({"ok": true, "paused": g.paused})
            }
            "toggle_frenemy" => {
                // ドパる・セロる全体のオン/オフ（名前は保存データの互換のため昔のまま）
                let now = self.now_sec();
                let mut g = self.inner.lock().unwrap();
                g.state.frenemy_enabled = !g.state.frenemy_enabled;
                let enabled = g.state.frenemy_enabled;
                if !enabled {
                    // 途中のものがあれば、すぐ片づける（次の見回りを待たない）
                    g.mischief.abort(now);
                }
                let p = g.save_path.clone();
                g.state.save(&p);
                drop(g);
                self.set_dialogue(
                    if enabled {
                        "ドパる・セロる ON！足りなくなったら、ちゃんと予告してからちょっかい出すね".into()
                    } else {
                        "ドパる・セロる OFF。おとなしく見守るね。".into()
                    },
                    None,
                );
                json!({"ok": true, "frenemy_enabled": enabled})
            }
            "explore_start" => {
                let side = data.get("side").and_then(|x| x.as_str()).unwrap_or("");
                let now = self.now_sec();
                let res = {
                    let mut g = self.inner.lock().unwrap();
                    let r = g.state.start_trip(side, unix_now()).map(|_| ());
                    if r.is_ok() {
                        // 出かけるので、途中のドパる・セロるは片づける（吹き出しが残らないように）
                        g.mischief.abort(now);
                        let p = g.save_path.clone();
                        g.state.save(&p);
                    }
                    r
                };
                match res {
                    Ok(()) => {
                        let scene = if side == "dopa" { "explore_dopa_go" } else { "explore_sero_go" };
                        let line = self.look_line(scene, "").unwrap_or_else(|| "いってきまーす！".into());
                        self.set_dialogue(line, None);
                        json!({"ok": true})
                    }
                    Err(e) => json!({"ok": false, "error": e}),
                }
            }
            "focus_start" => {
                let mins = data
                    .get("minutes")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(25)
                    .clamp(1, 120);
                let mut g = self.inner.lock().unwrap();
                g.focus = FocusSession {
                    active: true,
                    paused: false,
                    total_sec: mins * 60,
                    remaining_sec: mins * 60,
                    reward_pt: mins,
                    distracted: false,
                };
                say(
                    &mut g,
                    format!("{mins}分いっしょに集中しよ！となりで見守ってるね"),
                    "#10B981".into(),
                );
                json!({"ok": true})
            }
            "focus_toggle_pause" => {
                let mut g = self.inner.lock().unwrap();
                if g.focus.active {
                    g.focus.paused = !g.focus.paused;
                    let msg = if g.focus.paused {
                        "ちょっとひとやすみ…"
                    } else {
                        "集中さいかい！がんばろ〜"
                    };
                    say(&mut g, msg.into(), "#10B981".into());
                }
                json!({"ok": true})
            }
            "focus_stop" => {
                let mut g = self.inner.lock().unwrap();
                g.focus = FocusSession::default();
                say(&mut g, "集中タイマーを止めたよ。またいつでもね！".into(), "#64748B".into());
                json!({"ok": true})
            }
            "dismiss_souvenir" => {
                let mut g = self.inner.lock().unwrap();
                g.souvenir = None;
                json!({"ok": true})
            }
            "set_app_override" => {
                let app_name = data.get("app").and_then(|x| x.as_str()).unwrap_or("").trim();
                let category = data.get("category").and_then(|x| x.as_str()).unwrap_or("");
                if app_name.is_empty() || !matches!(category, "sero" | "neutral" | "dopa") {
                    return json!({"ok": false, "error": "invalid_override"});
                }
                let mut g = self.inner.lock().unwrap();
                g.state.app_overrides.insert(app_name.to_string(), category.to_string());
                let p = g.save_path.clone();
                g.state.save(&p);
                json!({"ok": true})
            }
            "wear_item" => {
                let id = data.get("item_id").and_then(|x| x.as_str()).unwrap_or("");
                let res: Result<String, String> = if id.starts_with("custom:") {
                    let scanned = skins::scan_skins(&self.current_settings_dir());
                    if let Some(ci) = scanned.items.iter().find(|it| it.id == id) {
                        let mut g = self.inner.lock().unwrap();
                        if ci.slot == "head" {
                            g.state.worn_head = Some(ci.id.clone());
                        } else {
                            g.state.worn_face = Some(ci.id.clone());
                        }
                        let p = g.save_path.clone();
                        g.state.save(&p);
                        Ok(ci.name.clone())
                    } else {
                        Err("そのカスタムスキンが見つかりません".into())
                    }
                } else {
                    let mut g = self.inner.lock().unwrap();
                    let r = g.state.wear(id).map(|it| it.name.to_string()).map_err(|e| e.to_string());
                    if r.is_ok() {
                        let p = g.save_path.clone();
                        g.state.save(&p);
                    }
                    r
                };
                match res {
                    Ok(name) => {
                        let line = self.look_line("dressup", &name).unwrap_or_else(|| format!("{name}、にあう？"));
                        self.set_dialogue(line, None);
                        json!({"ok": true})
                    }
                    Err(e) => json!({"ok": false, "error": e}),
                }
            }
            "take_off" => {
                let slot = data.get("slot").and_then(|x| x.as_str()).unwrap_or("");
                if slot != "head" && slot != "face" {
                    return json!({"ok": false, "error": "そのばしょには何もつけられません"});
                }
                let mut g = self.inner.lock().unwrap();
                g.state.take_off(slot);
                let p = g.save_path.clone();
                g.state.save(&p);
                json!({"ok": true})
            }
            "debug_set_level" => {
                let level = data.get("level").and_then(|x| x.as_f64()).unwrap_or(50.0).clamp(0.0, 100.0);
                let change = {
                    let mut g = self.inner.lock().unwrap();
                    let c = g.state.set_level_debug(level);
                    let p = g.save_path.clone();
                    g.state.save(&p);
                    c
                };
                match change {
                    Some(c) => self.on_look_change(c),
                    None => self.set_dialogue(format!("🛠 ドパの数値を {level:.0} にしたよ"), None),
                }
                json!({"ok": true})
            }
            "debug_finish_trip" => {
                let result = {
                    let mut g = self.inner.lock().unwrap();
                    let mut rng = rand::rng();
                    let r = g.state.finish_trip_now(&mut || rng.random::<f64>());
                    let p = g.save_path.clone();
                    g.state.save(&p);
                    r
                };
                match result {
                    Some(r) => self.on_trip_back(r),
                    None => self.set_dialogue("🛠 いまは探検に出ていないよ".into(), None),
                }
                json!({"ok": true})
            }
            "debug_add_points" => {
                let kind = data.get("kind").and_then(|x| x.as_str()).unwrap_or("dopa");
                let pts = data.get("points").and_then(|x| x.as_i64()).unwrap_or(1);
                {
                    let mut g = self.inner.lock().unwrap();
                    g.state.add_debug_points(kind, pts);
                    let p = g.save_path.clone();
                    g.state.save(&p);
                }
                let label = if kind == "sero" { "🌿 セロ" } else { "⚡ ドパ" };
                self.set_dialogue(format!("🛠 {label} {pts:+} pt！"), None);
                json!({"ok": true})
            }
            "yt_command" => {
                let cmd = data.get("command").and_then(|x| x.as_str()).unwrap_or("");
                if matches!(cmd, "speed_2x" | "scroll_shorts" | "sero_calm" | "browser_pet") {
                    {
                        let mut g = self.inner.lock().unwrap();
                        g.yt_cmd_id += 1;
                        g.yt_cmd_action = cmd.to_string();
                    }
                    let (msg, acc) = match cmd {
                        "speed_2x" => ("⚡ YouTube動画に「2倍速」指令を送ったぜ！", "#EC4899"),
                        "scroll_shorts" => ("⚡ YouTubeに「Shortsスクロール/おすすめ再生」指令を送ったぜ！", "#EC4899"),
                        // Chrome拡張が開いているページにキャラを出す（拡張の browser-pet.js が受け取る）
                        "browser_pet" => ("🌐 ブラウザにおじゃましに行くね！", "#38BDF8"),
                        _ => ("🌿 YouTubeに「0.75倍速＆モノクロ化」指令を送ったよ！", "#10B981"),
                    };
                    self.set_dialogue(msg.into(), Some(acc.into()));
                    json!({"ok": true})
                } else {
                    json!({"ok": false})
                }
            }
            "check_update" => {
                self.spawn_update_check();
                json!({"ok": true})
            }
            // apply_update（アップデートを入れる）と reset_growth（そだてなおす）は、
            // ブラウザの拡張からも届く HTTP では受けない。アプリの画面から Tauri コマンドで呼ぶ
            _ => json!({"ok": false, "error": "unknown_action"}),
        }
    }

    /// さいしょからそだてなおす（ポイントとアイテムを消す。なまえは残す）
    fn reset_growth(&self) {
        {
            let mut g = self.inner.lock().unwrap();
            g.state.reset_growth();
            let p = g.save_path.clone();
            g.state.save(&p);
        }
        self.set_dialogue("はじめからやり直したよ。またよろしくね！".into(), None);
    }

    /// いまの見た目で、場面 scene のセリフを1つ選ぶ
    fn look_line(&self, scene: &str, item: &str) -> Option<String> {
        let g = self.inner.lock().unwrap();
        g.state.pick_line(scene, "", item)
    }

    /// 見た目が変わったときに呼ぶ。新しい見た目の「〜に変わった」セリフを出し、
    /// Adaption がオンなら前の見た目も渡して一言を考えてもらう
    fn on_look_change(self: &Arc<Self>, c: LookChange) {
        {
            let mut g = self.inner.lock().unwrap();
            g.prev_look_name = c.prev.name.to_string();
            let scene = look::change_scene(c.prev.look_id, c.next.look_id);
            let line = g
                .state
                .pick_line(scene, "", "")
                .unwrap_or_else(|| format!("…あれ？「{}」になったみたい", c.next.name));
            say(&mut g, line, c.next.accent_color.to_string());
        }
        if self.adaption_enabled() {
            self.spawn_adaption("look_changed", true);
        }
    }

    /// 探検から帰ってきたときに呼ぶ。拾ったアイテムと「おでかけの土産話」を出す（Adaption 有効時はAI生成に差し替え）
    fn on_trip_back(self: &Arc<Self>, r: TripResult) {
        let now_ts = unix_now();
        let (req, acc) = {
            let mut g = self.inner.lock().unwrap();
            let look = g.state.get_look();
            let req = SouvenirRequest {
                look_id: look.look_id.to_string(),
                look_name: look.name.to_string(),
                alignment: look.alignment.to_string(),
                side: r.item.side.to_string(),
                item_name: r.item.name.to_string(),
                rare: r.item.rare,
                new_item: r.new_item,
                top_apps: g.state.get_top_apps(3),
            };
            let fallback = local_souvenir_fallback(&req, now_ts);
            let acc = look.accent_color.to_string();
            say(&mut g, fallback.text.clone(), acc.clone());
            g.souvenir = Some(fallback);
            (req, acc)
        };

        if self.adaption_enabled() {
            let rt = Arc::clone(self);
            tauri::async_runtime::spawn(async move {
                let cfg = rt.adaption_cfg.read().unwrap().clone();
                let story = fetch_souvenir_story(&rt.http_client, &cfg, &req, now_ts).await;
                let mut g = rt.inner.lock().unwrap();
                // まだ同じ帰還イベントの土産話が表示中なら AI 生成版に更新する
                if g.souvenir.as_ref().is_some_and(|s| s.at_ts == now_ts) {
                    if story.source == "adaption" {
                        say(&mut g, story.text.clone(), acc);
                    }
                    g.souvenir = Some(story);
                }
            });
        }
    }

    /// setup から1回だけ呼ぶ。設定フォルダを決め、旧保存先（exe の隣）からの移行をしてから
    /// adaption_settings.json を読み直す。失敗しても起動は止めない。
    pub fn init_settings_dir(&self, dir: PathBuf) {
        // 前のバージョンで exe の隣に保存したキーを引き継ぐ（コピーのみ。元は消さない）
        migrate_settings(&self.data_dir, &dir);
        let cfg = AdaptionConfig::load_settings(&dir);
        if let Ok(mut g) = self.settings_dir.write() {
            *g = dir;
        }
        if let Ok(mut g) = self.adaption_cfg.write() {
            *g = cfg;
        }
    }

    /// 設定画面からの保存。ファイルに書いたあと、実行中の設定を差し替える（再起動不要）。
    /// 戻り値にキー本体は入れない（マスクした末尾4文字だけ）。
    pub fn save_adaption_settings(
        &self,
        api_key: Option<String>,
        model: Option<String>,
        clear_key: bool,
    ) -> Result<Value, String> {
        // ロックはパスのコピーを取るまでだけ持つ
        let dir = self
            .settings_dir
            .read()
            .map_err(|_| "設定フォルダを確認できませんでした。アプリを再起動してください".to_string())?
            .clone();
        // 今のファイルが読めないときは保存を中止する（空扱いで上書きすると保存済みキーが消えるため）
        let mut settings = AdaptionSettings::load_strict(&dir)?;
        settings.apply_update(api_key, model, clear_key)?;
        settings.save(&dir)?;

        // ファイルも .env も読み直さず、手元の settings と環境変数（.env は起動時に読込済み）から作る
        let new_cfg = AdaptionConfig::from_settings_and_env(&settings);
        let summary = new_cfg.summary_json();
        let mut guard = self
            .adaption_cfg
            .write()
            .map_err(|_| "設定の反映に失敗しました。アプリを再起動してください".to_string())?;
        *guard = new_cfg;
        Ok(summary)
    }
}

/// ふだんのひとことを出す間隔（監視ループの回数。1回 = 2秒）。設定の「しゃべる量」で変わる
fn talk_ticks(level: &str) -> u32 {
    match level {
        "less" => 20,
        "more" => 4,
        _ => 8,
    }
}

async fn run_monitor_loop(runtime: Arc<AppRuntime>, pet_ctl: Arc<DesktopPetCtl>) {
    let mut last_poll = Instant::now();
    let mut last_save = Instant::now();
    let mut dialogue_ticks: u32 = 0;

    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let now = Instant::now();
        let dt = now.duration_since(last_poll).as_secs_f64().clamp(0.5, 10.0);
        last_poll = now;
        let now_sec = runtime.now_sec();

        // 前のウィンドウを読む前に確かめる：まだ飼っていない（同意の前）・一時停止中なら何も観察しない
        let paused_back: Option<Option<TripResult>> = {
            let mut g = runtime.inner.lock().unwrap();
            if !g.state.adopted {
                continue;
            }
            if g.paused {
                // 一時停止したら、途中のドパる・セロるも片づける（吹き出しが残らないように）
                if g.mischief.is_active() {
                    g.mischief.abort(now_sec);
                }
                // 一時停止中でも、探検の時刻が来たら帰ってくる（「あと 0:00」のまま止まらないように）
                let mut rng = rand::rng();
                let back = g.state.finish_trip_if_due(unix_now(), &mut || rng.random::<f64>());
                if back.is_some() {
                    let p = g.save_path.clone();
                    g.state.save(&p);
                }
                Some(back)
            } else {
                None
            }
        };
        if let Some(back) = paused_back {
            if let Some(r) = back {
                runtime.on_trip_back(r);
            }
            continue;
        }

        let info = get_active_window_info();
        let mut res = classify_window(&info);

        let mut trigger_adapt: Option<(&'static str, bool)> = None;
        let look_change: Option<LookChange>;
        let trip_back: Option<TripResult>;

        {
            let mut g = runtime.inner.lock().unwrap();
            // ロックを取り直すまでの間に一時停止・確認画面のやり直しがあったら、今回は何もしない
            if g.paused || !g.state.adopted {
                continue;
            }
            g.state.apply_app_override(&mut res);
            g.last_result = res.clone();

            // 集中タイマーの進行（15/25/50分）
            if g.focus.active && !g.focus.paused {
                let dec = dt.round().max(1.0) as u64;
                g.focus.remaining_sec = g.focus.remaining_sec.saturating_sub(dec);
                let is_dopa_now = res.activity == "dopa";
                if is_dopa_now && !g.focus.distracted {
                    say(
                        &mut g,
                        "もくもくタイムだよ〜！ドパ系アプリ開いちゃった…（しょんぼり）".into(),
                        "#EC4899".into(),
                    );
                }
                g.focus.distracted = is_dopa_now;
                if g.focus.remaining_sec == 0 {
                    let reward = g.focus.reward_pt;
                    g.focus = FocusSession::default();
                    g.state.sero_points += (reward as f64) * 60.0;
                    g.state.dopa_level = (g.state.dopa_level - 8.0).clamp(0.0, 100.0);
                    let p = g.save_path.clone();
                    g.state.save(&p);
                    say(
                        &mut g,
                        format!("集中おつかれさま！セロ +{reward}pt ごほうびだよ！"),
                        "#10B981".into(),
                    );
                }
            }

            let new_label = if !res.process_name.is_empty() {
                PetState::extract_safe_app_label(&res.process_name, &res.reason)
            } else {
                String::new()
            };
            // セリフの {app} に使う今のアプリ名。自分の画面（育成画面）を見ているときは入れない。
            // 「自分の画面か」は classify_window と同じ判定（reason）を使う。exe の名前だけで見ると、
            // 開発中（名前がちがう）やタイトルで判定した場合とずれるため
            let current_app = if res.reason == REASON_OWN_WINDOW {
                String::new()
            } else {
                new_label.clone()
            };
            let app_switched = !new_label.is_empty() && new_label != g.last_app_label;
            if app_switched {
                g.prev_app_label = g.last_app_label.clone();
                g.last_app_label = new_label;
            }

            let changed = g.state.apply_activity(&res.activity, dt, &res.process_name, &res.reason);
            // 探検から帰る時刻なら、アイテムを拾って帰ってくる（アプリを閉じている間に時刻が来ていても、ここで帰る）
            {
                let mut rng = rand::rng();
                trip_back = g.state.finish_trip_if_due(unix_now(), &mut || rng.random::<f64>());
            }
            if trip_back.is_some() {
                let p = g.save_path.clone();
                g.state.save(&p);
            }
            dialogue_ticks += 1;
            let look = g.state.get_look();

            // 探検中（と帰ってきたその回）は見た目の変化を口にしない。見た目と図鑑は state の中で変わっている。
            // 前の見た目だけは覚えておき、あとで Adaption に渡せるようにする
            let away = g.state.trip.is_some() || trip_back.is_some();
            look_change = if away {
                if let Some(c) = &changed {
                    g.prev_look_name = c.prev.name.to_string();
                }
                None
            } else {
                changed
            };
            if look_change.is_some() || trip_back.is_some() {
                // セリフはロックを外してから出す（下の on_look_change / on_trip_back）
                dialogue_ticks = 0;
            } else if g.state.trip.is_some() {
                // 探検中は画面にいないので、ふだんのひとことは言わない
            } else if app_switched && (res.activity == "sero" || res.activity == "dopa") {
                trigger_adapt = Some(("app_switched", false));
            } else if dialogue_ticks >= talk_ticks(&g.state.talk_level) {
                dialogue_ticks = 0;
                if let Some(line) = g.state.pick_dialogue(&res.activity, &current_app) {
                    say(&mut g, line, look.accent_color.to_string());
                }
            }

            if now.duration_since(last_save) >= Duration::from_secs(20) {
                let p = g.save_path.clone();
                g.state.save(&p);
                last_save = now;
                // しゃべる量が「少なめ」のときは、定期のひとこと（Adaption）は出さない
                if trigger_adapt.is_none() && g.state.trip.is_none() && g.state.talk_level != "less" {
                    trigger_adapt = Some(("periodic", false));
                }
            }

            // ドパ・セロの画面が続いている秒数（Adaption に「どれくらい続いているか」を伝えるのに使う）
            if res.activity == "dopa" {
                g.dopa_streak_sec += dt;
                g.sero_streak_sec = 0.0;
            } else if res.activity == "sero" {
                g.sero_streak_sec += dt;
                g.dopa_streak_sec = 0.0;
            } else {
                g.dopa_streak_sec = (g.dopa_streak_sec - dt * 0.5).max(0.0);
                g.sero_streak_sec = (g.sero_streak_sec - dt * 0.5).max(0.0);
            }

            // ── ドパる・セロる ──
            // 判断は mischief.rs にまかせて、ここは「今の様子」を渡して結果を反映するだけにする。
            // 設定はコピーを渡す（g の中の別々の場所を同時に借りるとややこしくなるため。小さいので軽い）
            let settings = g.state.mischief.clone();
            let ctx = TickCtx {
                now: now_sec,
                dt,
                activity: &res.activity,
                form_id: look.look_id,
                alignment: look.alignment,
                adopted: g.state.adopted,
                enabled: g.state.frenemy_enabled,
                // 探検中は画面にいないので、ドパる・セロるもしない
                pet_visible: pet_ctl.shown.load(SeqCst) && g.state.trip.is_none(),
                fullscreen: pet_ctl.fullscreen.load(SeqCst),
                input_idle_sec: info.idle_seconds,
                meeting: is_meeting_app(&res.process_name, &res.window_title),
                is_browser: is_browser_process(&res.process_name),
                app_label: &current_app,
                settings: &settings,
            };
            // rng はこのブロックの中だけで使う（await をまたいで持つとコンパイルが通らないため）
            let mut rng = rand::rng();
            let mut roll = || rng.random::<f64>();
            // MutexGuard 越しだと別々のフィールド（mischief と state.gauges）を同時に可変で借りられないので、
            // いったん中身への参照にする（こうすると Rust がフィールドごとに別の借用だと分かってくれる）
            let inner = &mut *g;
            let out = inner.mischief.tick(&ctx, &mut inner.state.gauges, &mut roll);
            if out.counted {
                inner.state.frenemy_count += 1;
            }
            if out.browser_dive {
                // Chrome 拡張の browser-pet.js が受け取る（デバッグタブの「ブラウザに呼ぶ」と同じ合図）
                inner.yt_cmd_id += 1;
                inner.yt_cmd_action = "browser_pet".into();
            }
        }

        if let Some(c) = look_change {
            runtime.on_look_change(c);
        }
        if let Some(r) = trip_back {
            runtime.on_trip_back(r);
        }
        if let Some((ctx, force)) = trigger_adapt {
            runtime.spawn_adaption(ctx, force);
        }
    }
}

/// 登録したゲームを開く。「あそぶ」ボタンが押されたときだけ呼ぶ。
/// cmd /C start ではなく explorer.exe に引数として渡す（& などがコマンドとして読まれないように）。
/// explorer.exe は steam:// などのアドレスも .exe / .lnk / .url も、Windows の関連付けどおりに開いてくれる
fn launch_game(game: &GameEntry) -> bool {
    // 保存のときに確かめているが、念のためもう一度確かめてから開く
    if validate_game(&game.name, &game.target).is_err() {
        return false;
    }
    std::process::Command::new("explorer.exe").arg(&game.target).spawn().is_ok()
}

#[tauri::command]
fn toggle_main_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(false);
        if visible {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            clamp_webview_to_work_area(&win);
            let _ = win.set_focus();
        }
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// デスクトップペット（試作）を出すか。ミニバーの肉球ボタンから呼ぶ
#[tauri::command]
fn set_desktop_pet(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    ctl: tauri::State<'_, Arc<DesktopPetCtl>>,
    enabled: bool,
) -> bool {
    ctl.enabled.store(enabled, SeqCst);
    if !enabled {
        ctl.shown.store(false, SeqCst);
        runtime.desktop_pet_shown.store(false, SeqCst);
        for label in ["pet", "bubble"] {
            if let Some(w) = app.get_webview_window(label) {
                desktop_pet::hide_immediately(&w);
            }
        }
    }
    enabled
}

#[tauri::command]
fn get_desktop_pet(ctl: tauri::State<'_, Arc<DesktopPetCtl>>) -> bool {
    ctl.enabled.load(SeqCst)
}

/// デスクトップペットの画像でマウスが押された。
/// ここからは Rust 側がカーソルを追いかけて、ボタンが離されるまで一緒に動かす
#[tauri::command]
fn desktop_pet_grab(ctl: tauri::State<'_, Arc<DesktopPetCtl>>) {
    ctl.request_grab();
}

/// デバッグタブの「デスクトップに呼ぶ」ボタン。ペットをオンにして画面の真ん中に出す
#[tauri::command]
fn desktop_pet_summon(ctl: tauri::State<'_, Arc<DesktopPetCtl>>) {
    ctl.request_summon();
}

/// デバッグタブの「近くのウィンドウに乗せる」ボタン。見つけたウィンドウの一覧をターミナルに出す
#[tauri::command]
fn desktop_pet_jump(ctl: tauri::State<'_, Arc<DesktopPetCtl>>) {
    ctl.request_jump();
}

/// 設定タブの「保存」ボタンから呼ばれる。
/// ローカルHTTP API（拡張機能からも届く）ではなく Tauri コマンドにしているのは、
/// アプリ自身の画面からしかキーを書き換えられないようにするため。
/// JS 側の引数名は camelCase: invoke("save_adaption_settings", { apiKey, model, clearKey })
#[tauri::command]
fn save_adaption_settings(
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    api_key: Option<String>,
    model: Option<String>,
    clear_key: bool,
) -> Result<Value, String> {
    runtime.save_adaption_settings(api_key, model, clear_key)
}

// ───────── 初回の確認画面・ドパる・セロる ─────────
// どれもローカル HTTP API ではなく Tauri コマンドにしている。
// HTTP（127.0.0.1:18429）はブラウザのページからも届きうるので、
// 「飼う」「ゲームを開く」「設定の保存」「吹き出しのボタン」をよそのページから押せないようにするため。

/// 初回の「本当にこの子を飼いますか？」の答え。JS: invoke("adopt_pet", { accept })
/// true：飼う（ゲージ満タンで始め、ミニバーとデスクトップペットを出す）
/// false：アプリを終わる（保存しないので、次の起動でまた聞かれる）
#[tauri::command]
fn adopt_pet(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    ctl: tauri::State<'_, Arc<DesktopPetCtl>>,
    accept: bool,
) -> bool {
    if !accept {
        app.exit(0);
        return false;
    }
    {
        let mut g = runtime.inner.lock().unwrap();
        g.state.adopted = true;
        g.state.gauges = Default::default();
        let p = g.save_path.clone();
        g.state.save(&p);
    }
    ctl.enabled.store(true, SeqCst);
    let show_taskbar = runtime.inner.lock().unwrap().state.show_taskbar;
    if show_taskbar {
        if let Some(tb) = app.get_webview_window("taskbar") {
            let _ = tb.show();
        }
    }
    // set_dialogue は中でロックを取るので、上のブロックでロックを外してから呼ぶ
    runtime.set_dialogue("……コトッ（よろしくね、と言っている気がする）".into(), None);
    true
}

/// デバッグタブの「確認画面をもう一度出す」。JS: invoke("debug_reset_adoption")
#[tauri::command]
fn debug_reset_adoption(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    ctl: tauri::State<'_, Arc<DesktopPetCtl>>,
) {
    let now = runtime.now_sec();
    {
        let mut g = runtime.inner.lock().unwrap();
        g.state.adopted = false;
        g.mischief.abort(now);
        let p = g.save_path.clone();
        g.state.save(&p);
    }
    ctl.enabled.store(false, SeqCst);
    if let Some(tb) = app.get_webview_window("taskbar") {
        let _ = tb.hide();
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.show();
        let _ = main_win.unminimize();
        let _ = main_win.set_focus();
    }
}

/// 設定タブの「ドパる・セロる」の保存。JS: invoke("save_mischief_settings", { settings })
/// settings = { enabled, frequency, kinds: {id: bool…}, game: {name, target} | null, youtube?: {…} }
/// youtube は書いたところだけ上書き（無ければ今のまま）。中身は mischief.rs の YoutubeSettings
/// 戻り値は status の "mischief" と同じ形
#[tauri::command]
fn save_mischief_settings(runtime: tauri::State<'_, Arc<AppRuntime>>, settings: Value) -> Result<Value, String> {
    let current = runtime.inner.lock().unwrap().state.mischief.clone();
    let (enabled, new_settings) = parse_settings_input(&settings, &current)?;
    // ファイルが本当にあるかは、ロックを持たずに確かめる（ディスクを読むので少し時間がかかることがある）。
    // 前と同じゲームのままのとき（スイッチ1つだけ変えたときなど）は確かめない。
    // あとでファイルが動いていても、ほかの設定が保存できなくならないように
    if let Some(game) = new_settings.game.as_ref().filter(|g| current.game.as_ref() != Some(*g)) {
        if is_windows_abs_path(&game.target) && !Path::new(&game.target).exists() {
            return Err("その場所にファイルが見つかりません。場所をもう一度確かめてね".into());
        }
    }
    let now = runtime.now_sec();
    let mut g = runtime.inner.lock().unwrap();
    g.state.frenemy_enabled = enabled;
    g.state.mischief = new_settings;
    if !enabled {
        g.mischief.abort(now);
    }
    let p = g.save_path.clone();
    g.state.save(&p);
    let summary = g.mischief.status_json(&g.state.mischief, g.state.frenemy_enabled, &g.state.gauges, g.state.frenemy_count);
    Ok(summary)
}

/// 設定ウィンドウの YouTube の「今すぐ試す」。JS: invoke("try_youtube_mischief", { kind })
/// kind は "speed" | "skip" | "seek" | "calm"。Chrome拡張に yt_command（action "yt_try:種類"）で合図を出す。
/// 拡張は、間隔や見た目に関係なく、予告から始めて今の設定どおりに1回だけやる（撮影のとき用）。
/// HTTP（ブラウザのページからも届く）では受けないよう、Tauri コマンドにしている
#[tauri::command]
fn try_youtube_mischief(runtime: tauri::State<'_, Arc<AppRuntime>>, kind: String) -> Result<(), String> {
    if !YT_KINDS.contains(&kind.as_str()) {
        return Err(format!("知らない種類です: {kind}"));
    }
    let mut g = runtime.inner.lock().unwrap();
    g.yt_cmd_id += 1;
    g.yt_cmd_action = format!("yt_try:{kind}");
    Ok(())
}

/// 設定タブが、登録したゲームの名前と起動先を読むためのコマンド。JS: invoke("get_mischief_game")
/// 起動先（C:\Users\ユーザー名\… のようにユーザー名が入りうる）は HTTP の /status には出さず、
/// アプリ自身の画面からだけ読めるようにしている
#[tauri::command]
fn get_mischief_game(runtime: tauri::State<'_, Arc<AppRuntime>>) -> Option<GameEntry> {
    runtime.inner.lock().unwrap().state.mischief.game.clone()
}

/// 吹き出しのボタンが押された。JS: invoke("bubble_answer", { bubbleId, choice })
/// choice は "later" | "play" | "decline" | "breathe"。古い吹き出しへの答えなら false
#[tauri::command]
fn bubble_answer(runtime: tauri::State<'_, Arc<AppRuntime>>, bubble_id: u64, choice: String) -> bool {
    let now = runtime.now_sec();
    let (accepted, game) = {
        let mut g = runtime.inner.lock().unwrap();
        let mut rng = rand::rng();
        let mut roll = || rng.random::<f64>();
        // 上の run_monitor_loop と同じく、別々のフィールドを同時に可変で借りるため中身への参照にする
        let inner = &mut *g;
        let out = inner.mischief.answer(bubble_id, &choice, now, &mut inner.state.gauges, &mut roll);
        if out.counted {
            inner.state.frenemy_count += 1;
            let p = inner.save_path.clone();
            inner.state.save(&p);
        }
        (out.accepted, out.launch_game)
    };
    // ゲームを開くのはロックを外してから（プロセスの起動を待つ間、ほかを止めないように）
    if let Some(game) = game {
        if !launch_game(&game) {
            runtime.set_dialogue(format!("あれ…「{}」を開けなかった。設定を確かめてね", game.name), None);
        }
    }
    accepted
}

/// 隠しデバッグタブの「今すぐ: ○○」「ゲージを空にする」。JS: invoke("debug_mischief", { kind })
/// kind は種類の id か "drain"。うまくいかなかったときは理由を Err で返す
#[tauri::command]
fn debug_mischief(
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    ctl: tauri::State<'_, Arc<DesktopPetCtl>>,
    kind: String,
) -> Result<(), String> {
    let now = runtime.now_sec();
    let mut g = runtime.inner.lock().unwrap();
    // 全体がオフのときは、デバッグでも動かさない（オフにした人の画面で吹き出しが出ないように）。
    // オフのままだと次の見回りですぐ止まってしまい、試せたように見えないためでもある
    if !g.state.frenemy_enabled {
        return Err("ドパる・セロるが全体でオフになっています".into());
    }
    if kind == "drain" {
        g.state.gauges.drain();
        return Ok(());
    }
    if g.state.trip.is_some() {
        return Err("いまは探検に出かけています".into());
    }
    // ペットが出ていないと次の見回りで止まってしまうので、デバッグのときは出しておく
    ctl.enabled.store(true, SeqCst);
    let look = g.state.get_look();
    let settings = g.state.mischief.clone();
    let app_label = g.last_app_label.clone();
    let activity = g.last_result.activity.clone();
    let ctx = TickCtx {
        now,
        dt: 0.0,
        activity: &activity,
        form_id: look.look_id,
        alignment: look.alignment,
        adopted: g.state.adopted,
        enabled: true,
        pet_visible: true,
        fullscreen: false,
        input_idle_sec: 60.0,
        meeting: false,
        is_browser: true,
        app_label: &app_label,
        settings: &settings,
    };
    let mut rng = rand::rng();
    let mut roll = || rng.random::<f64>();
    g.mischief.force_start(&kind, &ctx, &mut roll).map(|_| ())
}

/// 設定の別ウィンドウを開く（部屋の歯車ボタン）。JS: invoke("open_settings_window")
#[tauri::command]
fn open_settings_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        clamp_webview_to_work_area(&win);
        let _ = win.set_focus();
    }
}

/// 設定の「この子」「アプリ」の保存。JS: invoke("save_app_settings", { settings })
/// settings = { pet_name?, talk_level?, show_taskbar? }（書いたものだけ変える）
/// 戻り値は { pet_name, talk_level, show_taskbar }
#[tauri::command]
fn save_app_settings(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    settings: Value,
) -> Result<Value, String> {
    // 先に全部たしかめてから変える（途中でまちがいが見つかったときに、半分だけ変わらないように）
    let pet_name = match settings.get("pet_name") {
        Some(v) => Some(clean_pet_name(v.as_str().ok_or("なまえは文字で入れてください")?)),
        None => None,
    };
    let talk_level = match settings.get("talk_level") {
        Some(v) => {
            let lv = v.as_str().unwrap_or("");
            if !TALK_LEVELS.contains(&lv) {
                return Err("しゃべる量は 少なめ・ふつう・多め から選んでください".into());
            }
            Some(lv.to_string())
        }
        None => None,
    };
    let show = match settings.get("show_taskbar") {
        Some(v) => Some(v.as_bool().ok_or("タスクバーの設定はオンかオフで入れてください")?),
        None => None,
    };
    let (show_taskbar, adopted, out) = {
        let mut g = runtime.inner.lock().unwrap();
        if let Some(n) = pet_name {
            g.state.pet_name = n;
        }
        if let Some(lv) = talk_level {
            g.state.talk_level = lv;
        }
        if let Some(b) = show {
            g.state.show_taskbar = b;
        }
        let p = g.save_path.clone();
        g.state.save(&p);
        let out = json!({
            "pet_name": g.state.pet_name,
            "talk_level": g.state.talk_level,
            "show_taskbar": g.state.show_taskbar,
        });
        (g.state.show_taskbar, g.state.adopted, out)
    };
    // 小さい部屋（ミニバー）の出し入れ。飼う前（確認画面）は出さない
    if let Some(tb) = app.get_webview_window("taskbar") {
        if show_taskbar && adopted {
            let _ = tb.show();
        } else {
            let _ = tb.hide();
        }
    }
    // 小さい部屋をしまうときに部屋（main）も隠れていると、どこからも戻せなくなる。
    // だから部屋を出しておく（最小化されていても戻す）
    if !show_taskbar {
        if let Some(main_win) = app.get_webview_window("main") {
            if !main_win.is_visible().unwrap_or(true) {
                let _ = main_win.show();
            }
        }
    }
    Ok(out)
}

/// 「パソコンを起動したら開く」がオンか。JS: invoke("get_autostart")
/// reg.exe を待つので、画面が止まらないように別のスレッドで動かす
#[tauri::command]
async fn get_autostart() -> bool {
    tauri::async_runtime::spawn_blocking(autostart::is_enabled).await.unwrap_or(false)
}

/// 「パソコンを起動したら開く」を切りかえる。JS: invoke("set_autostart", { enabled })
#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || autostart::set_enabled(enabled))
        .await
        .map_err(|e| format!("設定を変えられませんでした: {e}"))?
}

/// 設定の「さいしょからそだてなおす」。JS: invoke("reset_growth")
#[tauri::command]
fn reset_growth(runtime: tauri::State<'_, Arc<AppRuntime>>) {
    runtime.reset_growth();
}

/// 設定の「あたらしくする」（アップデートを入れる）。JS: invoke("apply_update")
#[tauri::command]
fn apply_update(runtime: tauri::State<'_, Arc<AppRuntime>>) -> bool {
    runtime.spawn_apply_update()
}

/// adaption_settings.json の置き場所。Windows では %APPDATA%\com.dopasero.pet（identifier）。
/// 取れない・作れないときは今まで通り data_dir（exe の隣）にする
fn resolve_settings_dir(app: &tauri::App, fallback: &Path) -> PathBuf {
    match app.path().app_data_dir() {
        Ok(dir) if std::fs::create_dir_all(&dir).is_ok() => dir,
        _ => fallback.to_path_buf(),
    }
}

fn position_windows(app: &tauri::App) {
    if let Some(tb) = app.get_webview_window("taskbar") {
        let monitor = tb
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| tb.primary_monitor().ok().flatten());
        if let Some(monitor) = monitor {
            let work = monitor.work_area();
            let scale = monitor.scale_factor();
            let tb_w = (268.0 * scale) as i32;
            let tb_h = (46.0 * scale) as i32;
            let margin_x = (20.0 * scale) as i32;

            // Taskbar Hero 方式: Windows タスクバー（Shell_TrayWnd）の座標を直接読んで、
            // タスクバーの中（右側のトレイ・時計の少し左）にピタッと乗せる
            let (tx, ty) = if let Some((l, top, r, bottom)) = win32::get_taskbar_rect() {
                let tray_reserve = (280.0 * scale) as i32;
                let x = (r - tb_w - tray_reserve).max(l + (16.0 * scale) as i32);
                let y = top + ((bottom - top) - tb_h) / 2;
                (x, y)
            } else {
                let x = work.position.x + work.size.width as i32 - tb_w - margin_x;
                let y = work.position.y + work.size.height as i32 - tb_h - 4;
                (x.max(work.position.x), y.max(work.position.y))
            };
            let _ = tb.set_position(PhysicalPosition::new(tx, ty));

            if let Some(main_win) = app.get_webview_window("main") {
                let mw = (760.0 * scale) as i32;
                let mh = (470.0 * scale) as i32;
                let mx = work.position.x + work.size.width as i32 - mw - margin_x;
                let my = work.position.y + work.size.height as i32 - mh - (12.0 * scale) as i32;
                let _ = main_win.set_position(PhysicalPosition::new(
                    mx.max(work.position.x + 8),
                    my.max(work.position.y + 8),
                ));
            }
        }
    }
}

fn clamp_pos_to_monitor(
    pos: PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
    monitor: &tauri::Monitor,
) -> Option<PhysicalPosition<i32>> {
    let wa = monitor.work_area();
    let min_x = wa.position.x;
    let min_y = wa.position.y;
    let max_x = (wa.position.x + wa.size.width as i32 - size.width as i32).max(min_x);
    let max_y = (wa.position.y + wa.size.height as i32 - size.height as i32).max(min_y);

    let clamped_x = pos.x.clamp(min_x, max_x);
    let clamped_y = pos.y.clamp(min_y, max_y);
    if clamped_x != pos.x || clamped_y != pos.y {
        Some(PhysicalPosition::new(clamped_x, clamped_y))
    } else {
        None
    }
}

fn clamp_window_to_work_area(win: &tauri::Window) {
    let Some(monitor) = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten())
    else {
        return;
    };
    let Ok(pos) = win.outer_position() else {
        return;
    };
    let Ok(size) = win.outer_size() else {
        return;
    };
    if let Some(next) = clamp_pos_to_monitor(pos, size, &monitor) {
        let _ = win.set_position(next);
    }
}

fn clamp_webview_to_work_area(win: &tauri::WebviewWindow) {
    let Some(monitor) = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten())
    else {
        return;
    };
    let Ok(pos) = win.outer_position() else {
        return;
    };
    let Ok(size) = win.outer_size() else {
        return;
    };
    if let Some(next) = clamp_pos_to_monitor(pos, size, &monitor) {
        let _ = win.set_position(next);
    }
}

/// ×ボタン以外で閉じられたときの後片付け（on_window_event から別スレッドで呼ぶ）。
/// 部屋の ✕（App.tsx の closeWindow）と同じ動きにする。ただし確認画面のときだけは ✕ とちがう。
/// - 確認画面（まだ飼っていない）の部屋：アプリごと終わる（✕ は最小化）。前からこの動き。
///   このときミニバーは隠れているので、部屋だけ消すと画面に何も無いのにプロセスだけ残ってしまう
/// - 小さい部屋（ミニバー）が出ている：部屋を隠す（小さい部屋から開ける）
/// - 小さい部屋が出ていない：最小化する（消すと、どこからも開けなくなるので）
/// - 設定ウィンドウ：隠すだけ（歯車でまた開ける）
fn handle_close_request(app: &tauri::AppHandle, label: &str) {
    let Some(win) = app.get_webview_window(label) else {
        return;
    };
    if label == "settings" {
        let _ = win.hide();
        return;
    }
    // ロックは中身をコピーする間だけ持つ（持ったままウィンドウを動かさない）。
    // ロックが壊れて読めないときは最小化にする（隠すと、ミニバーがオフならどこからも戻せないため）
    let (adopted, show_taskbar) = app
        .state::<Arc<AppRuntime>>()
        .inner
        .lock()
        .map(|g| (g.state.adopted, g.state.show_taskbar))
        .unwrap_or((true, false));
    if !adopted {
        app.exit(0);
    } else if show_taskbar {
        let _ = win.hide();
    } else {
        let _ = win.minimize();
    }
}

/// Windows のドラッグ移動ループ中は Moved 内の set_position がマウス位置に上書きされるため、
/// 最後の Moved から 120ms 後（ドラッグ終了後）にも確実にタスクバーの上へ押し戻す。
static LAST_MOVE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn schedule_post_drag_clamp(win: &tauri::Window) {
    let seq = LAST_MOVE_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let app = win.app_handle().clone();
    let label = win.label().to_string();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        if LAST_MOVE_SEQ.load(std::sync::atomic::Ordering::SeqCst) != seq {
            return;
        }
        if let Some(w) = app.get_webview_window(&label) {
            clamp_webview_to_work_area(&w);
        }
    });
}

#[tauri::command]
fn open_skins_folder(runtime: tauri::State<'_, Arc<AppRuntime>>) -> Result<String, String> {
    skins::open_skins_folder(&runtime.current_settings_dir())
}

#[tauri::command]
fn set_custom_skins_enabled(
    runtime: tauri::State<'_, Arc<AppRuntime>>,
    enabled: bool,
) -> Result<bool, String> {
    let mut g = runtime.inner.lock().unwrap();
    g.state.custom_skins_enabled = enabled;
    let p = g.save_path.clone();
    g.state.save(&p);
    Ok(enabled)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let runtime = AppRuntime::new();
    let rt_api = Arc::clone(&runtime);
    let rt_mon = Arc::clone(&runtime);
    let rt_upd = Arc::clone(&runtime);
    // runtime は .manage に move するので、setup で使う分を先に作っておく
    let rt_setup = Arc::clone(&runtime);
    let rt_pet = Arc::clone(&runtime);
    // まだ飼っていない（初回の確認画面の前）ならデスクトップペットは出さない
    let adopted = runtime.inner.lock().unwrap().state.adopted;
    // デスクトップペット。飼っていれば最初からオン。ミニバーの肉球ボタンでオフにできる
    let pet_ctl = DesktopPetCtl::new(adopted);
    let pet_ctl_setup = Arc::clone(&pet_ctl);
    let pet_ctl_mon = Arc::clone(&pet_ctl);

    tauri::Builder::default()
        // Tauri コマンドから State<Arc<AppRuntime>> として受け取れるように登録
        .manage(runtime)
        .manage(pet_ctl)
        .invoke_handler(tauri::generate_handler![
            toggle_main_window,
            quit_app,
            save_adaption_settings,
            set_desktop_pet,
            get_desktop_pet,
            desktop_pet_grab,
            desktop_pet_summon,
            desktop_pet_jump,
            adopt_pet,
            debug_reset_adoption,
            save_mischief_settings,
            get_mischief_game,
            try_youtube_mischief,
            bubble_answer,
            debug_mischief,
            open_settings_window,
            save_app_settings,
            get_autostart,
            set_autostart,
            reset_growth,
            apply_update,
            open_skins_folder,
            set_custom_skins_enabled
        ])
        .on_window_event(|win, event| {
            // ×ボタン以外（Alt+F4・タスクバーの「ウィンドウを閉じる」など）で閉じられたとき。
            // ここ（閉じる知らせの処理の最中）では「閉じるのを止める」だけにして、すぐ返す。
            // 前はこの中でその場で隠していて、×以外で閉じるとアプリ全体が固まっていた。
            // 隠す・最小化する・終わるは、×ボタン（JS の hide）と同じように別スレッドから頼む。
            // 別スレッドから頼むと、閉じる知らせの処理が終わってから順番に実行される。
            // （run_on_main_thread は使わない。メインスレッドから呼ぶとその場で実行されて、元に戻ってしまう）
            if win.label() == "main" || win.label() == "settings" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let app = win.app_handle().clone();
                    let label = win.label().to_string();
                    tauri::async_runtime::spawn(async move {
                        handle_close_request(&app, &label);
                    });
                    return;
                }
            }
            // ペット・吹き出し・タスクバーミニバーはタスクバー領域にも置けるよう work_area 押し戻しの対象外
            if win.label() == "pet" || win.label() == "bubble" || win.label() == "taskbar" {
                return;
            }
            if let tauri::WindowEvent::Moved(_) = event {
                clamp_window_to_work_area(win);
                schedule_post_drag_clamp(win);
            }
        })
        .setup(move |app| {
            position_windows(app);
            // ミニバーは最初は隠してある（tauri.conf.json）。飼っていて、設定でオンのときだけ出す
            // （オフにしているのに一瞬だけ見えることがないように）
            if let Some(tb) = app.get_webview_window("taskbar") {
                if let Ok(hwnd) = tb.hwnd() {
                    win32::apply_taskbar_overlay_style(hwnd.0 as isize);
                }
                if adopted && rt_setup.inner.lock().unwrap().state.show_taskbar {
                    let _ = tb.show();
                    if let Ok(hwnd) = tb.hwnd() {
                        win32::raise_above_taskbar(hwnd.0 as isize);
                    }
                }
            }
            // Taskbar Hero 方式: Windows 11 のタスクバーより常に前面を維持する軽量ループ (250ms)
            let app_tb = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    if let Some(tb) = app_tb.get_webview_window("taskbar") {
                        if tb.is_visible().unwrap_or(false) {
                            if let Ok(hwnd) = tb.hwnd() {
                                win32::raise_above_taskbar(hwnd.0 as isize);
                            }
                        }
                    }
                }
            });
            if !adopted {
                // 初回の確認画面：ミニバーは隠し、メインの画面を前に出して「飼いますか？」を見せる
                if let Some(tb) = app.get_webview_window("taskbar") {
                    let _ = tb.hide();
                }
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
            }
            // 設定フォルダを決めてキーを読み直す（local API と監視ループが動き出す前に）
            let settings_dir = resolve_settings_dir(app, &rt_setup.data_dir);
            rt_setup.init_settings_dir(settings_dir);
            tauri::async_runtime::spawn(async move {
                local_api::start_local_api(rt_api).await;
            });
            tauri::async_runtime::spawn(async move {
                run_monitor_loop(rt_mon, pet_ctl_mon).await;
            });
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(2)).await;
                rt_upd.spawn_update_check();
            });
            desktop_pet::start(app.handle().clone(), pet_ctl_setup, rt_pet);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DOPA vs SERO Tauri application");
}
