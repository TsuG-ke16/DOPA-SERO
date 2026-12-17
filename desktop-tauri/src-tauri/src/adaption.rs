//! Native Rust client for Adaption Labs Responses API (https://api.prod.adaptionlabs.ai/api/v1/responses).

use std::fs;
use std::path::Path;
use std::time::Duration;

use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const ADAPTION_ENDPOINT: &str = "https://api.prod.adaptionlabs.ai/api/v1/responses";
pub const DEFAULT_MODEL: &str = "gemma-4-26b-a4b-it";

const SYSTEM_INSTRUCTIONS: &str = r#"あなたはWindowsタスクバーに常駐する育成キャラ「ドパガキ＆セロガキ」の頭脳です。
プレイヤーがPCで使っているアプリの「使用割合（%）」・ジャンル傾向・現在の状態（セロ寄り=穏やか集中 / ドパ寄り=ハイテンション刺激中毒）に合わせて、
キャラクターの「二つ名」「趣味タグ」「今の状況に刺さる一言セリフ」「フレネミー発動時の煽り」を適応させてください。

【割合に応じた言動の染まり方ルール】
- 使用割合がいちばん大きいジャンル（開発・資料/創作・ゲーム・動画/配信・SNS/通話など）の語彙やネタを自然にセリフへ混ぜること（例: 開発が多い→ビルド・進捗・バグネタ、資料が多い→スライド・締切ネタ、ゲーム/動画が多い→ランク・配信・あと1本ネタ）。
- 複数のジャンルを行き来しているときは、そのギャップや切り替えをユーモラスに触れてもよい。
- セロ割合とドパ割合のバランスに合わせて、落ち着き具合やハイテンション具合を調整すること。

必ず以下のJSONオブジェクトのみを出力してください（前後に余計な文章や説明を書かないこと）:
{
  "persona_title": "16文字以内のユニークな二つ名（例: 深夜のランク沼ドパガキ / 穏やかPythonセロガキ）",
  "hobbies": ["趣味タグ1", "趣味タグ2", "趣味タグ3"],
  "dialogue": "42文字以内でキャラになりきった日本語の一言セリフ",
  "frenemy_line": "36文字以内でフレネミー発動時の短い煽り・おせっかいメッセージ",
  "frenemy_cooldown_sec": 45
}"#;

/// 設定画面から保存する設定ファイル名。置き場所はアプリ用データフォルダ
/// （Windows では %APPDATA%\com.dopasero.pet）。取れないときは save_data.json と同じフォルダ。
pub const SETTINGS_FILE: &str = "adaption_settings.json";
const MAX_KEY_LEN: usize = 512;
const MAX_MODEL_LEN: usize = 128;
/// .env.example に書いてある仮の値。setup.ps1 が .env.example を .env にコピーするので、
/// このまま env から来たら「キー無し」として扱う
pub const ENV_KEY_PLACEHOLDER: &str = "your-adaption-api-key-here";

/// APIキーがどこから来たか。優先順位は Settings ＞ Env ＞ NotSet。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// アプリの「設定」タブで保存したキー
    Settings,
    /// .env または環境変数のキー
    Env,
    /// どこにもない（ローカルモード）
    NotSet,
}

impl KeySource {
    /// status JSON や UI に渡す文字列
    pub fn as_str(&self) -> &'static str {
        match self {
            KeySource::Settings => "settings",
            KeySource::Env => "env",
            KeySource::NotSet => "none",
        }
    }
}

/// モデル名がどこから来たか。優先順位は Settings ＞ Env ＞ Default。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelSource {
    /// アプリの「設定」タブで保存したモデル
    Settings,
    /// .env または環境変数の ADAPTION_MODEL
    Env,
    /// どこにもないので DEFAULT_MODEL
    Default,
}

impl ModelSource {
    /// status JSON や UI に渡す文字列
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelSource::Settings => "settings",
            ModelSource::Env => "env",
            ModelSource::Default => "default",
        }
    }
}

/// adaption_settings.json の中身。項目が欠けていても空文字として読める。
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdaptionSettings {
    pub api_key: String,
    pub model: String,
}

// #[derive(Debug)] だと {:?} でキーが丸見えになるので、自前でマスクして出す
impl std::fmt::Debug for AdaptionSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdaptionSettings")
            .field("api_key", &mask_key(&self.api_key))
            .field("model", &self.model)
            .finish()
    }
}

impl AdaptionSettings {
    /// 起動時用。ファイルが無い・読めない・壊れている場合は「何も保存されていない」扱いにする
    pub fn load(data_dir: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(data_dir.join(SETTINGS_FILE)) else {
            return Self::default();
        };
        Self::parse(&raw).unwrap_or_default()
    }

    /// 保存時用。ファイルが無いときだけ空扱いで、読めない・壊れているときは Err を返す。
    /// （寛容な load で読み直すと、読み込み失敗＝空扱いのまま上書きして保存済みキーが消えるため）
    pub fn load_strict(data_dir: &Path) -> Result<Self, String> {
        let raw = match fs::read_to_string(data_dir.join(SETTINGS_FILE)) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => {
                return Err(format!(
                    "{SETTINGS_FILE} を読み込めなかったので保存を中止しました（ファイルが使用中か、文字コードがおかしいかもしれません）"
                ))
            }
        };
        Self::parse(&raw).map_err(|_| {
            format!("{SETTINGS_FILE} の中身が壊れているので保存を中止しました。ファイルを削除してから保存し直してください")
        })
    }

    /// メモ帳で手直しされると先頭に BOM（\u{feff}）が付くことがあるので、取り除いてからパースする
    fn parse(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(raw.trim_start_matches('\u{feff}'))
    }

    /// 一時ファイルに書いてから rename する（書き込み途中で落ちてもファイルが壊れない）。
    /// キーもモデルも空なら、ファイル自体を消す（キーがディスクに残らないように）。
    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = data_dir.join(SETTINGS_FILE);
        if self.api_key.is_empty() && self.model.is_empty() {
            return match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err("保存したキーを削除できませんでした（ファイルが使用中かもしれません）".into()),
            };
        }
        let json = serde_json::to_string_pretty(self).map_err(|_| "設定の変換に失敗しました".to_string())?;
        let tmp = data_dir.join(format!("{SETTINGS_FILE}.tmp"));
        if fs::write(&tmp, json).is_err() {
            return Err("保存先フォルダに書き込めません（設定フォルダの書き込み権限を確認してください）".into());
        }
        if fs::rename(&tmp, &path).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err("設定ファイルを保存できませんでした（ファイルが使用中かもしれません）".into());
        }
        Ok(())
    }

    /// 設定画面から送られた値を反映する。先に全部検証してから書き換えるので、
    /// エラーのときは何も変わらない。
    /// - api_key: Some(空でない) → 新しいキー / None・空 → 今のまま
    /// - model:   Some("") → 保存したモデルを消す（.env → 既定の順に戻る） / Some(値) → 保存 / None → 今のまま
    /// - clear_key: true → 保存済みキーを消す（api_key より優先）
    pub fn apply_update(
        &mut self,
        api_key: Option<String>,
        model: Option<String>,
        clear_key: bool,
    ) -> Result<(), String> {
        let new_key = if clear_key {
            Some(String::new())
        } else {
            match api_key.as_deref().map(str::trim) {
                Some(k) if !k.is_empty() => Some(validate_api_key(k)?),
                _ => None,
            }
        };
        let new_model = match model.as_deref().map(str::trim) {
            Some("") => Some(String::new()),
            Some(m) => Some(validate_model(m)?),
            None => None,
        };

        if let Some(k) = new_key {
            self.api_key = k;
        }
        if let Some(m) = new_model {
            self.model = m;
        }
        Ok(())
    }
}

