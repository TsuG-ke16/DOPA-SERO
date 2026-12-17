#![recursion_limit = "256"]

mod adaption;
mod desktop_pet;
mod local_api;
mod pet_sim;
mod state;
mod updater;
mod win32;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use rand::Rng;
use serde_json::{json, Value};
use tauri::{Manager, PhysicalPosition};

use crate::adaption::{
    fetch_adaption_advice, migrate_settings, AdaptionConfig, AdaptionObservation, AdaptionSettings,
    DEFAULT_MODEL,
};
use crate::desktop_pet::DesktopPetCtl;
use crate::state::{classify_window, resolve_data_dir, Classification, PetState, FORMS};
use crate::updater::{check_latest_release, download_and_install, UpdateInfo};
use crate::win32::{close_browser_tab, get_active_window_info, is_browser_process, minimize_window, open_url};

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
    pub frenemy_cooldown_sec: f64,
    pub last_frenemy_ts: Instant,
    pub last_app_label: String,
    pub prev_app_label: String,
    pub yt_cmd_id: u64,
    pub yt_cmd_action: String,
    pub pending_frenemy: Option<Value>,
    pub frenemy_seq: u64,
    pub recent_dialogues: Vec<String>,
    pub last_adaption_ts: Instant,
    pub update_info: UpdateInfo,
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
}

