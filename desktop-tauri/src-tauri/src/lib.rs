#![recursion_limit = "256"]

mod adaption;
mod desktop_pet;
mod local_api;
mod mischief;
mod pet_sim;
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
    fetch_adaption_advice, migrate_settings, AdaptionConfig, AdaptionObservation, AdaptionSettings,
    DEFAULT_MODEL,
};
use crate::desktop_pet::DesktopPetCtl;
use crate::mischief::{
    is_meeting_app, is_windows_abs_path, parse_settings_input, validate_game, GameEntry, MischiefEngine, TickCtx,
};
use crate::state::{classify_window, resolve_data_dir, Classification, PetState, FORMS, REASON_OWN_WINDOW};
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
    /// アプリを起動した時刻。ドパる・セロるの時間（クールダウンなど）はここからの秒数で数える。
    /// inner の外に置いて、ロックを取らずに読めるようにしている
    pub started_at: Instant,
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
                last_app_label: String::new(),
                prev_app_label: String::new(),
                yt_cmd_id: 0,
                yt_cmd_action: String::new(),
                mischief: MischiefEngine::new(),
                recent_dialogues: Vec::new(),
                last_adaption_ts: Instant::now() - Duration::from_secs(60),
                update_info: UpdateInfo::default(),
            }),
            settings_dir: RwLock::new(data_dir.clone()),
            data_dir,
            adaption_cfg: RwLock::new(adaption_cfg),
            http_client: reqwest::Client::new(),
            last_event_ts: Mutex::new(Instant::now() - Duration::from_secs(5)),
            started_at: Instant::now(),
        })
    }

    /// 起動してからの秒数（ドパる・セロるの時計）。ロックを取らないので、どこからでも呼べる
    pub fn now_sec(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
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
            "adopted": g.state.adopted,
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
        {
            let mut g = runtime.inner.lock().unwrap();
            if !g.state.adopted {
                continue;
            }
            if g.paused {
                // 一時停止したら、途中のドパる・セロるも片づける（吹き出しが残らないように）
                if g.mischief.is_active() {
                    g.mischief.abort(now_sec);
                }
                continue;
            }
        }

        let info = get_active_window_info();
        let res = classify_window(&info);

        let mut trigger_adapt: Option<(&'static str, bool)> = None;

        {
            let mut g = runtime.inner.lock().unwrap();
            // ロックを取り直すまでの間に一時停止・確認画面のやり直しがあったら、今回は何もしない
            if g.paused || !g.state.adopted {
                continue;
            }
            g.last_result = res.clone();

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
                form_id: form.form_id,
                stage: form.stage,
                alignment: form.alignment,
                adopted: g.state.adopted,
                enabled: g.state.frenemy_enabled,
                pet_visible: pet_ctl.shown.load(SeqCst),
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
    ctl.enabled.store(enabled, SeqCst);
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
    if let Some(tb) = app.get_webview_window("taskbar") {
        let _ = tb.show();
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
/// settings = { enabled, frequency, kinds: {id: bool…}, game: {name, target} | null }
/// 戻り値は status の "mischief" と同じ形
#[tauri::command]
fn save_mischief_settings(runtime: tauri::State<'_, Arc<AppRuntime>>, settings: Value) -> Result<Value, String> {
    let current = runtime.inner.lock().unwrap().state.mischief.clone();
    let (enabled, new_settings) = parse_settings_input(&settings, &current)?;
    // ファイルが本当にあるかは、ロックを持たずに確かめる（ディスクを読むので少し時間がかかることがある）
    if let Some(game) = &new_settings.game {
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
    // ペットが出ていないと次の見回りで止まってしまうので、デバッグのときは出しておく
    ctl.enabled.store(true, SeqCst);
    let form = g.state.get_form();
    let settings = g.state.mischief.clone();
    let app_label = g.last_app_label.clone();
    let activity = g.last_result.activity.clone();
    let ctx = TickCtx {
        now,
        dt: 0.0,
        activity: &activity,
        form_id: form.form_id,
        stage: form.stage,
        alignment: form.alignment,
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
            bubble_answer,
            debug_mischief
        ])
        .on_window_event(|win, event| {
            // 確認画面（まだ飼っていない）のときに main が閉じられたら、アプリごと終わる。
            // このときミニバー（taskbar）は隠れているので、main だけ閉じると
            // 画面に何も無いのにプロセスだけ残ってしまうため
            if win.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    let adopted = win
                        .app_handle()
                        .state::<Arc<AppRuntime>>()
                        .inner
                        .lock()
                        .map(|g| g.state.adopted)
                        .unwrap_or(true);
                    if !adopted {
                        win.app_handle().exit(0);
                    }
                    return;
                }
            }
            // ペットと吹き出しは自分で画面の中に収まるように動くので、ここでは押し戻さない
            if win.label() == "pet" || win.label() == "bubble" {
                return;
            }
            if let tauri::WindowEvent::Moved(_) = event {
                clamp_window_to_work_area(win);
            }
        })
        .setup(move |app| {
            position_windows(app);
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