/// キーの検証: 空白・制御文字・全角文字は不可（HTTPヘッダに載せられる文字だけ）、512文字まで
pub fn validate_api_key(raw: &str) -> Result<String, String> {
    let key = raw.trim();
    if key.is_empty() {
        return Err("APIキーが空です".into());
    }
    if key.chars().count() > MAX_KEY_LEN {
        return Err(format!("APIキーが長すぎます（{MAX_KEY_LEN}文字まで）"));
    }
    // is_ascii_graphic = 空白・制御文字・ASCII以外を含まない、という意味
    if !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err("APIキーに空白や使えない文字が含まれています。コピーし直してください".into());
    }
    Ok(key.to_string())
}

/// モデル名の検証: 英数字と . _ - : / だけ、128文字まで
pub fn validate_model(raw: &str) -> Result<String, String> {
    let model = raw.trim();
    if model.is_empty() {
        return Err("モデル名が空です".into());
    }
    if model.chars().count() > MAX_MODEL_LEN {
        return Err(format!("モデル名が長すぎます（{MAX_MODEL_LEN}文字まで）"));
    }
    if !model
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'))
    {
        return Err("モデル名に使えるのは英数字と . _ - : / だけです".into());
    }
    Ok(model.to_string())
}

/// 画面表示用に末尾4文字だけ見せる。8文字未満のキーは全部隠す。キーが無ければ空文字。
pub fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    if chars.len() < 8 {
        return "••••".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{tail}")
}

#[derive(Clone)]
pub struct AdaptionConfig {
    pub api_key: String,
    pub model: String,
    pub key_source: KeySource,
    pub model_source: ModelSource,
}

// #[derive(Debug)] だと {:?} でキーが丸見えになるので、自前でマスクして出す
impl std::fmt::Debug for AdaptionConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdaptionConfig")
            .field("api_key", &mask_key(&self.api_key))
            .field("model", &self.model)
            .field("key_source", &self.key_source)
            .field("model_source", &self.model_source)
            .finish()
    }
}

impl AdaptionConfig {
    /// 起動直後用。.env（既存の環境変数は上書きしない）を読み、env だけで作る。
    /// 設定ファイルはアプリ用データフォルダが決まってから load_settings で読む。
    pub fn load_env(env_dir: &Path) -> Self {
        load_dotenv(&env_dir.join(".env"));
        Self::from_settings_and_env(&AdaptionSettings::default())
    }

    /// 設定フォルダの adaption_settings.json と環境変数から作る。
    /// .env は load_env で読込済みなのでここでは読まない（二重に読まない）。
    pub fn load_settings(settings_dir: &Path) -> Self {
        Self::from_settings_and_env(&AdaptionSettings::load(settings_dir))
    }

    /// 手元の設定と環境変数から作る（ファイルも .env も読み直さない）。
    /// .env は起動時の load_env で環境変数に入っているので、ここでは env を読むだけでよい。
    pub fn from_settings_and_env(settings: &AdaptionSettings) -> Self {
        let env_key = std::env::var("ADAPTION_API_KEY").ok();
        let env_model = std::env::var("ADAPTION_MODEL").ok();
        Self::resolve(settings, env_key.as_deref(), env_model.as_deref())
    }

    /// 優先順位を決めるだけの純粋関数（環境変数を直接読まないのでテストしやすい）。
    /// キー:   設定画面 ＞ .env/環境変数 ＞ なし（.env.example の仮の値も「なし」）
    /// モデル: 設定画面 ＞ ADAPTION_MODEL ＞ DEFAULT_MODEL
    pub fn resolve(settings: &AdaptionSettings, env_key: Option<&str>, env_model: Option<&str>) -> Self {
        let settings_key = settings.api_key.trim();
        // 仮の値のままの .env は「キー無し」と同じ扱いにする
        let env_key = env_key
            .map(str::trim)
            .filter(|k| *k != ENV_KEY_PLACEHOLDER)
            .unwrap_or("");
        let (api_key, key_source) = if !settings_key.is_empty() {
            (settings_key.to_string(), KeySource::Settings)
        } else if !env_key.is_empty() {
            (env_key.to_string(), KeySource::Env)
        } else {
            (String::new(), KeySource::NotSet)
        };

        let settings_model = settings.model.trim();
        let env_model = env_model.map(str::trim).unwrap_or("");
        let (model, model_source) = if !settings_model.is_empty() {
            (settings_model.to_string(), ModelSource::Settings)
        } else if !env_model.is_empty() {
            (env_model.to_string(), ModelSource::Env)
        } else {
            (DEFAULT_MODEL.to_string(), ModelSource::Default)
        };

        Self { api_key, model, key_source, model_source }
    }

    pub fn enabled(&self) -> bool {
        !self.api_key.is_empty()
    }

    /// 例: ••••abcd（キー本体は絶対に外へ出さない）
    pub fn key_hint(&self) -> String {
        mask_key(&self.api_key)
    }