impl AppRuntime {
    pub fn new() -> Arc<Self> {
        let data_dir = resolve_data_dir();
        let save_path = data_dir.join("save_data.json");
        // ここでは .env だけで作る。設定ファイルは setup で init_settings_dir が読む
        let adaption_cfg = AdaptionConfig::load_env(&data_dir);
        let state = PetState::load(&save_path);
        let init_dialogue = state.pick_dialogue("neutral");
        let init_accent = state.get_form().accent_color.to_string();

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
                frenemy_cooldown_sec: 45.0,
                last_frenemy_ts: Instant::now() - Duration::from_secs(35),
                last_app_label: String::new(),
                prev_app_label: String::new(),
                yt_cmd_id: 0,
                yt_cmd_action: String::new(),
                pending_frenemy: None,
                frenemy_seq: 0,
                recent_dialogues: Vec::new(),
                last_adaption_ts: Instant::now() - Duration::from_secs(60),
                update_info: UpdateInfo::default(),
            }),
            settings_dir: RwLock::new(data_dir.clone()),
            data_dir,
            adaption_cfg: RwLock::new(adaption_cfg),
            http_client: reqwest::Client::new(),
            last_event_ts: Mutex::new(Instant::now() - Duration::from_secs(5)),
        })
    }

    pub fn set_dialogue(&self, text: String, accent: Option<String>) {
        let mut g = self.inner.lock().unwrap();
        let acc = accent.unwrap_or_else(|| g.state.get_form().accent_color.to_string());
        g.current_dialogue = text.clone();
        g.dialogue_accent = acc;
        g.dialogue_seq += 1;
        g.recent_dialogues.push(text);
        if g.recent_dialogues.len() > 5 {
            g.recent_dialogues.remove(0);
        }
    }

    pub fn spawn_adaption(self: &Arc<Self>, event_context: &str, force: bool) {
        let obs = {
            let mut g = self.inner.lock().unwrap();
            let now = Instant::now();
            if !force && now.duration_since(g.last_adaption_ts) < Duration::from_secs(45) {
                return;
            }
            g.last_adaption_ts = now;
            let form = g.state.get_form();
            AdaptionObservation {
                activity: g.last_result.activity.clone(),
                form_name: form.name.to_string(),
                alignment: form.alignment.to_string(),
                balance: g.state.balance,
                current_app: g.last_app_label.clone(),
                previous_app: g.prev_app_label.clone(),
                top_apps: g.state.get_top_apps(6),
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
            if let Some(cd) = advice.frenemy_cooldown_sec {
                g.frenemy_cooldown_sec = cd;
            }
            if changed {
                let p = g.save_path.clone();
                g.state.save(&p);
            }
            if !advice.dialogue.is_empty() {
                let acc = if advice.dialogue.starts_with("😏") {
                    "#818CF8".to_string()
                } else {
                    g.state.get_form().accent_color.to_string()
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
        let form = g.state.get_form();
        let (evo_ratio, evo_rem) = g.state.get_next_stage_progress();
        let dopa_pct = ((100.0 - g.state.balance) / 2.0).clamp(0.0, 100.0).round() as i64;
        let sero_pct = 100 - dopa_pct;
        let all_forms: Vec<Value> = FORMS
            .iter()
            .map(|f| {
                json!({
                    "form_id": f.form_id,
                    "name": f.name,
                    "stage": f.stage,
                    "alignment": f.alignment,
                    "accent_color": f.accent_color,
                })
            })
            .collect();
        let top_apps: Vec<Value> = g
            .state
            .get_top_apps(5)
            .into_iter()
            .map(|(name, sec)| json!({"name": name, "sec": sec}))
            .collect();

        json!({
            "form_id": form.form_id,
            "name": form.name,
            "title": form.title,
            "description": form.description,
            "alignment": form.alignment,
            "stage": form.stage,
            "accent_color": form.accent_color,
            "balance": (g.state.balance * 100.0).round() / 100.0,
            "dopa_pt": g.state.dopa_pt(),
            "sero_pt": g.state.sero_pt(),
            "dopa_sec_mod": g.state.dopa_sec_mod(),
            "sero_sec_mod": g.state.sero_sec_mod(),
            "total_pt": g.state.total_pt(),
            "point_diff": g.state.point_diff(),
            "required_diff": g.state.required_diff_for_stage(),
            "dopa_pct": dopa_pct,
            "sero_pct": sero_pct,
            "evo_ratio": (evo_ratio * 10000.0).round() / 10000.0,
            "evo_remaining": evo_rem,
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
            "unlocked_forms": g.state.unlocked_forms,
            "all_forms": all_forms,
            "top_apps": top_apps,
            "today_sero_sec": g.state.today_sero_sec as u64,
            "today_dopa_sec": g.state.today_dopa_sec as u64,
            "adaption_enabled": adaption_enabled,
            "adaption_model": adaption_model,
            "adaption_model_source": adaption_model_source,
            "adaption_default_model": DEFAULT_MODEL,
            "adaption_key_source": adaption_key_source,
            "adaption_key_hint": adaption_key_hint,
            "pending_frenemy": g.pending_frenemy,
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
            "reishou" => {
                self.set_dialogue("😏 ……（冷笑を準備中…）".into(), Some("#818CF8".into()));
                self.spawn_adaption("reishou", true);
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
                let mut g = self.inner.lock().unwrap();
                g.state.frenemy_enabled = !g.state.frenemy_enabled;
                let p = g.save_path.clone();
                g.state.save(&p);
                let enabled = g.state.frenemy_enabled;
                drop(g);
                self.set_dialogue(
                    if enabled {
                        "フレネミー機能 ON！油断すると勝手にタブ閉じたりしちゃうよ？".into()
                    } else {
                        "フレネミー機能 OFF。おとなしく見守るね。".into()
                    },
                    None,
                );
                json!({"ok": true, "frenemy_enabled": enabled})
            }
            "debug_set_form" => {
                let fid = data.get("form_id").and_then(|x| x.as_str()).unwrap_or("egg");
                let name = {
                    let mut g = self.inner.lock().unwrap();
                    let f = g.state.set_form_debug(fid);
                    let p = g.save_path.clone();
                    g.state.save(&p);
                    f.name
                };
                self.set_dialogue(format!("🛠 デバッグ変身！「{name}」になったよ！"), None);
                json!({"ok": true})
            }
            "debug_add_points" => {
                let kind = data.get("kind").and_then(|x| x.as_str()).unwrap_or("dopa");
                let pts = data.get("points").and_then(|x| x.as_i64()).unwrap_or(1);
                let form_name = {
                    let mut g = self.inner.lock().unwrap();
                    let f = g.state.add_debug_points(kind, pts);
                    let p = g.save_path.clone();
                    g.state.save(&p);
                    f.name
                };
                let label = if kind == "sero" { "🌿 セロ" } else { "⚡ ドパ" };
                self.set_dialogue(format!("🛠 {label} +{pts} pt！（現在：{form_name}）"), None);
                json!({"ok": true})
            }
            "debug_set_balance" => {
                let bal = data.get("balance").and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(-100.0, 100.0);
                let mut g = self.inner.lock().unwrap();
                g.state.balance = bal;
                if g.state.total_xp < 200.0 {
                    g.state.total_xp = 1000.0;
                }
                let p = g.save_path.clone();
                g.state.save(&p);
                json!({"ok": true, "balance": bal})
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
                        "speed_2x" => ("⚡ YouTube動画に「勝手に2倍速」指令を送ったぜ！", "#EC4899"),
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
            "trigger_frenemy" => {
                let ftype = data.get("frenemy_type").and_then(|x| x.as_str()).unwrap_or("open_youtube");
                self.execute_frenemy(ftype, 0);
                json!({"ok": true})
            }
            "clear_pending_frenemy" => {
                let mut g = self.inner.lock().unwrap();
                g.pending_frenemy = None;
                json!({"ok": true})
            }
            "check_update" => {
                self.spawn_update_check();
                json!({"ok": true})
            }
            "apply_update" => {
                let started = self.spawn_apply_update();
                json!({"ok": started})
            }
            "reset_growth" => {
                {
                    let mut g = self.inner.lock().unwrap();
                    g.state.reset_growth();
                    let p = g.save_path.clone();
                    g.state.save(&p);
                }
                self.set_dialogue("タマゴに戻ったよ！次はどんなガキに育つかな？".into(), None);
                json!({"ok": true})
            }
            _ => json!({"ok": false, "error": "unknown_action"}),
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

    pub fn execute_frenemy(&self, action_type: &str, target_hwnd: isize) {
        let (ok, msg, accent) = match action_type {
            "close_tab" => {
                let ok = close_browser_tab(target_hwnd);
                (
                    ok,
                    if ok {
                        "🌿 誘惑タブ閉じといたよ！さあ深呼吸して作業に戻ろ！"
                    } else {
                        "あれ、もうタブ閉じたんだ！えらいね！"
                    },
                    "#10B981",
                )
            }
            "minimize" => {
                let ok = minimize_window(target_hwnd);
                (ok, "画面しまっておいたよ！少し気分転換しよ？", "#10B981")
            }
            "open_youtube" => {
                let ok = open_url("https://www.youtube.com/");
                (ok, "😈 へへっ、勝手に YouTube 開いてやったぜ！", "#EC4899")
            }
            "open_google" => {
                let ok = open_url("https://www.google.com/search?q=%E7%9B%AE%E3%81%AE%E7%96%B2%E3%82%8C+%E3%82%B9%E3%83%88%E3%83%AC%E3%83%83%E3%83%81");
                (ok, "🌿 勝手にストレッチ検索を開いといたよ！健全にいこうね！", "#10B981")
            }
            "yt_sero_calm" => {
                let mut g = self.inner.lock().unwrap();
                g.yt_cmd_id += 1;
                g.yt_cmd_action = "sero_calm".into();
                (true, "🌿 YouTubeを0.75倍速＆モノクロにしといたよ〜！", "#10B981")
            }
            "breathing_break" => {
                let mut g = self.inner.lock().unwrap();
                g.frenemy_seq += 1;
                g.pending_frenemy = Some(json!({
                    "id": g.frenemy_seq,
                    "type": "breathing_break",
                    "text": "🌿 ふぅ〜…5秒深呼吸タイム！"
                }));
                (true, "🌿 ふぅ〜…5秒深呼吸タイム発動！", "#10B981")
            }
            _ => (false, "不発だった…", "#64748B"),
        };

        if ok {
            let mut g = self.inner.lock().unwrap();
            g.state.frenemy_count += 1;
            let p = g.save_path.clone();
            g.state.save(&p);
        }
        self.set_dialogue(msg.into(), Some(accent.into()));
    }
}

async fn run_monitor_loop(runtime: Arc<AppRuntime>) {
    let mut last_poll = Instant::now();
    let mut last_save = Instant::now();
    let mut dialogue_ticks: u32 = 0;

    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let now = Instant::now();
        let dt = now.duration_since(last_poll).as_secs_f64().clamp(0.5, 10.0);
        last_poll = now;

        let info = get_active_window_info();
        let res = classify_window(&info);

        let mut trigger_adapt: Option<(&'static str, bool)> = None;
        let mut frenemy_to_run: Option<(&'static str, isize)> = None;

        {
            let mut g = runtime.inner.lock().unwrap();
            if g.paused {
                continue;
            }
            g.last_result = res.clone();

            let new_label = if !res.process_name.is_empty() {
                PetState::extract_safe_app_label(&res.process_name, &res.reason)
            } else {
                String::new()
            };
            let app_switched = !new_label.is_empty() && new_label != g.last_app_label;
            if app_switched {
                g.prev_app_label = g.last_app_label.clone();
                g.last_app_label = new_label;
            }

            let (form, evolved) = g.state.apply_activity(&res.activity, dt, &res.process_name, &res.reason);
            dialogue_ticks += 1;

            if evolved {
                g.current_dialogue = format!("✨「{}」に進化した！！", form.name);
                g.dialogue_accent = form.accent_color.to_string();
                g.dialogue_seq += 1;
                trigger_adapt = Some(("evolved", true));
            } else if app_switched && (res.activity == "sero" || res.activity == "dopa") {
                trigger_adapt = Some(("app_switched", false));
            } else if dialogue_ticks >= 8 {
                dialogue_ticks = 0;
                g.current_dialogue = g.state.pick_dialogue(&res.activity);
                g.dialogue_accent = form.accent_color.to_string();
                g.dialogue_seq += 1;
            }

            if now.duration_since(last_save) >= Duration::from_secs(20) {
                let p = g.save_path.clone();
                g.state.save(&p);
                last_save = now;
                let mut rng = rand::rng();
                if trigger_adapt.is_none() {
                    let ctx = if res.activity == "dopa" && rng.random::<f64>() < 0.35 {
                        "reishou"
                    } else {
                        "periodic"
                    };
                    trigger_adapt = Some((ctx, false));
                }
            }

            // Frenemy roll
            if g.state.frenemy_enabled {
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

                if now.duration_since(g.last_frenemy_ts).as_secs_f64() >= g.frenemy_cooldown_sec {
                    let mut rng = rand::rng();
                    if res.activity == "dopa"
                        && g.dopa_streak_sec >= 20.0
                        && matches!(form.alignment, "sero" | "neutral")
                        && rng.random::<f64>() < 0.3
                    {
                        g.last_frenemy_ts = now;
                        g.dopa_streak_sec = 0.0;
                        let choice = if is_browser_process(&res.process_name) {
                            match rng.random_range(0..4) {
                                0 => "close_tab",
                                1 => "yt_sero_calm",
                                2 => "breathing_break",
                                _ => "open_google",
                            }
                        } else if rng.random::<f64>() < 0.5 {
                            "minimize"
                        } else {
                            "breathing_break"
                        };
                        frenemy_to_run = Some((choice, res.hwnd));
                    } else if res.activity == "sero"
                        && g.sero_streak_sec >= 30.0
                        && form.alignment == "dopa"
                        && rng.random::<f64>() < 0.28
                    {
                        g.last_frenemy_ts = now;
                        g.sero_streak_sec = 0.0;
                        let choice = if rng.random::<f64>() < 0.65 {
                            "open_youtube"
                        } else {
                            "minimize"
                        };
                        frenemy_to_run = Some((choice, res.hwnd));
                    }
                }
            }
        }

        if let Some((ctx, force)) = trigger_adapt {
            runtime.spawn_adaption(ctx, force);
        }
        if let Some((act, hwnd)) = frenemy_to_run {
            runtime.execute_frenemy(act, hwnd);
        }
    }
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
fn set_desktop_pet(ctl: tauri::State<'_, Arc<DesktopPetCtl>>, enabled: bool) -> bool {
    ctl.enabled.store(enabled, std::sync::atomic::Ordering::SeqCst);
    enabled
}

#[tauri::command]
fn get_desktop_pet(ctl: tauri::State<'_, Arc<DesktopPetCtl>>) -> bool {
    ctl.enabled.load(std::sync::atomic::Ordering::SeqCst)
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
        if let Ok(Some(monitor)) = tb.current_monitor() {
            let work = monitor.work_area();
            let scale = monitor.scale_factor();
            let tb_w = (268.0 * scale) as i32;
            let tb_h = (52.0 * scale) as i32;
            let margin_x = (20.0 * scale) as i32;
            let x = work.position.x + work.size.width as i32 - tb_w - margin_x;
            let y = work.position.y + work.size.height as i32 - tb_h - 4;
            let _ = tb.set_position(PhysicalPosition::new(x.max(0), y.max(0)));

            if let Some(main_win) = app.get_webview_window("main") {
                let mw = (760.0 * scale) as i32;
                let mh = (470.0 * scale) as i32;
                let mx = work.position.x + work.size.width as i32 - mw - margin_x;
                let my = y - mh - (12.0 * scale) as i32;
                let _ = main_win.set_position(PhysicalPosition::new(mx.max(8), my.max(8)));
            }
        }
    }
}

fn clamp_window_to_work_area(win: &tauri::Window) {
    let Ok(Some(monitor)) = win.current_monitor() else {
        return;
    };
    let Ok(pos) = win.outer_position() else {
        return;
    };
    let Ok(size) = win.outer_size() else {
        return;
    };
    let wa = monitor.work_area();
    let min_x = wa.position.x;
    let min_y = wa.position.y;
    let max_x = (wa.position.x + wa.size.width as i32 - size.width as i32).max(min_x);
    let max_y = (wa.position.y + wa.size.height as i32 - size.height as i32).max(min_y);

    let clamped_x = pos.x.clamp(min_x, max_x);
    let clamped_y = pos.y.clamp(min_y, max_y);
    if clamped_x != pos.x || clamped_y != pos.y {
        let _ = win.set_position(PhysicalPosition::new(clamped_x, clamped_y));
    }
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
    // デスクトップペット（試作）。最初からオン。ミニバーの肉球ボタンでオフにできる
    let pet_ctl = DesktopPetCtl::new(true);
    let pet_ctl_setup = Arc::clone(&pet_ctl);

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
            desktop_pet_jump
        ])
        .on_window_event(|win, event| {
            // ペットは自分で画面の中に収まるように動くので、ここでは押し戻さない
            if win.label() == "pet" {
                return;
            }
            if let tauri::WindowEvent::Moved(_) = event {
                clamp_window_to_work_area(win);
            }
        })
        .setup(move |app| {
            position_windows(app);
            // 設定フォルダを決めてキーを読み直す（local API と監視ループが動き出す前に）
            let settings_dir = resolve_settings_dir(app, &rt_setup.data_dir);
            rt_setup.init_settings_dir(settings_dir);
            tauri::async_runtime::spawn(async move {
                local_api::start_local_api(rt_api).await;
            });
            tauri::async_runtime::spawn(async move {
                run_monitor_loop(rt_mon).await;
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