    /// 設定画面に返す要約（キー本体は含めない）
    pub fn summary_json(&self) -> Value {
        json!({
            "enabled": self.enabled(),
            "key_source": self.key_source.as_str(),
            "key_hint": self.key_hint(),
            "model": self.model,
            "model_source": self.model_source.as_str(),
        })
    }
}

/// 旧保存先（exe の隣）から新しい設定フォルダへ adaption_settings.json をコピーする。
/// 新しい方に既にあるとき・旧い方に無い／読めないときは何もしない。元のファイルは消さない。
/// コピーしたら true。
pub fn migrate_settings(from: &Path, to: &Path) -> bool {
    if to.join(SETTINGS_FILE).exists() || !from.join(SETTINGS_FILE).is_file() {
        return false;
    }
    // 壊れたファイルを空扱いでコピーしないよう、厳しい方で読む
    match AdaptionSettings::load_strict(from) {
        Ok(settings) => settings.save(to).is_ok() && to.join(SETTINGS_FILE).exists(),
        Err(_) => false,
    }
}

fn load_dotenv(path: &Path) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && std::env::var(key).is_err() {
                std::env::set_var(key, val);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdaptionObservation {
    pub activity: String,
    /// 今の見た目の名前（"ドパ暴走" など）
    pub look_name: String,
    /// 見た目が変わったときの、前の見た目の名前（変わっていなければ空）
    pub prev_look_name: String,
    pub alignment: String,
    /// ドパの数値 0〜100（50 がまんなか）
    pub dopa_level: u8,
    pub current_app: String,
    pub previous_app: String,
    pub top_apps: Vec<(String, u64)>,
    pub today_sero_sec: u64,
    pub today_dopa_sec: u64,
    pub streak_sec: u64,
    pub event_context: String,
    pub recent_dialogues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AdaptionAdvice {
    pub persona_title: String,
    pub hobbies: Vec<String>,
    pub dialogue: String,
    pub frenemy_line: String,
    // Adaption の返答には入ってくるので読み取りは残しているが、今は使わない。
    // 古いフレネミーの自動発動の間隔だったもので、ドパる・セロるの間隔は mischief.rs の頻度設定で決めるため
    #[allow(dead_code)]
    pub frenemy_cooldown_sec: Option<f64>,
}

fn clean_text(s: &str, max_chars: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&raw[start..=end]).ok()
}

fn parse_advice(raw: &str) -> Option<AdaptionAdvice> {
    let v = extract_json_object(raw)?;
    let obj = v.as_object()?;
    let persona_title = clean_text(obj.get("persona_title").and_then(|x| x.as_str()).unwrap_or(""), 24);
    let hobbies: Vec<String> = obj
        .get("hobbies")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|s| clean_text(s.trim_start_matches('#'), 14))
                .filter(|s| !s.is_empty())
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    let dialogue = clean_text(obj.get("dialogue").and_then(|x| x.as_str()).unwrap_or(""), 70);
    let frenemy_line = clean_text(obj.get("frenemy_line").and_then(|x| x.as_str()).unwrap_or(""), 60);
    let frenemy_cooldown_sec = obj
        .get("frenemy_cooldown_sec")
        .and_then(|x| x.as_f64())
        .map(|c| c.clamp(15.0, 300.0));

    if persona_title.is_empty() && hobbies.is_empty() && dialogue.is_empty() {
        return None;
    }
    Some(AdaptionAdvice {
        persona_title,
        hobbies,
        dialogue,
        frenemy_line,
        frenemy_cooldown_sec,
    })
}

fn classify_app_genre(app_name: &str) -> &'static str {
    let low = app_name.to_lowercase();
    if [
        "code", "cursor", "antigravity", "devenv", "idea", "pycharm", "webstorm", "goland",
        "rustrover", "clion", "xcode", "terminal", "powershell", "windowsterminal", "cmd",
        "git", "github", "docker", "wsl", "neovim", "vim", "python", "cargo",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        "開発"
    } else if [
        "powerpnt", "powerpoint", "winword", "word", "excel", "notion", "obsidian", "figma",
        "canva", "blender", "photoshop", "illustrator", "acrobat", "onenote", "docs", "slides",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        "資料・創作"
    } else if [
        "valorant", "apex", "r5apex", "league", "overwatch", "cs2", "fortnite", "steam", "genshin",
        "starrail", "minecraft", "terraria", "factorio", "palworld", "eldenring", "riot",
        "epicgames", "vrchat", "ffxiv", "streetfighter",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        "ゲーム"
    } else if ["youtube", "tiktok", "twitch", "niconico", "netflix", "primevideo", "abema", "shorts"]
        .iter()
        .any(|k| low.contains(k))
    {
        "動画・配信"
    } else if ["discord", "slack", "teams", "line", "twitter", "x.com", "instagram", "reddit"]
        .iter()
        .any(|k| low.contains(k))
    {
        "SNS・通話"
    } else if ["chrome", "msedge", "edge", "firefox", "brave", "opera", "arc", "google"]
        .iter()
        .any(|k| low.contains(k))
    {
        "ブラウザ"
    } else {
        "その他"
    }
}

struct AppShareProfile {
    app_share_line: String,
    genre_share_line: String,
    balance_line: String,
    dominant_genre: &'static str,
    dominant_pct: u8,
    dominant_app: String,
}

fn build_app_share_profile(obs: &AdaptionObservation) -> AppShareProfile {
    let total_sec: u64 = obs.top_apps.iter().map(|(_, s)| *s).sum();
    let mut genre_totals: Vec<(&'static str, u64)> = Vec::new();
    let mut app_parts: Vec<String> = Vec::new();

    for (name, sec) in obs.top_apps.iter().take(6) {
        let genre = classify_app_genre(name);
        let pct = if total_sec > 0 {
            ((*sec as f64 / total_sec as f64) * 100.0).round() as u8
        } else {
            0
        };
        let mins = (*sec / 60).max(1);
        app_parts.push(format!("{name} {pct}%({genre}/{mins}分)"));
        if let Some(entry) = genre_totals.iter_mut().find(|(g, _)| *g == genre) {
            entry.1 += *sec;
        } else {
            genre_totals.push((genre, *sec));
        }
    }
    genre_totals.sort_by(|a, b| b.1.cmp(&a.1));

    let genre_share_line = if total_sec == 0 || genre_totals.is_empty() {
        "まだ記録が少ない".to_string()
    } else {
        genre_totals
            .iter()
            .take(4)
            .map(|(g, s)| {
                let pct = ((*s as f64 / total_sec as f64) * 100.0).round() as u8;
                format!("{g} {pct}%")
            })
            .collect::<Vec<_>>()
            .join(" / ")
    };

    let (dominant_genre, dominant_pct) = if total_sec > 0 {
        genre_totals
            .first()
            .map(|(g, s)| (*g, ((*s as f64 / total_sec as f64) * 100.0).round() as u8))
            .unwrap_or(("PC観察", 0))
    } else {
        ("PC観察", 0)
    };

    let dominant_app = obs
        .top_apps
        .first()
        .map(|(n, _)| n.trim_end_matches(".exe").trim_end_matches(".EXE").to_string())
        .unwrap_or_else(|| "PC".to_string());

    let act_total = obs.today_sero_sec + obs.today_dopa_sec;
    let balance_line = if act_total > 0 {
        let sero_pct = ((obs.today_sero_sec as f64 / act_total as f64) * 100.0).round() as u8;
        let dopa_pct = 100u8.saturating_sub(sero_pct);
        format!("きょうの活動比率: セロ {sero_pct}% / ドパ {dopa_pct}%")
    } else {
        "きょうの活動比率: 計測開始直後".to_string()
    };

    AppShareProfile {
        app_share_line: if app_parts.is_empty() {
            "まだ記録が少ない".to_string()
        } else {
            app_parts.join(", ")
        },
        genre_share_line,
        balance_line,
        dominant_genre,
        dominant_pct,
        dominant_app,
    }
}

pub fn local_fallback(obs: &AdaptionObservation) -> AdaptionAdvice {
    let profile = build_app_share_profile(obs);
    let joined = obs
        .top_apps
        .iter()
        .map(|(n, _)| n.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let mut hobbies = Vec::new();
    if profile.dominant_genre != "PC観察" && profile.dominant_genre != "その他" {
        hobbies.push(profile.dominant_genre.to_string());
    }
    if ["valorant", "apex", "overwatch", "cs2", "fortnite"].iter().any(|k| joined.contains(k)) {
        hobbies.push("FPS".to_string());
    }
    if ["minecraft", "terraria", "factorio", "palworld"].iter().any(|k| joined.contains(k)) {
        hobbies.push("クラフト".to_string());
    }
    if ["code.exe", "cursor", "antigravity", "github", "python", "rust"].iter().any(|k| joined.contains(k)) {
        hobbies.push("コーディング".to_string());
    }
    if ["powerpnt", "powerpoint", "winword", "excel", "notion", "figma"].iter().any(|k| joined.contains(k)) {
        hobbies.push("資料づくり".to_string());
    }
    if ["youtube", "tiktok", "twitch", "niconico", "shorts"].iter().any(|k| joined.contains(k)) {
        hobbies.push("動画視聴".to_string());
    }
    if hobbies.is_empty() {
        hobbies.push("PC観察".to_string());
    }
    hobbies.dedup();

    let primary = hobbies[0].clone();
    let dom_app = &profile.dominant_app;
    let dom_pct = profile.dominant_pct;
    let mut rng = rand::rng();

    let dialogue = match obs.event_context.as_str() {
        "reishou" => {
            let pool = [
                format!("😏 へー、{dom_app}が{dom_pct}%なんだ（笑） 必死でえらいねｗ"),
                format!("😏 今日も{primary}に時間溶かしてるの、完成度高いね（棒）"),
                format!("😏 おっ、{primary}ガチ勢じゃんｗ まあ無理しない方がいいよ"),
            ];
            pool[rng.random_range(0..pool.len())].clone()
        }
        "pet_clicked" => {
            if obs.alignment == "dopa" {
                let pool = [
                    format!("うおっなでんなよ！{dom_app}の集中切れるだろ！（もっとやって）"),
                    format!("くすぐってぇな！！{primary}の続きやろうぜ！！"),
                    format!("ナデナデRTA始まった！？{dom_app}({dom_pct}%)よりテンション上がるぜ！"),
                ];
                pool[rng.random_range(0..pool.len())].clone()
            } else {
                let pool = [
                    format!("えへへ、ありがとう！{primary}も頑張れそうだよ♪"),
                    format!("なでなで最高〜！{dom_app}がはかどるね。"),
                    format!("ふふ、心がぽかぽかするよ。{primary}も一歩ずつだね。"),
                ];
                pool[rng.random_range(0..pool.len())].clone()
            }
        }
        _ => match profile.dominant_genre {
            "開発" if dom_pct >= 35 => {
                if obs.alignment == "dopa" {
                    format!("{dom_app}が{dom_pct}%！ビルド通ったらごほうびタイムいこうぜ！！")
                } else {
                    format!("{dom_app}が{dom_pct}%でいいペースだね。バグも落ち着いて直そ〜。")
                }
            }
            "資料・創作" if dom_pct >= 35 => {
                if obs.alignment == "dopa" {
                    format!("{dom_app}が{dom_pct}%！サクッと終わらせて遊ぼうぜ！！")
                } else {
                    format!("{dom_app}({dom_pct}%)おつかれさま！いい資料になりそうだね。")
                }
            }
            "ゲーム" | "動画・配信" if dom_pct >= 35 => {
                if obs.alignment == "dopa" {
                    format!("{dom_app}が{dom_pct}%！？刺激たまんねぇ！！もう1本いこうぜ！！")
                } else {
                    format!("{dom_app}が{dom_pct}%かぁ、そろそろ深呼吸してお茶でも飲む？")
                }
            }
            "SNS・通話" if dom_pct >= 35 => {
                format!("{dom_app}が{dom_pct}%だね〜 みんなと盛り上がってる？")
            }
            _ => {
                if obs.alignment == "dopa" {
                    format!("{primary}の刺激たまんねぇ！！もっとやろうぜ！！")
                } else if obs.alignment == "sero" {
                    format!("{primary}いい感じだね。深呼吸して続けよう。")
                } else {
                    format!("いまは{primary}({dom_app})が多めなんだね〜。")
                }
            }
        },
    };

    let persona_title = if obs.alignment == "dopa" {
        format!("{primary}沼ドパガキ")
    } else if obs.alignment == "sero" {
        format!("穏やか{primary}セロガキ")
    } else {
        format!("{primary}見習いガキ")
    };

    AdaptionAdvice {
        persona_title,
        hobbies: hobbies.into_iter().take(3).collect(),
        dialogue,
        frenemy_line: String::new(),
        frenemy_cooldown_sec: None,
    }
}

pub async fn fetch_adaption_advice(
    client: &reqwest::Client,
    cfg: &AdaptionConfig,
    obs: &AdaptionObservation,
) -> AdaptionAdvice {
    if !cfg.enabled() {
        return local_fallback(obs);
    }

    let profile = build_app_share_profile(obs);

    let event_hint = match obs.event_context.as_str() {
        "pet_clicked" => "プレイヤーがキャラクターをクリックして頭をなでてくれました！なでられた嬉しさやツンデレ反応を、使っているアプリの割合や最近の作業/ゲームと絡めて返してください。",
        "reishou" => "【冷笑モード発動】達観したジト目・ニヤリ顔で、プレイヤーのアプリ使用割合や今の行動をユーモラスに冷笑する一言を返してください。dialogueの先頭に😏を付けてください。",
        "look_changed" => "ドパの数値が動いて、キャラクターの見た目が変わった瞬間です。前の見た目から今の見た目に変わったことを、今の見た目の口調で一言で語ってください。",
        "app_switched" => "プレイヤーが作業・ゲームを切り替えたところです。",
        _ => "定期チェックです。",
    };

    let recent_hint = if obs.recent_dialogues.is_empty() {
        String::new()
    } else {
        format!(
            "\n直近に言ったセリフ（これらとは別の新しい言い回しにして）: {}",
            obs.recent_dialogues.join(" / ")
        )
    };

    let user_prompt = format!(
        "イベント: {event_hint}\n現在の見た目: {}{} (alignment={}, ドパの数値={})\n今の活動判定: {} (連続{}秒)\n直前の切り替え: {} -> {}\nアプリ使用割合: {}\nジャンル割合: {}\n{}\n主な傾向: {} ({}%){recent_hint}\nこのアプリ使用割合に染まったキャラとしてJSONのみ返してください。",
        obs.look_name,
        if obs.prev_look_name.is_empty() { String::new() } else { format!("（前の見た目: {}）", obs.prev_look_name) },
        obs.alignment,
        obs.dopa_level,
        obs.activity,
        obs.streak_sec,
        if obs.previous_app.is_empty() { "なし" } else { &obs.previous_app },
        if obs.current_app.is_empty() { "なし" } else { &obs.current_app },
        profile.app_share_line,
        profile.genre_share_line,
        profile.balance_line,
        profile.dominant_genre,
        profile.dominant_pct,
    );

    let is_stack = cfg.model.starts_with("stack/") || cfg.model.starts_with("stack:");
    let mut body = json!({
        "model": cfg.model,
        "instructions": SYSTEM_INSTRUCTIONS,
        "input": user_prompt,
        "max_output_tokens": 1024,
        "temperature": 0.9,
    });
    if is_stack {
        body["agentic_memory"] = json!(true);
        body["self_improvement"] = json!(true);
    }

    let res = client
        .post(ADAPTION_ENDPOINT)
        .bearer_auth(&cfg.api_key)
        .timeout(Duration::from_secs(15))
        .json(&body)
        .send()
        .await;

    let Ok(resp) = res else {
        return local_fallback(obs);
    };
    if !resp.status().is_success() {
        return local_fallback(obs);
    }
    let Ok(v) = resp.json::<Value>().await else {
        return local_fallback(obs);
    };

    let mut text = v
        .get("output_text")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    if text.trim().is_empty() {
        if let Some(arr) = v.get("output").and_then(|x| x.as_array()) {
            let mut parts = Vec::new();
            for item in arr {
                let itype = item.get("type").and_then(|x| x.as_str()).unwrap_or("");
                if let Some(content) = item.get("content").and_then(|x| x.as_array()) {
                    for blk in content {
                        let btype = blk.get("type").and_then(|x| x.as_str()).unwrap_or("");
                        if (itype == "message" || btype == "output_text") && btype != "reasoning_text" {
                            if let Some(t) = blk.get("text").and_then(|x| x.as_str()) {
                                parts.push(t.to_string());
                            }
                        }
                    }
                }
            }
            text = parts.join("\n");
        }
    }

    parse_advice(&text).unwrap_or_else(|| local_fallback(obs))
}

// ───────── おでかけの土産話（Adaption で生成） ─────────

const SOUVENIR_INSTRUCTIONS: &str = r#"あなたはWindowsデスクトップの部屋に住む育成キャラ「ドパガキ＆セロガキ」です。
おでかけ（探検）から部屋に帰ってきたところで、プレイヤーに「どこへ行って、何を見てきて、どうやっておみやげアイテムを拾ったか」を楽しく話してください。
場所は架空のファンタジー・電脳世界・自然のスポットにしてください（現実のファイルやPC内部の話はしないこと）。

必ず以下のJSONオブジェクトのみを出力してください（前後に余計な文章や説明を書かないこと）:
{
  "place": "12文字以内の架空の場所名（例: ネオンのゲーム街 / 木漏れ日のこみち）",
  "story": "75文字以内でキャラの口調になりきった土産話（どこで何を見てきて、アイテムをどう見つけたか）"
}"#;

#[derive(Debug, Clone)]
pub struct SouvenirRequest {
    pub look_id: String,
    pub look_name: String,
    pub alignment: String,
    pub side: String,
    pub item_name: String,
    pub rare: bool,
    pub new_item: bool,
    pub top_apps: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SouvenirStory {
    pub place: String,
    pub text: String,
    pub item_name: String,
    pub side: String,
    pub rare: bool,
    pub source: String,
    pub at_ts: u64,
}

pub fn local_souvenir_fallback(req: &SouvenirRequest, now_ts: u64) -> SouvenirStory {
    let mut rng = rand::rng();
    let (places, stories): (&[&str], &[&str]) = if req.side == "dopa" {
        (
            &["ネオンのアーケード", "2倍速の路地裏", "キラキラ電脳広場", "ガチャガチャ通り"],
            if req.rare {
                &[
                    "奥の隠しステージがピカピカ光っててさ！一番目立つとこから「{item}」ゲットしてきたよ！",
                    "超レアな虹色筐体のうらで「{item}」発見！テンション爆上がりなんだけど！",
                ]
            } else {
                &[
                    "ネオンがギラギラしてる通りで遊んでたら、屋台のすみで「{item}」みつけたんだー！",
                    "音ゲーみたいなリズムの街をダッシュしてたら、ぴょこんと「{item}」が転がってきたよ！",
                    "みんなが早送りみたいに歩いてる広場で、「{item}」拾って帰ってきたよ！似合う？",
                ]
            },
        )
    } else {
        (
            &["木漏れ日のこみち", "しずかな図書館の窓辺", "そよ風の丘", "ハーブ茶のテラス"],
            if req.rare {
                &[
                    "森のいちばん奥、光がすーっと差す切り株の上でめずらしい「{item}」を見つけたよ。",
                    "静かな池のほとりで深呼吸してたら、そっと「{item}」が風に運ばれてきたんだ。",
                ]
            } else {
                &[
                    "あったかい日だまりでお昼寝してたら、となりのベンチに「{item}」が置いてあったよ。",
                    "葉っぱがさらさら揺れる道をのんびり歩いてたら、「{item}」を見つけたんだ。はい、おみやげ。",
                    "小鳥の声をききながらお散歩してたら、きれいな「{item}」を拾ったよ。落ち着く場所だったな。",
                ]
            },
        )
    };

    let place = places[rng.random_range(0..places.len())].to_string();
    let tmpl = stories[rng.random_range(0..stories.len())];
    let mut text = tmpl.replace("{item}", &req.item_name);
    if !req.new_item {
        text.push_str("（もう持ってるやつだったけど嬉しかったよ）");
    }

    SouvenirStory {
        place,
        text,
        item_name: req.item_name.clone(),
        side: req.side.clone(),
        rare: req.rare,
        source: "local".into(),
        at_ts: now_ts,
    }
}

fn parse_souvenir(raw: &str, req: &SouvenirRequest, now_ts: u64) -> Option<SouvenirStory> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end <= start {
        return None;
    }
    let v: Value = serde_json::from_str(&raw[start..=end]).ok()?;
    let place = v
        .get("place")
        .and_then(|x| x.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(18).collect::<String>())
        .unwrap_or_else(|| {
            if req.side == "dopa" {
                "ネオンの街".into()
            } else {
                "木漏れ日の森".into()
            }
        });
    let text = v
        .get("story")
        .or_else(|| v.get("text"))
        .or_else(|| v.get("dialogue"))
        .and_then(|x| x.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())?
        .chars()
        .take(96)
        .collect::<String>();

    Some(SouvenirStory {
        place,
        text,
        item_name: req.item_name.clone(),
        side: req.side.clone(),
        rare: req.rare,
        source: "adaption".into(),
        at_ts: now_ts,
    })
}

pub async fn fetch_souvenir_story(
    client: &reqwest::Client,
    cfg: &AdaptionConfig,
    req: &SouvenirRequest,
    now_ts: u64,
) -> SouvenirStory {
    if !cfg.enabled() {
        return local_souvenir_fallback(req, now_ts);
    }

    let side_desc = if req.side == "dopa" {
        "ドパの世界（ネオン街・ゲームセンター・にぎやかな電脳スポット）"
    } else {
        "セロの世界（木漏れ日の森・静かな図書館・そよ風の丘・落ち着いたカフェ）"
    };
    let apps_hint = if req.top_apps.is_empty() {
        "特になし".to_string()
    } else {
        req.top_apps
            .iter()
            .take(3)
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let user_prompt = format!(
        "キャラの見た目: {} (look_id={}, alignment={})\n行ってきた世界: {}\n拾ってきたアイテム: 「{}」（レア={}, 初入手={}）\nプレイヤーの最近のアプリ: {}\n帰ってきたばかりのテンションで、どこで何を見てきたかの土産話をJSONのみで返してください。",
        req.look_name,
        req.look_id,
        req.alignment,
        side_desc,
        req.item_name,
        if req.rare { "はい" } else { "いいえ" },
        if req.new_item { "はい" } else { "もう持っていた" },
        apps_hint,
    );

    let is_stack = cfg.model.starts_with("stack/") || cfg.model.starts_with("stack:");
    let mut body = json!({
        "model": cfg.model,
        "instructions": SOUVENIR_INSTRUCTIONS,
        "input": user_prompt,
        "max_output_tokens": 512,
        "temperature": 0.95,
    });
    if is_stack {
        body["agentic_memory"] = json!(true);
        body["self_improvement"] = json!(true);
    }

    let Ok(resp) = client
        .post(ADAPTION_ENDPOINT)
        .bearer_auth(&cfg.api_key)
        .timeout(Duration::from_secs(15))
        .json(&body)
        .send()
        .await
    else {
        return local_souvenir_fallback(req, now_ts);
    };
    if !resp.status().is_success() {
        return local_souvenir_fallback(req, now_ts);
    }
    let Ok(v) = resp.json::<Value>().await else {
        return local_souvenir_fallback(req, now_ts);
    };

    let mut text = v
        .get("output_text")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    if text.trim().is_empty() {
        if let Some(arr) = v.get("output").and_then(|x| x.as_array()) {
            let mut parts = Vec::new();
            for item in arr {
                let itype = item.get("type").and_then(|x| x.as_str()).unwrap_or("");
                if let Some(content) = item.get("content").and_then(|x| x.as_array()) {
                    for blk in content {
                        let btype = blk.get("type").and_then(|x| x.as_str()).unwrap_or("");
                        if (itype == "message" || btype == "output_text") && btype != "reasoning_text" {
                            if let Some(t) = blk.get("text").and_then(|x| x.as_str()) {
                                parts.push(t.to_string());
                            }
                        }
                    }
                }
            }
            text = parts.join("\n");
        }
    }

    parse_souvenir(&text, req, now_ts).unwrap_or_else(|| local_souvenir_fallback(req, now_ts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// テストごとに temp の下へユニークなフォルダを作り、終わったら消す
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "dopa_sero_test_{name}_{}_{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("テスト用フォルダを作れませんでした");
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn settings(key: &str, model: &str) -> AdaptionSettings {
        AdaptionSettings {
            api_key: key.to_string(),
            model: model.to_string(),
        }
    }

    #[test]
    fn save_then_load_uses_settings_key() {
        let dir = TempDir::new("save_load");
        let s = settings("sk-settings-1234abcd", "my-model");
        s.save(&dir.0).unwrap();

        // ファイルから読み直して中身が同じか
        assert_eq!(AdaptionSettings::load(&dir.0), s);
        assert!(!dir.0.join(format!("{SETTINGS_FILE}.tmp")).exists());

        // 設定ファイルのキーは環境変数より強いので、実際の環境変数があっても settings になる
        let cfg = AdaptionConfig::load_settings(&dir.0);
        assert_eq!(cfg.api_key, "sk-settings-1234abcd");
        assert_eq!(cfg.key_source, KeySource::Settings);
        assert_eq!(cfg.model, "my-model");
        assert!(cfg.enabled());
    }

    #[test]
    fn settings_key_beats_env_key() {
        let cfg = AdaptionConfig::resolve(&settings("from-settings-key", ""), Some("from-env-key"), None);
        assert_eq!(cfg.api_key, "from-settings-key");
        assert_eq!(cfg.key_source, KeySource::Settings);
    }

    #[test]
    fn env_key_used_when_no_settings_key() {
        let cfg = AdaptionConfig::resolve(&AdaptionSettings::default(), Some("  from-env-key  "), None);
        assert_eq!(cfg.api_key, "from-env-key");
        assert_eq!(cfg.key_source, KeySource::Env);
    }

    #[test]
    fn clearing_settings_key_falls_back_to_env_then_none() {
        let dir = TempDir::new("clear_key");
        let mut s = settings("sk-settings-1234abcd", "");
        s.save(&dir.0).unwrap();

        s.apply_update(None, None, true).unwrap();
        s.save(&dir.0).unwrap();
        let loaded = AdaptionSettings::load(&dir.0);
        assert_eq!(loaded.api_key, "");
        // キーもモデルも空ならファイルごと消える
        assert!(!dir.0.join(SETTINGS_FILE).exists());

        let with_env = AdaptionConfig::resolve(&loaded, Some("env-key-5678"), None);
        assert_eq!(with_env.key_source, KeySource::Env);
        assert_eq!(with_env.api_key, "env-key-5678");

        let nothing = AdaptionConfig::resolve(&loaded, None, None);
        assert_eq!(nothing.key_source, KeySource::NotSet);
        assert!(!nothing.enabled());
        assert_eq!(nothing.key_hint(), "");

        // 空白だけの環境変数も「なし」扱い
        let blank_env = AdaptionConfig::resolve(&loaded, Some("   "), None);
        assert_eq!(blank_env.key_source, KeySource::NotSet);
    }

    #[test]
    fn model_priority_settings_env_default() {
        let empty = AdaptionSettings::default();
        assert_eq!(AdaptionConfig::resolve(&empty, None, None).model, DEFAULT_MODEL);
        assert_eq!(AdaptionConfig::resolve(&empty, None, Some("")).model, DEFAULT_MODEL);
        assert_eq!(AdaptionConfig::resolve(&empty, None, Some("env-model")).model, "env-model");
        assert_eq!(
            AdaptionConfig::resolve(&settings("", "set-model"), None, Some("env-model")).model,
            "set-model"
        );
        // 設定のモデルが空文字なら env → 既定へ
        assert_eq!(
            AdaptionConfig::resolve(&settings("", "  "), None, Some("env-model")).model,
            "env-model"
        );
    }

    #[test]
    fn apply_update_rules() {
        let mut s = settings("old-key-12345678", "old-model");

        // None は「変更なし」
        s.apply_update(None, None, false).unwrap();
        assert_eq!(s, settings("old-key-12345678", "old-model"));

        // 空文字のキーも「変更なし」
        s.apply_update(Some("  ".into()), None, false).unwrap();
        assert_eq!(s.api_key, "old-key-12345678");

        // 新しいキー（前後の空白は削る）
        s.apply_update(Some("  new-key-87654321 ".into()), None, false).unwrap();
        assert_eq!(s.api_key, "new-key-87654321");

        // モデル Some("") は保存したモデルを消す
        s.apply_update(None, Some(String::new()), false).unwrap();
        assert_eq!(s.model, "");

        // 検証エラーのときは何も変わらない
        let before = s.clone();
        assert!(s.apply_update(Some("ok-key-11112222".into()), Some("bad model!".into()), false).is_err());
        assert_eq!(s, before);
    }

    #[test]
    fn broken_json_is_ignored() {
        let dir = TempDir::new("broken_json");
        fs::write(dir.0.join(SETTINGS_FILE), "{ this is not json").unwrap();
        assert_eq!(AdaptionSettings::load(&dir.0), AdaptionSettings::default());

        // 項目が欠けていても読める（#[serde(default)]）
        fs::write(dir.0.join(SETTINGS_FILE), r#"{"model": "only-model"}"#).unwrap();
        let s = AdaptionSettings::load(&dir.0);
        assert_eq!(s.api_key, "");
        assert_eq!(s.model, "only-model");

        // ファイルが無くても空扱い
        let empty_dir = TempDir::new("no_file");
        assert_eq!(AdaptionSettings::load(&empty_dir.0), AdaptionSettings::default());
    }

    #[test]
    fn mask_shows_only_last_four() {
        assert_eq!(mask_key("sk-1234567890abcd"), "••••abcd");
        assert_eq!(mask_key("12345678"), "••••5678");
        assert_eq!(mask_key("1234567"), "••••");
        assert_eq!(mask_key("ab"), "••••");
        assert_eq!(mask_key(""), "");
        // キー本体がマスク結果に含まれないこと
        assert!(!mask_key("sk-secret-abcd").contains("secret"));
        // Debug 表示にもキー本体が出ないこと
        let cfg = AdaptionConfig::resolve(&settings("sk-secret-wxyz", ""), None, None);
        assert!(!format!("{cfg:?}").contains("secret"));
        assert!(!format!("{:?}", settings("sk-secret-wxyz", "m")).contains("secret"));
    }

    #[test]
    fn save_to_missing_dir_fails() {
        let dir = TempDir::new("missing_dir");
        let missing = dir.0.join("no_such_folder");
        assert!(settings("sk-settings-1234abcd", "").save(&missing).is_err());
    }

    #[test]
    fn saving_only_model_keeps_key() {
        // キー無しの状態からモデルだけ保存: ファイルは残り、キーは空のまま
        let dir = TempDir::new("model_only");
        let mut s = AdaptionSettings::load_strict(&dir.0).unwrap();
        s.apply_update(None, Some("only-model".into()), false).unwrap();
        s.save(&dir.0).unwrap();
        assert!(dir.0.join(SETTINGS_FILE).exists());
        let loaded = AdaptionSettings::load_strict(&dir.0).unwrap();
        assert_eq!(loaded.api_key, "");
        assert_eq!(loaded.model, "only-model");

        // キー保存済みの状態からモデルだけ保存: キーは消えない
        settings("sk-settings-1234abcd", "").save(&dir.0).unwrap();
        let mut s = AdaptionSettings::load_strict(&dir.0).unwrap();
        s.apply_update(None, Some("new-model".into()), false).unwrap();
        s.save(&dir.0).unwrap();
        assert_eq!(
            AdaptionSettings::load_strict(&dir.0).unwrap(),
            settings("sk-settings-1234abcd", "new-model")
        );
    }

    #[test]
    fn summary_json_has_no_key() {
        let cfg = AdaptionConfig::resolve(&settings("sk-secret-wxyz", ""), None, None);
        let text = cfg.summary_json().to_string();
        assert!(!text.contains("sk-secret-wxyz"));
        assert!(!text.contains("secret"));
        assert!(text.contains("wxyz")); // 末尾4文字のヒントだけは出る
    }

    #[test]
    fn clear_key_beats_new_key() {
        let mut s = settings("old-key-12345678", "");
        s.apply_update(Some("new-key-87654321".into()), None, true).unwrap();
        assert_eq!(s.api_key, "");
    }

    #[test]
    fn load_strict_cases() {
        // ファイル無し → 空
        let dir = TempDir::new("strict");
        assert_eq!(AdaptionSettings::load_strict(&dir.0).unwrap(), AdaptionSettings::default());

        // 壊れた JSON → Err（寛容な load は空扱い）
        fs::write(dir.0.join(SETTINGS_FILE), "{ broken").unwrap();
        assert!(AdaptionSettings::load_strict(&dir.0).is_err());
        assert_eq!(AdaptionSettings::load(&dir.0), AdaptionSettings::default());

        // BOM 付きでも正しい JSON なら読める（load も同じ）
        fs::write(
            dir.0.join(SETTINGS_FILE),
            "\u{feff}{\"api_key\": \"bom-key-12345678\", \"model\": \"bom-model\"}",
        )
        .unwrap();
        let expected = settings("bom-key-12345678", "bom-model");
        assert_eq!(AdaptionSettings::load_strict(&dir.0).unwrap(), expected);
        assert_eq!(AdaptionSettings::load(&dir.0), expected);

        // NotFound 以外の読み込み失敗（ここではファイルの代わりにフォルダ）→ Err
        let dir2 = TempDir::new("strict_dir");
        fs::create_dir(dir2.0.join(SETTINGS_FILE)).unwrap();
        assert!(AdaptionSettings::load_strict(&dir2.0).is_err());
    }

    #[test]
    fn model_source_cases() {
        let empty = AdaptionSettings::default();
        assert_eq!(AdaptionConfig::resolve(&empty, None, None).model_source, ModelSource::Default);
        assert_eq!(AdaptionConfig::resolve(&empty, None, Some("  ")).model_source, ModelSource::Default);
        assert_eq!(AdaptionConfig::resolve(&empty, None, Some("env-model")).model_source, ModelSource::Env);
        let cfg = AdaptionConfig::resolve(&settings("", "set-model"), None, Some("env-model"));
        assert_eq!(cfg.model_source, ModelSource::Settings);
        assert_eq!(cfg.summary_json()["model_source"], "settings");
        assert_eq!(ModelSource::Default.as_str(), "default");
    }

    #[test]
    fn env_placeholder_key_is_not_a_key() {
        let empty = AdaptionSettings::default();
        let cfg = AdaptionConfig::resolve(&empty, Some(ENV_KEY_PLACEHOLDER), None);
        assert_eq!(cfg.key_source, KeySource::NotSet);
        assert!(!cfg.enabled());
        // 前後に空白があっても同じ
        let padded = format!("  {ENV_KEY_PLACEHOLDER} ");
        assert_eq!(AdaptionConfig::resolve(&empty, Some(padded.as_str()), None).key_source, KeySource::NotSet);
        // 設定画面のキーがあればそちらが使われる
        let cfg = AdaptionConfig::resolve(&settings("sk-settings-1234abcd", ""), Some(ENV_KEY_PLACEHOLDER), None);
        assert_eq!(cfg.key_source, KeySource::Settings);
    }

    #[test]
    fn migrate_copies_when_only_old_exists() {
        let old = TempDir::new("migrate_old");
        let new = TempDir::new("migrate_new");
        let s = settings("sk-old-place-1234abcd", "old-model");
        s.save(&old.0).unwrap();

        assert!(migrate_settings(&old.0, &new.0));
        assert_eq!(AdaptionSettings::load(&new.0), s);
        // 元のファイルは消さない
        assert!(old.0.join(SETTINGS_FILE).exists());
    }

    #[test]
    fn migrate_does_not_overwrite_new() {
        let old = TempDir::new("migrate_old2");
        let new = TempDir::new("migrate_new2");
        settings("sk-old-place-1234abcd", "").save(&old.0).unwrap();
        let current = settings("sk-new-place-5678efgh", "new-model");
        current.save(&new.0).unwrap();

        assert!(!migrate_settings(&old.0, &new.0));
        assert_eq!(AdaptionSettings::load(&new.0), current);
    }

    #[test]
    fn migrate_does_nothing_without_old() {
        let old = TempDir::new("migrate_old3");
        let new = TempDir::new("migrate_new3");

        assert!(!migrate_settings(&old.0, &new.0));
        assert!(!new.0.join(SETTINGS_FILE).exists());
    }

    #[test]
    fn validation_rejects_bad_input() {
        assert!(validate_api_key("abc def").is_err());
        assert!(validate_api_key("abc\tdef").is_err());
        assert!(validate_api_key("abc\u{0007}def").is_err());
        assert!(validate_api_key("キー").is_err());
        assert!(validate_api_key(&"a".repeat(513)).is_err());
        assert!(validate_api_key(&"a".repeat(512)).is_ok());
        assert_eq!(validate_api_key("  sk-ok_KEY.123  ").unwrap(), "sk-ok_KEY.123");

        assert!(validate_model("bad model").is_err());
        assert!(validate_model("model;rm").is_err());
        assert!(validate_model("モデル").is_err());
        assert!(validate_model(&"m".repeat(129)).is_err());
        assert_eq!(validate_model(" stack/my-stack:v1.2_x ").unwrap(), "stack/my-stack:v1.2_x");
        assert_eq!(validate_model(DEFAULT_MODEL).unwrap(), DEFAULT_MODEL);
    }
}
