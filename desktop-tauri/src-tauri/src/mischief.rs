//! ドパる・セロる（キャラが予告してからちょっかいを出す）の決まりごとだけを書いたモジュール。
//!
//! - ドパる：ドパ寄りのキャラが、刺激（ドーパミン）が足りなくなって暴れる
//! - セロる：セロ寄りのキャラが、落ち着き（セロトニン）が足りなくなってぐずる
//!
//! ここには Windows API も Tauri も出てこない（std / serde / serde_json だけ）。
//! 乱数も引数で受け取るので、Linux でも `cargo test` で同じ結果をくり返し確かめられる。
//! 実際にゲームを開いたり、吹き出しのウィンドウを動かしたりするのは lib.rs と desktop_pet.rs の担当。
//!
//! 時間はすべて「アプリが起動してからの秒数」（now）で受け取る。
//! 「何秒まで予告を出す」などは now との比較で決めるので、呼ぶ間隔がばらついても大丈夫。

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// ───────── 種類・側・設定 ─────────

/// ドパる側か、セロる側か
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Doparu,
    Seroru,
}

impl Side {
    pub fn as_str(&self) -> &'static str {
        match self {
            Side::Doparu => "doparu",
            Side::Seroru => "seroru",
        }
    }

    /// 吹き出しのふちの色。ドパはピンク、セロはみどり（既存の画面の色に合わせる）
    pub fn accent(&self) -> &'static str {
        match self {
            Side::Doparu => "#EC4899",
            Side::Seroru => "#10B981",
        }
    }
}

/// ちょっかいの種類1つ分の決まりごと
#[derive(Debug, Clone, Copy)]
pub struct KindInfo {
    /// status や設定に出す名前（フロントとこの文字列で話す）
    pub id: &'static str,
    pub side: Side,
    /// 強め＝ゲージが底（STRONG_GAUGE 未満）のときだけ選ばれる
    pub strong: bool,
    /// 設定に何も書かれていないときのオン/オフ
    pub default_on: bool,
}

/// 全部の種類。並び順は設定画面の表示順にもなる
pub const KINDS: &[KindInfo] = &[
    KindInfo { id: "bounce", side: Side::Doparu, strong: false, default_on: true },
    KindInfo { id: "edge_flail", side: Side::Doparu, strong: false, default_on: true },
    KindInfo { id: "game_invite", side: Side::Doparu, strong: false, default_on: true },
    KindInfo { id: "browser_dive", side: Side::Doparu, strong: true, default_on: false },
    KindInfo { id: "lie_down", side: Side::Seroru, strong: false, default_on: true },
    KindInfo { id: "slow_talk", side: Side::Seroru, strong: false, default_on: true },
    KindInfo { id: "breathing", side: Side::Seroru, strong: true, default_on: false },
];

pub fn find_kind(id: &str) -> Option<&'static KindInfo> {
    KINDS.iter().find(|k| k.id == id)
}

/// 登録したゲーム（設定タブから入れる）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEntry {
    pub name: String,
    pub target: String,
}

/// ドパる・セロるの設定。save_data.json に PetState.mischief として保存する。
/// 全体のオン/オフだけは、保存データの互換のため既存の PetState.frenemy_enabled を使う
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MischiefSettings {
    /// "calm"（おとなしい）| "normal"（ふつう）| "wild"（やんちゃ）
    pub frequency: String,
    /// 種類ごとのオン/オフ。書かれていない種類は KindInfo.default_on を使う
    pub kinds: BTreeMap<String, bool>,
    pub game: Option<GameEntry>,
    /// YouTube でのちょっかい（Chrome拡張が status を読んで、ページの中で予告してから動かす）。
    /// 古い save_data.json には無いので、無ければ既定値で読む
    #[serde(default)]
    pub youtube: YoutubeSettings,
}

impl Default for MischiefSettings {
    fn default() -> Self {
        Self { frequency: "normal".into(), kinds: BTreeMap::new(), game: None, youtube: YoutubeSettings::default() }
    }
}

pub const FREQUENCIES: &[&str] = &["calm", "normal", "wild"];

impl MischiefSettings {
    /// ゲージの減り方の倍率。やんちゃほど早く減る
    pub fn freq_mult(&self) -> f64 {
        match self.frequency.as_str() {
            "calm" => 0.6,
            "wild" => 1.6,
            _ => 1.0,
        }
    }

    /// 前回が終わってから、次を始めてよいまでの秒数
    pub fn cooldown_sec(&self) -> f64 {
        match self.frequency.as_str() {
            "calm" => 60.0 * 60.0,
            "wild" => 20.0 * 60.0,
            _ => 30.0 * 60.0,
        }
    }

    /// 直近1時間に始めてよい回数
    pub fn max_per_hour(&self) -> usize {
        match self.frequency.as_str() {
            "calm" => 1,
            "wild" => 3,
            _ => 2,
        }
    }

    pub fn kind_on(&self, id: &str) -> bool {
        match self.kinds.get(id) {
            Some(v) => *v,
            None => find_kind(id).map(|k| k.default_on).unwrap_or(false),
        }
    }

    /// 全部の種類のオン/オフ（書かれていない種類は既定値で埋める）
    pub fn kinds_json(&self) -> Value {
        let mut m = serde_json::Map::new();
        for k in KINDS {
            m.insert(k.id.to_string(), Value::Bool(self.kind_on(k.id)));
        }
        Value::Object(m)
    }
}

// ───────── YouTube ─────────
//
// アプリは設定を持って status に出すだけ。いつ予告していつ動かすかは Chrome拡張（youtube-extension/yt-pranks.js）が決める。
// 間隔（every_sec）は「YouTube を見ている時間」で数える秒数。撮影などで短くもできるように、秒で細かく選べる

/// 間隔の下限と上限（秒）。予告に3秒かかるので、10秒より短くはしない
pub const YT_EVERY_MIN: u32 = 10;
pub const YT_EVERY_MAX: u32 = 3600;
/// 元に戻すまでの秒数の下限と上限。0 は「戻さない」
pub const YT_REVERT_MIN: u32 = 5;
pub const YT_REVERT_MAX: u32 = 3600;
/// 「数秒先へ飛ばす」の秒数の下限と上限
pub const YT_SEEK_MIN: u32 = 1;
pub const YT_SEEK_MAX: u32 = 120;
/// 「速くする」の速さ（倍率）の下限と上限。設定画面から数字でも入れられるので範囲で決める
pub const YT_SPEED_MIN: f64 = 1.05;
pub const YT_SPEED_MAX: f64 = 4.0;
/// 「ゆっくり＋モノクロ」の速さの下限と上限。1.0 は速さを変えない（白黒だけ）
pub const YT_CALM_MIN: f64 = 0.25;
pub const YT_CALM_MAX: f64 = 1.0;
/// 「次の動画へ」を出す場所：Shorts だけ / ふつうの動画・ホームでも
pub const YT_SKIP_SCOPES: &[&str] = &["shorts", "all"];
/// YouTube の種類（設定画面の並び順・「今すぐ試す」で使う）
pub const YT_KINDS: &[&str] = &["speed", "skip", "seek", "calm"];

/// ドパ寄りのとき、再生中の動画を速くする
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubeSpeed {
    pub on: bool,
    pub every_sec: u32,
    pub rate: f64,
    pub revert_sec: u32,
}

impl Default for YoutubeSpeed {
    fn default() -> Self {
        Self { on: true, every_sec: 600, rate: 2.0, revert_sec: 60 }
    }
}

/// ドパ寄りのとき、Shorts で次の動画へスクロールする（"all" ならふつうの動画・ホームでもおすすめを開く）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubeSkip {
    pub on: bool,
    pub every_sec: u32,
    pub scope: String,
}

impl Default for YoutubeSkip {
    fn default() -> Self {
        Self { on: true, every_sec: 600, scope: "shorts".into() }
    }
}

/// ドパ寄りのとき、再生中の動画を数秒先へ飛ばす
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubeSeek {
    pub on: bool,
    pub every_sec: u32,
    pub seconds: u32,
}

impl Default for YoutubeSeek {
    fn default() -> Self {
        Self { on: true, every_sec: 600, seconds: 5 }
    }
}

/// セロ寄りのとき、ゆっくり再生にして画面を白黒にする
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubeCalm {
    pub on: bool,
    pub every_sec: u32,
    pub rate: f64,
    pub mono: bool,
    pub revert_sec: u32,
}

impl Default for YoutubeCalm {
    fn default() -> Self {
        Self { on: true, every_sec: 600, rate: 0.75, mono: true, revert_sec: 60 }
    }
}

/// YouTube でのちょっかいの設定まとめ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YoutubeSettings {
    /// YouTube でもちょっかいを出すか（全体のオン/オフとは別）
    pub enabled: bool,
    /// 見た目（ドパ寄り・セロ寄り）に関係なく出す。オフなら、ドパの種類はドパ寄りのとき、
    /// セロの種類はセロ寄りのときだけ。撮影のときにいつでも出せるように
    pub any_look: bool,
    pub speed: YoutubeSpeed,
    pub skip: YoutubeSkip,
    pub seek: YoutubeSeek,
    pub calm: YoutubeCalm,
}

impl Default for YoutubeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            any_look: false,
            speed: YoutubeSpeed::default(),
            skip: YoutubeSkip::default(),
            seek: YoutubeSeek::default(),
            calm: YoutubeCalm::default(),
        }
    }
}

const YT_EVERY_ERR: &str = "YouTubeのちょっかいの間隔は 10秒〜60分 の間で選んでね";
const YT_REVERT_ERR: &str = "元に戻すまでの時間は 戻さない か 5秒〜60分 の間で選んでね";

/// 入力の obj に key があれば bool として読む。無ければ今の値のまま
fn yt_bool(obj: &serde_json::Map<String, Value>, key: &str, cur: bool) -> Result<bool, String> {
    match obj.get(key) {
        None => Ok(cur),
        Some(x) => x.as_bool().ok_or_else(|| "YouTubeの設定のオン/オフの値がおかしいです".to_string()),
    }
}

/// 文字列の選択肢から1つ。無ければ今の値のまま、選択肢に無ければ err
fn yt_str(obj: &serde_json::Map<String, Value>, key: &str, cur: &str, choices: &[&str], err: &str) -> Result<String, String> {
    match obj.get(key) {
        None => Ok(cur.to_string()),
        Some(x) => match x.as_str() {
            Some(v) if choices.contains(&v) => Ok(v.to_string()),
            _ => Err(err.into()),
        },
    }
}

/// 倍率（小数）。小数第2位までに丸めてから、min〜max の間か確かめる
/// （1.2345 のような入力は 1.23 として保存する。0.1+0.2 のような小さなずれもここで消える）
fn yt_rate(obj: &serde_json::Map<String, Value>, key: &str, cur: f64, min: f64, max: f64, err: &str) -> Result<f64, String> {
    match obj.get(key) {
        None => Ok(cur),
        Some(x) => x
            .as_f64()
            .filter(|v| v.is_finite())
            .map(|v| (v * 100.0).round() / 100.0)
            .filter(|v| *v >= min - 1e-9 && *v <= max + 1e-9)
            .ok_or_else(|| err.to_string()),
    }
}

/// 秒数（整数だけ）。min〜max の間か、zero_ok なら 0 も受け付ける
fn yt_secs(obj: &serde_json::Map<String, Value>, key: &str, cur: u32, min: u32, max: u32, zero_ok: bool, err: &str) -> Result<u32, String> {
    match obj.get(key) {
        None => Ok(cur),
        Some(x) => x
            .as_u64()
            .filter(|v| (zero_ok && *v == 0) || (u64::from(min)..=u64::from(max)).contains(v))
            .map(|v| v as u32)
            .ok_or_else(|| err.to_string()),
    }
}

/// speed / skip / seek / calm の中身。書いていなければ None（今の値のまま）、オブジェクト以外ならエラー
fn yt_sub<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Result<Option<&'a serde_json::Map<String, Value>>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(m)) => Ok(Some(m)),
        Some(_) => Err("YouTubeの設定の形がおかしいです".into()),
    }
}

/// 間隔の秒数を読む（どの種類も同じ決まり）
fn yt_every(o: &serde_json::Map<String, Value>, cur: u32) -> Result<u32, String> {
    yt_secs(o, "every_sec", cur, YT_EVERY_MIN, YT_EVERY_MAX, false, YT_EVERY_ERR)
}

/// 元に戻すまでの秒数を読む（0 は戻さない）
fn yt_revert(o: &serde_json::Map<String, Value>, cur: u32) -> Result<u32, String> {
    yt_secs(o, "revert_sec", cur, YT_REVERT_MIN, YT_REVERT_MAX, true, YT_REVERT_ERR)
}

/// 設定タブから届いた "youtube" を読む。書いてあるところだけ今の値を上書きする
/// （スイッチ1つだけ変えたときに、ほかの細かい設定が既定値に戻らないように）
pub fn parse_youtube_input(v: Option<&Value>, current: &YoutubeSettings) -> Result<YoutubeSettings, String> {
    let obj = match v {
        None | Some(Value::Null) => return Ok(current.clone()),
        Some(Value::Object(m)) => m,
        Some(_) => return Err("YouTubeの設定の形がおかしいです".into()),
    };
    let mut yt = current.clone();
    yt.enabled = yt_bool(obj, "enabled", yt.enabled)?;
    yt.any_look = yt_bool(obj, "any_look", yt.any_look)?;
    if let Some(o) = yt_sub(obj, "speed")? {
        let s = &mut yt.speed;
        s.on = yt_bool(o, "on", s.on)?;
        s.every_sec = yt_every(o, s.every_sec)?;
        s.rate = yt_rate(o, "rate", s.rate, YT_SPEED_MIN, YT_SPEED_MAX, "速くするときの速さは 1.05倍〜4倍 の間で入れてね")?;
        s.revert_sec = yt_revert(o, s.revert_sec)?;
    }
    if let Some(o) = yt_sub(obj, "skip")? {
        let s = &mut yt.skip;
        s.on = yt_bool(o, "on", s.on)?;
        s.every_sec = yt_every(o, s.every_sec)?;
        s.scope = yt_str(o, "scope", &s.scope, YT_SKIP_SCOPES, "「次の動画へ」の場所は Shortsだけ / ふつうの動画も から選んでね")?;
    }
    if let Some(o) = yt_sub(obj, "seek")? {
        let s = &mut yt.seek;
        s.on = yt_bool(o, "on", s.on)?;
        s.every_sec = yt_every(o, s.every_sec)?;
        s.seconds = yt_secs(o, "seconds", s.seconds, YT_SEEK_MIN, YT_SEEK_MAX, false, "飛ばす秒数は 1秒〜120秒 の間で選んでね")?;
    }
    if let Some(o) = yt_sub(obj, "calm")? {
        let s = &mut yt.calm;
        s.on = yt_bool(o, "on", s.on)?;
        s.every_sec = yt_every(o, s.every_sec)?;
        s.rate = yt_rate(o, "rate", s.rate, YT_CALM_MIN, YT_CALM_MAX, "ゆっくりにするときの速さは 0.25倍〜1倍（1倍は変えない）の間で入れてね")?;
        s.mono = yt_bool(o, "mono", s.mono)?;
        s.revert_sec = yt_revert(o, s.revert_sec)?;
    }
    Ok(yt)
}

// ───────── ゲージ ─────────

/// 0〜100。満タンのときは何もしない。減ってくると、ちょっかいを出しやすくなる
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gauges {
    /// 刺激（ドーパミン）。まじめな作業が続くと減る → ドパる
    pub shigeki: f64,
    /// 落ち着き（セロトニン）。動画やゲームが続くと減る → セロる
    pub ochitsuki: f64,
}

impl Default for Gauges {
    fn default() -> Self {
        Self { shigeki: 100.0, ochitsuki: 100.0 }
    }
}

/// 作業が続いたときに空になるまでの秒数（45分）
const DRAIN_SEC: f64 = 2700.0;
/// どちらでもない画面のときは、その倍の時間でゆっくり減る（90分）
const DRAIN_SEC_NEUTRAL: f64 = 5400.0;
/// 反対側のことをしていると満タンになるまでの秒数（10分）
const FILL_SEC: f64 = 600.0;
/// 離席中に落ち着きが満タンになるまでの秒数（30分）
const FILL_SEC_IDLE: f64 = 1800.0;

impl Gauges {
    /// activity（"sero" | "dopa" | "neutral" | "idle"）を dt 秒続けたぶん動かす。
    /// 頻度の倍率 mult は「減る速さ」にだけ掛ける（満たされる速さは頻度に関係なく同じ）
    pub fn update(&mut self, activity: &str, dt: f64, mult: f64) {
        let (ds, do_) = match activity {
            "sero" => (-100.0 / DRAIN_SEC * mult, 100.0 / FILL_SEC),
            "dopa" => (100.0 / FILL_SEC, -100.0 / DRAIN_SEC * mult),
            "neutral" => (-100.0 / DRAIN_SEC_NEUTRAL * mult, -100.0 / DRAIN_SEC_NEUTRAL * mult),
            "idle" => (0.0, 100.0 / FILL_SEC_IDLE),
            _ => (0.0, 0.0),
        };
        self.shigeki = (self.shigeki + ds * dt).clamp(0.0, 100.0);
        self.ochitsuki = (self.ochitsuki + do_ * dt).clamp(0.0, 100.0);
    }

    /// update と同じだが、allow_drain が false なら減る方向には動かさない（増えるのはそのまま）。
    /// 飼う前や全体オフの間に減ってしまうと、飼った直後やオンにした直後に
    /// いきなりゲージが底で発動してしまうため
    pub fn update_gated(&mut self, activity: &str, dt: f64, mult: f64, allow_drain: bool) {
        let before = *self;
        self.update(activity, dt, mult);
        if !allow_drain {
            self.shigeki = self.shigeki.max(before.shigeki);
            self.ochitsuki = self.ochitsuki.max(before.ochitsuki);
        }
    }

    pub fn get(&self, side: Side) -> f64 {
        match side {
            Side::Doparu => self.shigeki,
            Side::Seroru => self.ochitsuki,
        }
    }

    pub fn set(&mut self, side: Side, v: f64) {
        let v = v.clamp(0.0, 100.0);
        match side {
            Side::Doparu => self.shigeki = v,
            Side::Seroru => self.ochitsuki = v,
        }
    }

    pub fn add(&mut self, side: Side, dv: f64) {
        self.set(side, self.get(side) + dv);
    }

    /// デバッグの「ゲージを空にする」
    pub fn drain(&mut self) {
        self.shigeki = 0.0;
        self.ochitsuki = 0.0;
    }
}

// ───────── 判定に使う純粋関数 ─────────

/// 会議アプリ（Zoom・Teams・Meet など）が前に出ているか。会議中はちょっかいを出さない。
/// Slack はハドル中かどうか見分けられない（ふだんのチャットまで止まる）ので入れない
pub fn is_meeting_app(process_name: &str, window_title: &str) -> bool {
    const PROCS: &[&str] = &[
        "zoom.exe",
        "teams.exe",
        "ms-teams.exe",
        "webex.exe",
        "ciscowebexstart.exe",
        "atmgr.exe",
        "skype.exe",
    ];
    let p = process_name.trim().to_lowercase();
    if PROCS.contains(&p.as_str()) {
        return true;
    }
    let t = window_title.to_lowercase();
    if t.contains("google meet")
        || t.contains("meet - ")
        || t.contains("zoom ミーティング")
        || t.contains("zoom meeting")
        || t.contains("webex")
    {
        return true;
    }
    // Teams はブラウザ版もある。チャット画面まで止めないよう「会議」のタイトルのときだけ
    t.contains("| microsoft teams") && (t.contains("会議") || t.contains("meeting"))
}

/// ゲームの登録内容を確かめて、前後の空白を取ったものを返す。エラーは画面にそのまま出す日本語。
/// ファイルが本当にあるかは、ここでは見ない（純粋関数にしてテストしやすくするため。lib.rs で確かめる）
pub fn validate_game(name: &str, target: &str) -> Result<GameEntry, String> {
    let name = name.trim();
    let target = target.trim();
    let name_len = name.chars().count();
    if name_len == 0 {
        return Err("ゲームの名前を入れてね".into());
    }
    if name_len > 20 {
        return Err("ゲームの名前は20文字までにしてね".into());
    }
    // 向き制御文字は、名前の見た目を入れかえて別のものに見せかけられる（なりすまし）ので入れさせない
    if name.chars().any(|c| c.is_control() || is_bidi_control(c)) {
        return Err("ゲームの名前に使えない文字が入っています".into());
    }
    let target_len = target.chars().count();
    if target_len == 0 {
        return Err("起動先を入れてね".into());
    }
    if target_len > 300 {
        return Err("起動先が長すぎます（300文字まで）".into());
    }
    // " は explorer.exe に渡すときに引数の区切りをずらせてしまうので入れさせない。
    // , も explorer.exe は自分の引数の区切り（/select,パス など）として読むので入れさせない。
    // 向き制御文字は、表示と中身を食いちがわせて「.exe じゃないように見せる」などに使えるので入れさせない
    if target.chars().any(|c| c.is_control() || c == '"' || c == ',' || is_bidi_control(c)) {
        return Err("起動先に使えない文字（\" や , や改行など）が入っています".into());
    }
    let lower = target.to_lowercase();
    for scheme in ["steam://", "com.epicgames.launcher://", "https://"] {
        if lower.starts_with(scheme) {
            if target_len <= scheme.chars().count() {
                return Err("起動先の続きを入れてね".into());
            }
            return Ok(GameEntry { name: name.into(), target: target.into() });
        }
    }
    if is_windows_abs_path(target) {
        // ドライブ文字の「C:」より後ろに : があると、NTFS の「代替データストリーム」
        // （game.exe:隠し.exe のように、ファイルの中に別の中身を隠す仕組み）を指せてしまうので弾く
        if target.chars().skip(3).any(|c| c == ':') {
            return Err("起動先のファイルの場所に : は使えません".into());
        }
        if [".exe", ".lnk", ".url"].iter().any(|ext| lower.ends_with(ext)) {
            return Ok(GameEntry { name: name.into(), target: target.into() });
        }
        return Err("起動先は .exe / .lnk / .url のファイルにしてね".into());
    }
    Err("起動先は steam:// か https:// で始まるアドレス、または C:\\ から始まるファイルの場所にしてね".into())
}

/// 文字の向きを変える制御文字（U+202A〜U+202E、U+2066〜U+2069）か。
/// 例：「game\u{202E}exe.txt」は画面では「gametxt.exe」のように見えてしまう
pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// `X:\` で始まる（ドライブ文字つきの絶対パス）か
pub fn is_windows_abs_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// 設定タブから届いた JSON を読み取る。戻り値は (全体のオン/オフ, 新しい設定)。
/// 知らない種類の id は無視する。kinds が無ければ今の設定のまま。
/// game が null・無い・名前も起動先も空なら登録解除。
/// youtube が無ければ今のまま（ゲームの登録など、youtube を送らない保存で消えないように）
pub fn parse_settings_input(v: &Value, current: &MischiefSettings) -> Result<(bool, MischiefSettings), String> {
    let enabled = v
        .get("enabled")
        .and_then(|x| x.as_bool())
        .ok_or_else(|| "オン/オフの値がありません".to_string())?;
    let frequency = v.get("frequency").and_then(|x| x.as_str()).unwrap_or("");
    if !FREQUENCIES.contains(&frequency) {
        return Err("頻度は おとなしい / ふつう / やんちゃ から選んでね".into());
    }
    let mut kinds = current.kinds.clone();
    if let Some(obj) = v.get("kinds").and_then(|x| x.as_object()) {
        for k in KINDS {
            if let Some(b) = obj.get(k.id).and_then(|x| x.as_bool()) {
                kinds.insert(k.id.to_string(), b);
            }
        }
    }
    // 保存するのは知っている種類だけ（古い・変な id を残さない）
    kinds.retain(|id, _| find_kind(id).is_some());
    let game = match v.get("game") {
        Some(g) if g.is_object() => {
            let name = g.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let target = g.get("target").and_then(|x| x.as_str()).unwrap_or("");
            if name.trim().is_empty() && target.trim().is_empty() {
                None
            } else {
                Some(validate_game(name, target)?)
            }
        }
        // "game" が書いていないときは、今のゲームをそのまま使う（スイッチ1つだけ変えるときに消えないように）。
        // null を書いたときは登録解除
        None => current.game.clone(),
        _ => None,
    };
    let youtube = parse_youtube_input(v.get("youtube"), &current.youtube)?;
    Ok((enabled, MischiefSettings { frequency: frequency.to_string(), kinds, game, youtube }))
}

// ───────── セリフ ─────────

/// pet_lines.json の形：{"looks": {見た目のid: {場面: [セリフ…]}}}。"_note" は読み飛ばす。
/// ai-training/export_app_lines.py が ai-training/lines/*.json から作る（学習データと同じセリフ）
#[derive(Debug, Deserialize)]
struct LinesFile {
    looks: HashMap<String, HashMap<String, Vec<String>>>,
}

/// セリフはビルドのときに exe に埋めこむ（ファイルを別に配る必要がないように）
const LINES_JSON: &str = include_str!("lines/pet_lines.json");

/// 読みこみは最初の1回だけ（毎回 JSON をパースしないように）
fn lines() -> &'static HashMap<String, HashMap<String, Vec<String>>> {
    static LINES: OnceLock<HashMap<String, HashMap<String, Vec<String>>>> = OnceLock::new();
    LINES.get_or_init(|| {
        serde_json::from_str::<LinesFile>(LINES_JSON).map(|f| f.looks).unwrap_or_default()
    })
}

/// その見た目にセリフが無いとき（デバッグでセロ極みにドパらせたときなど）の予備
fn fallback_lines(scene: &str) -> &'static [&'static str] {
    match scene {
        "doparu_notice" => &["うずうず…ドパってきた！ちょっとだけ暴れていい？"],
        "doparu_action" => &["じたばたじたばた！"],
        "doparu_satisfied" => &["ふぅ、スッキリした！じゃましてごめんね"],
        "game_invite" => &["ねぇ、{game}しよ？"],
        "game_declined" => &["ちぇー。またあとでね"],
        "game_accepted" => &["やったー！"],
        "seroru_notice" => &["なんかそわそわ…セロってもいい？"],
        "seroru_action" => &["ふぅ…ゆっくり、ゆっくり…"],
        "seroru_calmed" => &["ふぅ…落ち着いた。ありがとう"],
        _ => &["……"],
    }
}

/// 「あとでね」と言われたときの返事。データに無いので、ここに側ごとに書いておく
const LATER_DOPARU: &[&str] = &["はーい…がまんする！", "ちぇー、じゃああとでね！", "わかった、おとなしくしてる！"];
const LATER_SERORU: &[&str] = &["うん…またあとでね", "わかった、もう少しがまんするね", "そっか…じゃあ、あとでね"];

/// 行動のセリフを、今の動きに合うものから選ぶための目印。
/// （行動のセリフは「ジャンプ」「ブラウザ」などいろいろ混ざっているので、ずれた動きのセリフを避ける）
/// セリフ JSON は PR #8 のデータの写しなので直さず、こちらの目印で選び分ける
fn kind_hints(kind: &str) -> &'static [&'static str] {
    match kind {
        "bounce" => &["タイトルバー", "ジャンプ", "ぴょん"],
        // 「じたばた」はタイトルバーの上でじたばたするセリフにも出てくるので、はしに着く動きの目印は「はし」だけ
        "edge_flail" => &["はし"],
        "browser_dive" => &["ブラウザ"],
        "lie_down" => &["横", "寝そべ", "ごろん", "ごろーん", "ごろり", "おひるね", "まるくなる"],
        "slow_talk" => &["ゆっくり", "のろのろ", "ゆるり", "のんびり", "急がない", "急がなく", "のそのそ", "ぼーっと", "……"],
        _ => &[],
    }
}

/// 呼吸を誘う言葉。深呼吸は breathing（「する」ボタンつき）でだけ誘う。
/// ほかの動きで「深呼吸しよ？」と言うと、ボタンが無いのに誘っていることになるため
const BREATH_WORDS: &[&str] = &["深呼吸", "しんこきゅう", "呼吸", "息を"];

/// その動きのときに選ばないセリフの目印。別の種類の動きをはっきり言っているもの。
/// notice（予告）は true。予告は「ちょっとセロるね」など動きを言わないものが多いが、
/// 「まどのうえいくよ」のように行き先を言うものは、ウィンドウに乗らない動きでは選ばない
fn kind_excludes(kind: &str, notice: bool) -> &'static [&'static str] {
    if notice {
        return match kind {
            // ウィンドウに乗る動き（bounce・lie_down）以外では、ウィンドウに行くと予告しない
            "bounce" | "lie_down" => BREATH_WORDS,
            _ => &["まど", "ウィンドウ", "窓", "タイトルバー", "深呼吸", "しんこきゅう", "呼吸", "息を"],
        };
    }
    match kind {
        // 「はし」だけだと「はしっちゃう（走る）」まで外れるので、画面のはしを言う「のはし」で見る
        "bounce" => &["ブラウザ", "のはし", "寝そべ", "横", "ごろ"],
        "edge_flail" => &["ブラウザ", "タイトルバー", "ウィンドウ", "まど", "窓", "寝そべ", "横"],
        "browser_dive" => &["タイトルバー", "のはし", "ウィンドウ", "まど", "窓", "寝そべ", "横"],
        "lie_down" => &["深呼吸", "しんこきゅう", "呼吸", "息を", "歩"],
        // slow_talk はその場で座って話すので、寝そべる・隠れるセリフも選ばない
        "slow_talk" => &["深呼吸", "しんこきゅう", "呼吸", "息を", "ごろ", "横", "寝そべ", "おひるね", "隠"],
        "breathing" => &[],
        _ => BREATH_WORDS,
    }
}

/// 0.0〜1.0 の乱数から、長さ n のどれか1つの番号を選ぶ
fn pick_index(n: usize, rng: &mut dyn FnMut() -> f64) -> usize {
    let r = rng().clamp(0.0, 0.999_999);
    ((r * n as f64) as usize).min(n.saturating_sub(1))
}

/// アプリ名をセリフに入れやすい形にする（".exe" を取り、長すぎるものは切る）
pub fn display_app(label: &str) -> String {
    let t = label.trim();
    let t = if t.to_ascii_lowercase().ends_with(".exe") { &t[..t.len() - 4] } else { t };
    t.chars().take(20).collect()
}

/// 見た目 form_id の場面 scene のセリフを1つ選び、{app} と {game} を置きかえる。
/// アプリ名が空なら {app} を含むセリフは選ばない（全部含むなら「それ」と言いかえる）。ゲーム名も同じ
pub fn pick_line(
    form_id: &str,
    scene: &str,
    kind: &str,
    app: &str,
    game: &str,
    rng: &mut dyn FnMut() -> f64,
) -> String {
    let owned: Vec<String> = match lines().get(form_id).and_then(|m| m.get(scene)) {
        Some(v) if !v.is_empty() => v.clone(),
        _ => fallback_lines(scene).iter().map(|s| s.to_string()).collect(),
    };
    // アプリ名・ゲーム名が無いとき、それを含むセリフをよける
    let mut pool: Vec<&String> = owned
        .iter()
        .filter(|l| !(app.is_empty() && l.contains("{app}")) && !(game.is_empty() && l.contains("{game}")))
        .collect();
    if pool.is_empty() {
        pool = owned.iter().collect();
    }
    // 予告・行動のセリフは、別の動きをはっきり言っているものを先に外す。
    // 全部外れてしまうときだけ元に戻す（何も言えないよりはよいため）
    let is_notice = scene.ends_with("_notice");
    if is_notice || scene.ends_with("_action") {
        let ex = kind_excludes(kind, is_notice);
        let kept: Vec<&String> = pool.iter().copied().filter(|l| !ex.iter().any(|w| l.contains(w))).collect();
        if !kept.is_empty() {
            pool = kept;
        }
    }
    // 行動のセリフは、今の動きに合うものを優先する
    let hints = kind_hints(kind);
    if scene.ends_with("_action") && !hints.is_empty() {
        let matched: Vec<&String> = pool.iter().copied().filter(|l| hints.iter().any(|h| l.contains(h))).collect();
        if !matched.is_empty() {
            pool = matched;
        }
    }
    let line = pool[pick_index(pool.len(), rng)];
    let app_text = if app.is_empty() { "それ" } else { app };
    let game_text = if game.is_empty() { "ゲーム" } else { game };
    line.replace("{app}", app_text).replace("{game}", game_text)
}

/// 見た目 look_id の場面 scene のふだんのセリフを1つ選び、{app}・{item}・{game} を置きかえる。
/// 場面のセリフが無ければ None。アプリ名が空なら {app} を含むセリフは選ばない
pub fn pick_look_line(look_id: &str, scene: &str, app: &str, item: &str, rng: &mut dyn FnMut() -> f64) -> Option<String> {
    let all = lines().get(look_id).and_then(|m| m.get(scene)).filter(|v| !v.is_empty())?;
    let pool: Vec<&String> = all
        .iter()
        .filter(|l| !(app.is_empty() && l.contains("{app}")) && !(item.is_empty() && l.contains("{item}")) && !l.contains("{game}"))
        .collect();
    let pool: Vec<&String> = if pool.is_empty() { all.iter().collect() } else { pool };
    let line = pool[pick_index(pool.len(), rng)];
    let app_text = if app.is_empty() { "それ" } else { app };
    let item_text = if item.is_empty() { "おみやげ" } else { item };
    Some(line.replace("{app}", app_text).replace("{item}", item_text).replace("{game}", "ゲーム"))
}

// ───────── 吹き出し ─────────

/// 吹き出し1つ分。中身が変わるたびに新しい id をつける（古い吹き出しのボタンを見分けるため）
#[derive(Debug, Clone, PartialEq)]
pub struct Bubble {
    pub id: u64,
    pub text: String,
    pub accent: &'static str,
    /// (ボタンの id, 表示する文字)
    pub buttons: Vec<(&'static str, &'static str)>,
    /// true なら文字をのろのろ出す（slow_talk）
    pub slow: bool,
}

impl Bubble {
    pub fn to_json(&self) -> Value {
        let buttons: Vec<Value> = self.buttons.iter().map(|(id, label)| json!({"id": id, "label": label})).collect();
        json!({
            "id": self.id,
            "text": self.text,
            "accent": self.accent,
            "buttons": buttons,
            "slow": self.slow,
        })
    }
}

const BTN_LATER: (&str, &str) = ("later", "あとでね");
const BTN_PLAY: (&str, &str) = ("play", "あそぶ");
const BTN_DECLINE: (&str, &str) = ("decline", "あとで");
const BTN_BREATHE: (&str, &str) = ("breathe", "する");
const BTN_BREATHE_LATER: (&str, &str) = ("later", "あとで");

// ───────── 1回の流れ（状態機械） ─────────

/// 予告を出しておく秒数
pub const NOTICE_SEC: f64 = 5.0;
/// 動き（bounce など）を続ける秒数
pub const ACTION_SEC: f64 = 25.0;
/// 行動のセリフを出しておく秒数（slow_talk 以外）
pub const ACTION_LINE_SEC: f64 = 6.0;
/// ボタンの答えを待つ秒数（ゲーム・深呼吸）
pub const ASK_SEC: f64 = 30.0;
/// 「あとでね」の返事を出す秒数
pub const LATER_REPLY_SEC: f64 = 3.0;
/// ゲームを断られた・受けたときのセリフ、終わりのセリフの秒数
pub const REPLY_SEC: f64 = 4.0;
pub const END_SEC: f64 = 4.0;
/// 深呼吸：すー（4秒）はー（4秒）を2回
pub const BREATH_STEP_SEC: f64 = 4.0;
pub const BREATH_STEPS: u32 = 4;
/// ゲームを断られたあと、誘わない秒数（2時間）
pub const SULK_SEC: f64 = 2.0 * 60.0 * 60.0;
/// 発動するか決める間隔
pub const ROLL_INTERVAL_SEC: f64 = 60.0;
/// ゲージがこれ以上なら何もしない
pub const CALM_GAUGE: f64 = 50.0;
/// 強めの種類は、ゲージがこれ未満のときだけ
pub const STRONG_GAUGE: f64 = 15.0;
/// 最後の操作からこれだけたっていないと始めない（タイピング中・操作中はじゃましない）
pub const INPUT_IDLE_SEC: f64 = 3.0;
/// 終わったとき、ゲージをここまでは戻す
pub const END_GAUGE: f64 = 80.0;
/// 「あとでね」・答えなしのときに足すゲージ（少しは満たされる）
pub const LATER_BONUS: f64 = 20.0;
/// ゲームを断られたときに足すゲージ
pub const DECLINE_BONUS: f64 = 30.0;

/// 今どの段階か
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// 予告（「ドパってきた！」＋「あとでね」ボタン）
    Notice,
    /// 動く・ブラウザに飛びこむ
    Acting,
    /// ボタンの答え待ち（ゲームのお誘い・深呼吸のお誘い）
    Asking,
    /// すー…はー…
    Breathing,
    /// 「あとでね」などの返事を見せて、数えずに終わる
    Reply,
    /// 満足・落ち着いたセリフを見せて終わる
    End,
}

/// 進行中の1回分
#[derive(Debug, Clone)]
struct Active {
    kind: &'static str,
    side: Side,
    phase: Phase,
    /// 今の段階が始まった時刻と、終わる時刻
    phase_start: f64,
    phase_until: f64,
    /// 行動のセリフを消す時刻（slow_talk は None で、最後まで出しておく）
    line_until: Option<f64>,
    /// 始めたときの見た目・アプリ名・ゲーム（あとでボタンが押されたときのセリフや起動に使う）
    form_id: String,
    app: String,
    game: Option<GameEntry>,
}

/// tick に渡す「今の様子」
pub struct TickCtx<'a> {
    /// アプリ起動からの秒数
    pub now: f64,
    /// 前の tick からの秒数（ゲージを動かす）
    pub dt: f64,
    /// "sero" | "dopa" | "neutral" | "idle"
    pub activity: &'a str,
    /// 今の見た目の id（"dopa_max" など）
    pub form_id: &'a str,
    /// 見た目の向き "sero" | "dopa" | "neutral"
    pub alignment: &'a str,
    pub adopted: bool,
    /// ドパる・セロる全体のオン/オフ
    pub enabled: bool,
    /// デスクトップペットがオンで、画面に出ているか
    pub pet_visible: bool,
    /// 全画面のアプリ（動画・ゲーム）が前に出ているか
    pub fullscreen: bool,
    /// 最後にキーボードかマウスを触ってからの秒数（打った中身は読まない）
    pub input_idle_sec: f64,
    pub meeting: bool,
    /// 前に出ているのがブラウザか（browser_dive はそのときだけ）
    pub is_browser: bool,
    /// 今のアプリ名（セリフの {app}）。分からないときは空
    pub app_label: &'a str,
    pub settings: &'a MischiefSettings,
}

/// tick・answer の結果。lib.rs はこれを見て、ゲームを開く・回数を数える などをする
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Output {
    /// 吹き出しの中身が変わった
    pub bubble_changed: bool,
    /// 「ドパる・セロるした回数」を1つ増やす
    pub counted: bool,
    /// Chrome 拡張にブラウザへ飛びこむ合図を送る
    pub browser_dive: bool,
    /// このゲームを開く（「あそぶ」が押されたときだけ）
    pub launch_game: Option<GameEntry>,
    /// answer のとき：その答えを受けつけたか（古い吹き出しへの答えなら false）
    pub accepted: bool,
}

/// ドパる・セロるの進行役。保存はしない（アプリを閉じたら途中のものは消える）
#[derive(Debug, Default)]
pub struct MischiefEngine {
    active: Option<Active>,
    bubble: Option<Bubble>,
    bubble_seq: u64,
    /// 前回が終わった時刻（クールダウン用）
    last_end: Option<f64>,
    /// 始めた時刻の記録（1時間の回数上限用。古いものは捨てる）
    history: Vec<f64>,
    /// 次に「発動するか」を決める時刻
    next_roll_at: Option<f64>,
    /// ゲームを断られて、すねている間（この時刻までは誘わない）
    sulk_until: f64,
}

impl MischiefEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn bubble(&self) -> Option<&Bubble> {
        self.bubble.as_ref()
    }

    pub fn bubble_json(&self) -> Value {
        self.bubble.as_ref().map(|b| b.to_json()).unwrap_or(Value::Null)
    }

    /// デスクトップの動き。desktop_pet.rs が読む。
    /// "bounce" | "edge_flail" | "lie_down" | "slow_talk"（その場で座る）| "breathing"（すー/はー中）
    pub fn act(&self) -> Option<&'static str> {
        let a = self.active.as_ref()?;
        match (a.phase, a.kind) {
            (Phase::Acting, k @ ("bounce" | "edge_flail" | "lie_down" | "slow_talk")) => Some(k),
            // 深呼吸のお誘いの間は、その場に座って待つ
            (Phase::Asking, "breathing") => Some("slow_talk"),
            (Phase::Breathing, _) => Some("breathing"),
            _ => None,
        }
    }

    /// status の "active"
    pub fn active_json(&self) -> Value {
        match &self.active {
            None => Value::Null,
            Some(a) => {
                let phase = match a.phase {
                    Phase::Notice => "notice",
                    Phase::Acting | Phase::Asking | Phase::Breathing => "action",
                    Phase::Reply | Phase::End => "end",
                };
                json!({"kind": a.kind, "side": a.side.as_str(), "phase": phase})
            }
        }
    }

    /// status の "mischief" 全体。
    /// status は HTTP（127.0.0.1）でブラウザのページからも読めるので、ゲームは名前だけ出す。
    /// 起動先（target）は「C:\Users\ユーザー名\…」のようにユーザー名が入りうるため出さない。
    /// 設定タブが起動先を表示するときは、Tauri コマンド get_mischief_game で読む
    pub fn status_json(&self, settings: &MischiefSettings, enabled: bool, gauges: &Gauges, count: u64) -> Value {
        let game = settings.game.as_ref().map(|g| json!({"name": g.name}));
        json!({
            "enabled": enabled,
            "frequency": settings.frequency,
            "kinds": settings.kinds_json(),
            "game": game,
            // 拡張と設定タブが読む。構造体のフィールドがそのまま全部出る（既定値で埋まっている）
            "youtube": serde_json::to_value(&settings.youtube).unwrap_or(Value::Null),
            "shigeki": gauges.shigeki.round() as i64,
            "ochitsuki": gauges.ochitsuki.round() as i64,
            "active": self.active_json(),
            "count": count,
        })
    }

    fn set_bubble(&mut self, text: String, accent: &'static str, buttons: Vec<(&'static str, &'static str)>, slow: bool) {
        self.bubble_seq += 1;
        self.bubble = Some(Bubble { id: self.bubble_seq, text, accent, buttons, slow });
    }

    /// 途中でやめる（一時停止・オフにした・全画面になった など）。回数は数えない。
    /// 迷惑をかけたかもしれないので、クールダウンは普通に入れる
    pub fn abort(&mut self, now: f64) -> Output {
        let mut out = Output::default();
        if self.active.take().is_some() {
            self.last_end = Some(now);
        }
        if self.bubble.take().is_some() {
            out.bubble_changed = true;
        }
        out
    }

    /// 2秒ごとに呼ぶ。ゲージを動かし、進行中なら次の段階へ、そうでなければ始めるか決める
    pub fn tick(&mut self, ctx: &TickCtx, gauges: &mut Gauges, rng: &mut dyn FnMut() -> f64) -> Output {
        // 減らすのは「飼っていて・全体オンで」のときだけ（発動できる状態のときだけ）
        let allow_drain = ctx.adopted && ctx.enabled;
        gauges.update_gated(ctx.activity, ctx.dt, ctx.settings.freq_mult(), allow_drain);

        if self.active.is_some() {
            // 途中でも、じゃましてはいけない状況になったら静かにやめる
            if !ctx.adopted || !ctx.enabled || !ctx.pet_visible || ctx.fullscreen || ctx.meeting {
                return self.abort(ctx.now);
            }
            return self.advance(ctx.now, gauges, rng);
        }

        // 消し忘れの吹き出し（デバッグの案内など）を片づける
        let mut out = Output::default();
        if self.bubble.is_some() {
            self.bubble = None;
            out.bubble_changed = true;
        }

        // 発動するか決めるのは 60 秒に1回
        let next = *self.next_roll_at.get_or_insert(ctx.now + ROLL_INTERVAL_SEC);
        if ctx.now < next {
            return out;
        }
        self.next_roll_at = Some(ctx.now + ROLL_INTERVAL_SEC);

        let Some(side) = self.should_start(ctx, gauges) else {
            return out;
        };
        let g = gauges.get(side);
        let p = 0.5 * ((CALM_GAUGE - g) / CALM_GAUGE).powi(2);
        let cands = self.candidates(side, ctx, gauges);
        if cands.is_empty() || rng() >= p {
            return out;
        }
        let kind = cands[pick_index(cands.len(), rng)];
        self.start(kind, ctx, rng)
    }

    /// 始めてよい状況なら、どちらの側かを返す（確率はまだ振らない）
    fn should_start(&mut self, ctx: &TickCtx, gauges: &Gauges) -> Option<Side> {
        if !ctx.adopted || !ctx.enabled || !ctx.pet_visible || ctx.fullscreen || ctx.meeting {
            return None;
        }
        if ctx.input_idle_sec < INPUT_IDLE_SEC {
            return None;
        }
        let side = side_for(ctx.alignment, gauges);
        if gauges.get(side) >= CALM_GAUGE {
            return None;
        }
        if let Some(end) = self.last_end {
            if ctx.now - end < ctx.settings.cooldown_sec() {
                return None;
            }
        }
        // 1時間より前の記録は捨ててから数える
        self.history.retain(|&t| ctx.now - t < 3600.0);
        if self.history.len() >= ctx.settings.max_per_hour() {
            return None;
        }
        Some(side)
    }

    /// その側で今選べる種類
    fn candidates(&self, side: Side, ctx: &TickCtx, gauges: &Gauges) -> Vec<&'static str> {
        let g = gauges.get(side);
        KINDS
            .iter()
            .filter(|k| k.side == side && ctx.settings.kind_on(k.id))
            .filter(|k| !k.strong || g < STRONG_GAUGE)
            .filter(|k| k.id != "game_invite" || (ctx.settings.game.is_some() && ctx.now >= self.sulk_until))
            .filter(|k| k.id != "browser_dive" || ctx.is_browser)
            .map(|k| k.id)
            .collect()
    }

    /// 予告から始める
    fn start(&mut self, kind: &'static str, ctx: &TickCtx, rng: &mut dyn FnMut() -> f64) -> Output {
        let info = find_kind(kind).expect("KINDS にある id だけを渡す");
        let side = info.side;
        let app = display_app(ctx.app_label);
        let notice = pick_line(ctx.form_id, &format!("{}_notice", side.as_str()), kind, &app, "", rng);
        self.history.push(ctx.now);
        self.active = Some(Active {
            kind,
            side,
            phase: Phase::Notice,
            phase_start: ctx.now,
            phase_until: ctx.now + NOTICE_SEC,
            line_until: None,
            form_id: ctx.form_id.to_string(),
            app,
            game: ctx.settings.game.clone(),
        });
        self.set_bubble(notice, side.accent(), vec![BTN_LATER], false);
        Output { bubble_changed: true, ..Output::default() }
    }

    /// デバッグ用：条件・ゲージ・確率・クールダウンを無視して、今すぐ始める。
    /// ただし「飼っている」は必要。ゲーム未登録で game_invite なら案内だけ出す
    pub fn force_start(&mut self, kind: &str, ctx: &TickCtx, rng: &mut dyn FnMut() -> f64) -> Result<Output, String> {
        if !ctx.adopted {
            return Err("まだ飼っていません".into());
        }
        let Some(info) = find_kind(kind) else {
            return Err(format!("知らない種類です: {kind}"));
        };
        self.abort(ctx.now);
        if info.id == "game_invite" && ctx.settings.game.is_none() {
            // 「答えなし」と同じ扱いで数秒だけ見せる
            self.active = Some(Active {
                kind: info.id,
                side: info.side,
                phase: Phase::Reply,
                phase_start: ctx.now,
                phase_until: ctx.now + REPLY_SEC,
                line_until: None,
                form_id: ctx.form_id.to_string(),
                app: String::new(),
                game: None,
            });
            self.set_bubble("ゲームを設定で登録してね".into(), info.side.accent(), vec![], false);
            return Ok(Output { bubble_changed: true, ..Output::default() });
        }
        Ok(self.start(info.id, ctx, rng))
    }

    /// 時間が来たら次の段階へ進める
    fn advance(&mut self, now: f64, gauges: &mut Gauges, rng: &mut dyn FnMut() -> f64) -> Output {
        let Some(a) = self.active.clone() else {
            return Output::default();
        };
        let mut out = Output::default();
        match a.phase {
            Phase::Notice => {
                if now >= a.phase_until {
                    out = self.enter_action(now, rng);
                }
            }
            Phase::Acting => {
                if now >= a.phase_until {
                    out = self.enter_end(now, gauges, None, rng);
                } else if matches!(a.line_until, Some(t) if now >= t) && self.bubble.is_some() {
                    // 行動のセリフは最初の数秒だけ。動きはそのまま続ける
                    self.bubble = None;
                    if let Some(act) = self.active.as_mut() {
                        act.line_until = None;
                    }
                    out.bubble_changed = true;
                }
            }
            Phase::Asking => {
                if now >= a.phase_until {
                    // 答えが無かった：すねずに静かに終わる。少しは満たされる
                    gauges.add(a.side, LATER_BONUS);
                    out = self.finish(now);
                }
            }
            Phase::Breathing => {
                let step = ((now - a.phase_start) / BREATH_STEP_SEC).floor().max(0.0) as u32;
                if step >= BREATH_STEPS {
                    gauges.set(Side::Seroru, 100.0);
                    out = self.enter_end(now, gauges, None, rng);
                } else {
                    let text = if step.is_multiple_of(2) { "すー……" } else { "はー……" };
                    if self.bubble.as_ref().map(|b| b.text.as_str()) != Some(text) {
                        self.set_bubble(text.into(), a.side.accent(), vec![], true);
                        out.bubble_changed = true;
                    }
                }
            }
            Phase::Reply | Phase::End => {
                if now >= a.phase_until {
                    out = self.finish(now);
                }
            }
        }
        out
    }

    fn set_phase(&mut self, phase: Phase, now: f64, secs: f64) {
        if let Some(a) = self.active.as_mut() {
            a.phase = phase;
            a.phase_start = now;
            a.phase_until = now + secs;
        }
    }

    /// 予告が終わって、行動に入る
    fn enter_action(&mut self, now: f64, rng: &mut dyn FnMut() -> f64) -> Output {
        let Some(a) = self.active.clone() else {
            return Output::default();
        };
        let mut out = Output { bubble_changed: true, ..Output::default() };
        let game_name = a.game.as_ref().map(|g| g.name.clone()).unwrap_or_default();
        match a.kind {
            "game_invite" => {
                let line = pick_line(&a.form_id, "game_invite", a.kind, &a.app, &game_name, rng);
                self.set_phase(Phase::Asking, now, ASK_SEC);
                self.set_bubble(line, a.side.accent(), vec![BTN_PLAY, BTN_DECLINE], false);
            }
            "breathing" => {
                self.set_phase(Phase::Asking, now, ASK_SEC);
                self.set_bubble("いっしょに深呼吸しよ？".into(), a.side.accent(), vec![BTN_BREATHE, BTN_BREATHE_LATER], false);
            }
            "browser_dive" => {
                // ブラウザに飛びこむのは Chrome 拡張の担当。こちらは合図を出してセリフを見せるだけ
                let line = pick_line(&a.form_id, &format!("{}_action", a.side.as_str()), a.kind, &a.app, "", rng);
                self.set_phase(Phase::Acting, now, ACTION_LINE_SEC);
                self.set_bubble(line, a.side.accent(), vec![], false);
                out.browser_dive = true;
            }
            _ => {
                let line = pick_line(&a.form_id, &format!("{}_action", a.side.as_str()), a.kind, &a.app, "", rng);
                let slow = a.kind == "slow_talk";
                self.set_phase(Phase::Acting, now, ACTION_SEC);
                if let Some(act) = self.active.as_mut() {
                    act.line_until = if slow { None } else { Some(now + ACTION_LINE_SEC) };
                }
                self.set_bubble(line, a.side.accent(), vec![], slow);
            }
        }
        out
    }

    /// 満足・落ち着いたセリフを出して終わりへ。ここに来たら「1回」と数える。
    /// line を渡せばそのセリフ（ゲームを受けたとき）、None なら *_satisfied / *_calmed から選ぶ
    fn enter_end(&mut self, now: f64, gauges: &mut Gauges, line: Option<String>, rng: &mut dyn FnMut() -> f64) -> Output {
        let Some(a) = self.active.clone() else {
            return Output::default();
        };
        let line = line.unwrap_or_else(|| {
            let scene = match a.side {
                Side::Doparu => "doparu_satisfied",
                Side::Seroru => "seroru_calmed",
            };
            pick_line(&a.form_id, scene, a.kind, &a.app, "", rng)
        });
        gauges.set(a.side, gauges.get(a.side).max(END_GAUGE));
        self.set_phase(Phase::End, now, END_SEC);
        self.set_bubble(line, a.side.accent(), vec![], false);
        Output { bubble_changed: true, counted: true, ..Output::default() }
    }

    /// 返事を見せて、数えずに終わる段階へ
    fn enter_reply(&mut self, now: f64, text: String, secs: f64) {
        let accent = self.active.as_ref().map(|a| a.side.accent()).unwrap_or("#64748B");
        self.set_phase(Phase::Reply, now, secs);
        self.set_bubble(text, accent, vec![], false);
    }

    /// 片づけて、何もしていない状態に戻る
    fn finish(&mut self, now: f64) -> Output {
        self.active = None;
        self.bubble = None;
        self.last_end = Some(now);
        Output { bubble_changed: true, ..Output::default() }
    }

    /// 吹き出しのボタンが押された。choice は "later" | "play" | "decline" | "breathe"。
    /// 今出ている吹き出しの id と違う（古い吹き出しへの答え）・その吹き出しに無いボタンなら無視する
    pub fn answer(
        &mut self,
        bubble_id: u64,
        choice: &str,
        now: f64,
        gauges: &mut Gauges,
        rng: &mut dyn FnMut() -> f64,
    ) -> Output {
        let ok = matches!(&self.bubble, Some(b) if b.id == bubble_id && b.buttons.iter().any(|(id, _)| *id == choice));
        let Some(a) = self.active.clone() else {
            return Output::default();
        };
        if !ok {
            return Output::default();
        }
        let mut out = match (a.phase, choice) {
            // 予告で「あとでね」→ 中止。少しだけ満たされる
            (Phase::Notice, "later") | (Phase::Asking, "later") => {
                gauges.add(a.side, LATER_BONUS);
                let pool = match a.side {
                    Side::Doparu => LATER_DOPARU,
                    Side::Seroru => LATER_SERORU,
                };
                let text = pool[pick_index(pool.len(), rng)].to_string();
                self.enter_reply(now, text, LATER_REPLY_SEC);
                Output { bubble_changed: true, ..Output::default() }
            }
            (Phase::Asking, "play") => {
                let game = a.game.clone();
                let name = game.as_ref().map(|g| g.name.clone()).unwrap_or_default();
                let line = pick_line(&a.form_id, "game_accepted", a.kind, &a.app, &name, rng);
                gauges.set(Side::Doparu, 100.0);
                let mut o = self.enter_end(now, gauges, Some(line), rng);
                o.launch_game = game;
                o
            }
            (Phase::Asking, "decline") => {
                let name = a.game.as_ref().map(|g| g.name.clone()).unwrap_or_default();
                let line = pick_line(&a.form_id, "game_declined", a.kind, &a.app, &name, rng);
                gauges.add(Side::Doparu, DECLINE_BONUS);
                // 断られたら少しすねて、しばらく誘わない
                self.sulk_until = now + SULK_SEC;
                self.enter_reply(now, line, REPLY_SEC);
                Output { bubble_changed: true, ..Output::default() }
            }
            (Phase::Asking, "breathe") => {
                self.set_phase(Phase::Breathing, now, BREATH_STEP_SEC * BREATH_STEPS as f64);
                self.set_bubble("すー……".into(), a.side.accent(), vec![], true);
                Output { bubble_changed: true, ..Output::default() }
            }
            _ => return Output::default(),
        };
        out.accepted = true;
        out
    }
}

/// どちらの側でちょっかいを出すか。ドパ寄りはドパる、セロ寄りはセロる、
/// まんなかは足りないほう（ゲージが低いほう。同じならドパる）
pub fn side_for(alignment: &str, gauges: &Gauges) -> Side {
    match alignment {
        "dopa" => Side::Doparu,
        "sero" => Side::Seroru,
        _ => {
            if gauges.ochitsuki < gauges.shigeki {
                Side::Seroru
            } else {
                Side::Doparu
            }
        }
    }
}

// ───────── テスト（cargo test で動く。Windows でなくても OK） ─────────
#[cfg(test)]
mod tests {
    use super::*;

    /// いつも同じ値を返す乱数
    fn fixed(v: f64) -> impl FnMut() -> f64 {
        move || v
    }

    fn game() -> GameEntry {
        GameEntry { name: "マイクラ".into(), target: "steam://rungameid/123".into() }
    }

    /// 「始めてよい」条件を全部満たした様子。テストではここから1つずつ変える
    struct Env {
        settings: MischiefSettings,
        now: f64,
        activity: &'static str,
        form_id: &'static str,
        alignment: &'static str,
        adopted: bool,
        enabled: bool,
        pet_visible: bool,
        fullscreen: bool,
        input_idle_sec: f64,
        meeting: bool,
        is_browser: bool,
        app: &'static str,
    }

    impl Env {
        fn new() -> Self {
            Self {
                settings: MischiefSettings::default(),
                now: 1000.0,
                activity: "sero",
                form_id: "dopa",
                alignment: "dopa",
                adopted: true,
                enabled: true,
                pet_visible: true,
                fullscreen: false,
                input_idle_sec: 10.0,
                meeting: false,
                is_browser: false,
                app: "Code.exe",
            }
        }
        fn ctx(&self) -> TickCtx<'_> {
            TickCtx {
                now: self.now,
                dt: 2.0,
                activity: self.activity,
                form_id: self.form_id,
                alignment: self.alignment,
                adopted: self.adopted,
                enabled: self.enabled,
                pet_visible: self.pet_visible,
                fullscreen: self.fullscreen,
                input_idle_sec: self.input_idle_sec,
                meeting: self.meeting,
                is_browser: self.is_browser,
                app_label: self.app,
                settings: &self.settings,
            }
        }
    }

    /// 発動の判定が来るところまで時間を進めて、1回 tick する（乱数 0 なら必ず発動側に倒れる）
    fn roll(e: &mut Env, eng: &mut MischiefEngine, g: &mut Gauges, r: f64) -> Output {
        // next_roll_at を決めるための1回目
        if eng.next_roll_at.is_none() {
            eng.tick(&e.ctx(), g, &mut fixed(r));
        }
        e.now = eng.next_roll_at.unwrap();
        eng.tick(&e.ctx(), g, &mut fixed(r))
    }

    /// 進行中の1回を、時間を進めながら終わるまで回す。途中の Output を全部返す
    fn run_to_end(e: &mut Env, eng: &mut MischiefEngine, g: &mut Gauges) -> Vec<Output> {
        let mut outs = Vec::new();
        for _ in 0..200 {
            if !eng.is_active() {
                break;
            }
            e.now += 2.0;
            outs.push(eng.tick(&e.ctx(), g, &mut fixed(0.0)));
        }
        outs
    }

    fn empty_gauges() -> Gauges {
        Gauges { shigeki: 0.0, ochitsuki: 0.0 }
    }

    // ── ゲージ ──

    #[test]
    fn 作業を45分続けると刺激が空になる() {
        let mut g = Gauges::default();
        for _ in 0..(2700 / 2) {
            g.update("sero", 2.0, 1.0);
        }
        assert!(g.shigeki.abs() < 1e-6, "shigeki={}", g.shigeki);
        assert_eq!(g.ochitsuki, 100.0, "作業中は落ち着きは満タンのまま");
    }

    #[test]
    fn 動画を10分見ると刺激が満タンになり落ち着きは減る() {
        let mut g = Gauges { shigeki: 0.0, ochitsuki: 100.0 };
        g.update("dopa", 600.0, 1.0);
        assert_eq!(g.shigeki, 100.0);
        assert!((g.ochitsuki - (100.0 - 600.0 * 100.0 / 2700.0)).abs() < 1e-9);
    }

    #[test]
    fn どちらでもない画面は90分でゆっくり減る() {
        let mut g = Gauges::default();
        g.update("neutral", 2700.0, 1.0);
        assert!((g.shigeki - 50.0).abs() < 1e-9);
        assert!((g.ochitsuki - 50.0).abs() < 1e-9);
    }

    #[test]
    fn 離席中は刺激はそのままで落ち着きは30分で満タン() {
        let mut g = Gauges { shigeki: 40.0, ochitsuki: 0.0 };
        g.update("idle", 900.0, 1.0);
        assert_eq!(g.shigeki, 40.0);
        assert!((g.ochitsuki - 50.0).abs() < 1e-9);
    }

    #[test]
    fn 頻度の倍率は減る速さにだけ掛かる() {
        let mut calm = Gauges::default();
        let mut wild = Gauges::default();
        calm.update("sero", 100.0, 0.6);
        wild.update("sero", 100.0, 1.6);
        assert!((100.0 - calm.shigeki - 100.0 * 100.0 / 2700.0 * 0.6).abs() < 1e-9);
        assert!((100.0 - wild.shigeki - 100.0 * 100.0 / 2700.0 * 1.6).abs() < 1e-9);
        // 満たされる速さは同じ
        let mut a = Gauges { shigeki: 0.0, ochitsuki: 0.0 };
        a.update("dopa", 60.0, 0.6);
        let mut b = Gauges { shigeki: 0.0, ochitsuki: 0.0 };
        b.update("dopa", 60.0, 1.6);
        assert_eq!(a.shigeki, b.shigeki);
        let s = MischiefSettings { frequency: "calm".into(), ..Default::default() };
        assert_eq!(s.freq_mult(), 0.6);
        let s = MischiefSettings { frequency: "wild".into(), ..Default::default() };
        assert_eq!(s.freq_mult(), 1.6);
        assert_eq!(MischiefSettings::default().freq_mult(), 1.0);
    }

    #[test]
    fn ゲージは0から100の間にとどまる() {
        let mut g = Gauges { shigeki: 1.0, ochitsuki: 99.0 };
        g.update("sero", 100000.0, 1.6);
        assert_eq!(g.shigeki, 0.0);
        assert_eq!(g.ochitsuki, 100.0);
        g.update("dopa", 100000.0, 1.6);
        assert_eq!(g.shigeki, 100.0);
        assert_eq!(g.ochitsuki, 0.0);
        g.add(Side::Seroru, -50.0);
        assert_eq!(g.ochitsuki, 0.0);
        g.add(Side::Doparu, 50.0);
        assert_eq!(g.shigeki, 100.0);
    }

    // ── 発動の条件 ──

    /// env を変えたうえで、ゲージ0・乱数0（必ず当たる）でも始まらないことを確かめる
    fn assert_no_start(change: impl Fn(&mut Env), why: &str) {
        let mut e = Env::new();
        change(&mut e);
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(!eng.is_active(), "{why} なのに始まった");
    }

    #[test]
    fn 条件がそろえば始まる() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        let out = roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(eng.is_active());
        assert!(out.bubble_changed);
        assert!(eng.bubble().is_some());
    }

    #[test]
    fn じゃましてはいけないときは始まらない() {
        assert_no_start(|e| e.adopted = false, "まだ飼っていない");
        assert_no_start(|e| e.enabled = false, "オフ");
        assert_no_start(|e| e.pet_visible = false, "ペットが出ていない");
        assert_no_start(|e| e.fullscreen = true, "全画面");
        assert_no_start(|e| e.input_idle_sec = 1.0, "操作中（3秒以内）");
        assert_no_start(|e| e.meeting = true, "会議中");
    }

    #[test]
    fn ゲージが50以上なら始まらない() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 50.0, ochitsuki: 0.0 };
        // 作業中なので刺激が少し減らないよう、activity は idle にする（刺激は動かない）
        e.activity = "idle";
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(!eng.is_active());
        // 49 なら（乱数しだいで）始まる
        g.shigeki = 49.0;
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(eng.is_active());
    }

    #[test]
    fn 確率はゲージが低いほど高い() {
        // g=25 → p=0.125。乱数 0.12 なら当たり、0.13 なら外れ
        let run = |r: f64| {
            let mut e = Env::new();
            e.activity = "idle";
            let mut eng = MischiefEngine::new();
            let mut g = Gauges { shigeki: 25.0, ochitsuki: 100.0 };
            roll(&mut e, &mut eng, &mut g, r);
            eng.is_active()
        };
        assert!(run(0.12));
        assert!(!run(0.13));
    }

    #[test]
    fn 判定は60秒に1回() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0)); // ここで次の判定時刻が決まる
        e.now += 58.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(!eng.is_active(), "60秒たつ前に始まった");
        e.now += 2.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(eng.is_active());
    }

    #[test]
    fn クールダウン中は始まらない_頻度ごと() {
        for (freq, cd) in [("calm", 3600.0), ("normal", 1800.0), ("wild", 1200.0)] {
            let mut e = Env::new();
            e.settings.frequency = freq.into();
            e.activity = "idle";
            let mut eng = MischiefEngine::new();
            let mut g = empty_gauges();
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(eng.is_active());
            run_to_end(&mut e, &mut eng, &mut g);
            let ended = e.now;
            g = empty_gauges();
            // クールダウンの少し前
            eng.next_roll_at = Some(ended + cd - 10.0);
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(!eng.is_active(), "{freq}: クールダウン中に始まった");
            // ちょうど過ぎたら始まる（1時間の上限にもかからないよう、十分あとにする）
            eng.next_roll_at = Some(ended + cd.max(3600.0) + 1.0);
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(eng.is_active(), "{freq}: クールダウン後に始まらない");
        }
    }

    #[test]
    fn 一時間の回数上限_頻度ごと() {
        for (freq, max) in [("calm", 1usize), ("normal", 2), ("wild", 3)] {
            let mut e = Env::new();
            e.settings.frequency = freq.into();
            e.activity = "idle";
            let mut eng = MischiefEngine::new();
            let mut g = empty_gauges();
            // クールダウンは無視して、記録だけ入れて上限を確かめる
            eng.history = vec![e.now - 100.0; max];
            eng.last_end = None;
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(!eng.is_active(), "{freq}: 上限 {max} 回を超えた");
            // 1時間たてば記録は消える
            eng.history = vec![e.now - 3700.0; max];
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(eng.is_active(), "{freq}: 1時間たっても始まらない");
        }
    }

    // ── 種類の選び方 ──

    fn cands(e: &Env, eng: &MischiefEngine, g: &Gauges, side: Side) -> Vec<&'static str> {
        eng.candidates(side, &e.ctx(), g)
    }

    #[test]
    fn 強めはゲージが15未満のときだけ() {
        let mut e = Env::new();
        e.is_browser = true;
        e.settings.kinds.insert("browser_dive".into(), true);
        e.settings.kinds.insert("breathing".into(), true);
        let eng = MischiefEngine::new();
        let g = Gauges { shigeki: 20.0, ochitsuki: 20.0 };
        assert!(!cands(&e, &eng, &g, Side::Doparu).contains(&"browser_dive"));
        assert!(!cands(&e, &eng, &g, Side::Seroru).contains(&"breathing"));
        let g = Gauges { shigeki: 14.0, ochitsuki: 14.0 };
        assert!(cands(&e, &eng, &g, Side::Doparu).contains(&"browser_dive"));
        assert!(cands(&e, &eng, &g, Side::Seroru).contains(&"breathing"));
    }

    #[test]
    fn 強めは既定でオフ_軽いのは既定でオン() {
        let e = Env::new();
        let eng = MischiefEngine::new();
        let g = empty_gauges();
        let d = cands(&e, &eng, &g, Side::Doparu);
        assert!(d.contains(&"bounce") && d.contains(&"edge_flail"));
        assert!(!d.contains(&"browser_dive"));
        let s = cands(&e, &eng, &g, Side::Seroru);
        assert_eq!(s, vec!["lie_down", "slow_talk"]);
    }

    #[test]
    fn 設定でオフにした種類は選ばれない() {
        let mut e = Env::new();
        e.settings.kinds.insert("bounce".into(), false);
        let eng = MischiefEngine::new();
        assert!(!cands(&e, &eng, &empty_gauges(), Side::Doparu).contains(&"bounce"));
    }

    #[test]
    fn ゲーム未登録やすね中はゲームに誘わない() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let g = empty_gauges();
        assert!(!cands(&e, &eng, &g, Side::Doparu).contains(&"game_invite"), "未登録なのに誘う");
        e.settings.game = Some(game());
        assert!(cands(&e, &eng, &g, Side::Doparu).contains(&"game_invite"));
        eng.sulk_until = e.now + 10.0;
        assert!(!cands(&e, &eng, &g, Side::Doparu).contains(&"game_invite"), "すね中なのに誘う");
    }

    #[test]
    fn ブラウザに飛びこむのは前がブラウザのときだけ() {
        let mut e = Env::new();
        e.settings.kinds.insert("browser_dive".into(), true);
        let eng = MischiefEngine::new();
        let g = empty_gauges();
        assert!(!cands(&e, &eng, &g, Side::Doparu).contains(&"browser_dive"));
        e.is_browser = true;
        assert!(cands(&e, &eng, &g, Side::Doparu).contains(&"browser_dive"));
    }

    #[test]
    fn 候補が無ければ何もしない() {
        let mut e = Env::new();
        for k in KINDS {
            e.settings.kinds.insert(k.id.into(), false);
        }
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(!eng.is_active());
    }

    #[test]
    fn 側の決まり方() {
        let g = Gauges { shigeki: 30.0, ochitsuki: 10.0 };
        assert_eq!(side_for("dopa", &g), Side::Doparu);
        assert_eq!(side_for("sero", &g), Side::Seroru);
        // まんなかは低いゲージの側
        assert_eq!(side_for("neutral", &g), Side::Seroru);
        let g = Gauges { shigeki: 10.0, ochitsuki: 30.0 };
        assert_eq!(side_for("neutral", &g), Side::Doparu);
    }

    #[test]
    fn まんなかの見た目は低いゲージの側でちょっかいを出す() {
        let mut e = Env::new();
        e.form_id = "neutral";
        e.alignment = "neutral";
        e.activity = "idle";
        let mut eng = MischiefEngine::new();
        // 落ち着きのほうが低い → セロる
        let mut g = Gauges { shigeki: 40.0, ochitsuki: 0.0 };
        // idle だと落ち着きが少し増えるが、まだ刺激より低い
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert_eq!(eng.active.as_ref().unwrap().side, Side::Seroru);
        assert_eq!(eng.bubble().unwrap().accent, "#10B981");
    }

    // ── 1回の流れ ──

    #[test]
    fn 予告から行動そして終わりまでの流れと時間() {
        let mut e = Env::new();
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "bounce")).collect();
        e.activity = "idle";
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        let start = e.now;
        // 予告：「あとでね」ボタンつき、動きはまだない
        let b = eng.bubble().unwrap().clone();
        assert_eq!(b.buttons, vec![("later", "あとでね")]);
        assert_eq!(b.accent, "#EC4899");
        assert_eq!(eng.act(), None);
        assert_eq!(eng.active_json()["phase"], "notice");
        // 5秒たつ前はまだ予告
        e.now = start + 4.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert_eq!(eng.active_json()["phase"], "notice");
        // 5秒で行動へ。セリフはボタンなし
        e.now = start + 5.0;
        let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(out.bubble_changed);
        assert_eq!(eng.act(), Some("bounce"));
        assert_eq!(eng.active_json()["phase"], "action");
        assert!(eng.bubble().unwrap().buttons.is_empty());
        // セリフは6秒で消えるが、動きは続く
        e.now = start + 5.0 + 6.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(eng.bubble().is_none());
        assert_eq!(eng.act(), Some("bounce"));
        // 25秒で終わりのセリフ。ゲージは80まで戻り、1回と数える
        e.now = start + 5.0 + 25.0;
        let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(out.counted);
        assert_eq!(eng.act(), None);
        assert_eq!(eng.active_json()["phase"], "end");
        assert!(g.shigeki >= 80.0);
        assert!(eng.bubble().is_some());
        // 4秒で片づく
        e.now += 4.0;
        let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(!out.counted);
        assert!(!eng.is_active());
        assert!(eng.bubble().is_none());
        assert_eq!(eng.last_end, Some(e.now));
    }

    #[test]
    fn slow_talkは最後までのろのろ話す() {
        let mut e = Env::new();
        e.form_id = "sero";
        e.alignment = "sero";
        e.activity = "idle";
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "slow_talk")).collect();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        e.now += 6.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert_eq!(eng.act(), Some("slow_talk"));
        assert!(eng.bubble().unwrap().slow);
        e.now += 20.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(eng.bubble().unwrap().slow, "途中で消えた");
    }

    #[test]
    fn 予告であとでねを押すと中止して数えない() {
        let mut e = Env::new();
        e.activity = "idle";
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 10.0, ochitsuki: 100.0 };
        roll(&mut e, &mut eng, &mut g, 0.0);
        let id = eng.bubble().unwrap().id;
        let out = eng.answer(id, "later", e.now, &mut g, &mut fixed(0.0));
        assert!(out.accepted);
        assert!(!out.counted);
        assert_eq!(g.shigeki, 30.0, "あとでね で +20");
        assert!(LATER_DOPARU.contains(&eng.bubble().unwrap().text.as_str()));
        assert_eq!(eng.act(), None);
        // 3秒で片づき、行動には入らない。数えない
        let outs = run_to_end(&mut e, &mut eng, &mut g);
        assert!(outs.iter().all(|o| !o.counted));
        assert!(!eng.is_active());
        assert!(eng.last_end.is_some(), "クールダウンは入る");
    }

    /// ゲームのお誘いまで進める
    fn start_game_invite(e: &mut Env, eng: &mut MischiefEngine, g: &mut Gauges) {
        e.settings.game = Some(game());
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "game_invite")).collect();
        e.activity = "idle";
        roll(e, eng, g, 0.0);
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), g, &mut fixed(0.0));
        assert_eq!(eng.bubble().unwrap().buttons, vec![("play", "あそぶ"), ("decline", "あとで")]);
        assert!(eng.bubble().unwrap().text.contains("マイクラ") || !eng.bubble().unwrap().text.contains("{game}"));
    }

    #[test]
    fn ゲームのあそぶを押すとゲームを開いて数える() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        start_game_invite(&mut e, &mut eng, &mut g);
        let id = eng.bubble().unwrap().id;
        let out = eng.answer(id, "play", e.now, &mut g, &mut fixed(0.0));
        assert!(out.accepted && out.counted);
        assert_eq!(out.launch_game, Some(game()));
        assert_eq!(g.shigeki, 100.0);
        // 同じボタンを2回押しても2回は開かない（吹き出しが変わっているので）
        let out2 = eng.answer(id, "play", e.now, &mut g, &mut fixed(0.0));
        assert!(!out2.accepted && out2.launch_game.is_none());
        run_to_end(&mut e, &mut eng, &mut g);
        assert!(!eng.is_active());
    }

    #[test]
    fn ゲームのあとでを押すとすねてしばらく誘わない() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        start_game_invite(&mut e, &mut eng, &mut g);
        let id = eng.bubble().unwrap().id;
        let out = eng.answer(id, "decline", e.now, &mut g, &mut fixed(0.0));
        assert!(out.accepted && !out.counted);
        assert!(out.launch_game.is_none());
        assert_eq!(g.shigeki, 30.0);
        assert_eq!(eng.sulk_until, e.now + SULK_SEC);
        let outs = run_to_end(&mut e, &mut eng, &mut g);
        assert!(outs.iter().all(|o| !o.counted));
        assert!(!cands(&e, &eng, &empty_gauges(), Side::Doparu).contains(&"game_invite"));
    }

    #[test]
    fn ゲームに答えが無ければ静かに終わる() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        start_game_invite(&mut e, &mut eng, &mut g);
        let asked = e.now;
        e.now = asked + ASK_SEC - 1.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(eng.is_active());
        e.now = asked + ASK_SEC;
        let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(!out.counted);
        assert!(!eng.is_active());
        assert!(eng.bubble().is_none());
        assert_eq!(eng.sulk_until, 0.0, "答えなしではすねない");
        assert!((g.shigeki - 20.0).abs() < 1e-9);
    }

    #[test]
    fn 深呼吸のするを押すとすーはーを2回して落ち着く() {
        let mut e = Env::new();
        e.form_id = "sero_max";
        e.alignment = "sero";
        e.activity = "idle";
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "breathing")).collect();
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 100.0, ochitsuki: 0.0 };
        // idle だと落ち着きが 2 秒ぶん増えるので、強め（15未満）のままか確かめつつ進める
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert!(eng.is_active());
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        let b = eng.bubble().unwrap().clone();
        assert_eq!(b.buttons, vec![("breathe", "する"), ("later", "あとで")]);
        assert_eq!(eng.act(), Some("slow_talk"), "お誘い中はその場で座る");
        let t0 = e.now;
        let out = eng.answer(b.id, "breathe", t0, &mut g, &mut fixed(0.0));
        assert!(out.accepted);
        assert_eq!(eng.bubble().unwrap().text, "すー……");
        assert_eq!(eng.act(), Some("breathing"));
        let mut texts = vec!["すー……".to_string()];
        let mut counted = false;
        let mut t = t0;
        while eng.is_active() && t < t0 + 60.0 {
            t += 2.0;
            e.now = t;
            let o = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
            counted |= o.counted;
            if let Some(b) = eng.bubble() {
                if texts.last() != Some(&b.text) {
                    texts.push(b.text.clone());
                }
            }
        }
        assert_eq!(&texts[..4], &["すー……", "はー……", "すー……", "はー……"]);
        assert!(counted);
        assert_eq!(g.ochitsuki, 100.0);
    }

    #[test]
    fn 深呼吸のあとでは数えない() {
        let mut e = Env::new();
        e.form_id = "sero_max";
        e.alignment = "sero";
        e.activity = "idle";
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "breathing")).collect();
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 100.0, ochitsuki: 0.0 };
        roll(&mut e, &mut eng, &mut g, 0.0);
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        let id = eng.bubble().unwrap().id;
        let out = eng.answer(id, "later", e.now, &mut g, &mut fixed(0.0));
        assert!(out.accepted && !out.counted);
        assert!(LATER_SERORU.contains(&eng.bubble().unwrap().text.as_str()));
        let outs = run_to_end(&mut e, &mut eng, &mut g);
        assert!(outs.iter().all(|o| !o.counted));
    }

    #[test]
    fn 古い吹き出しや無いボタンへの答えは無視する() {
        let mut e = Env::new();
        e.activity = "idle";
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        let id = eng.bubble().unwrap().id;
        // 予告に「あそぶ」は無い
        assert!(!eng.answer(id, "play", e.now, &mut g, &mut fixed(0.0)).accepted);
        // 古い id
        assert!(!eng.answer(id - 1, "later", e.now, &mut g, &mut fixed(0.0)).accepted);
        assert!(!eng.answer(id + 5, "later", e.now, &mut g, &mut fixed(0.0)).accepted);
        assert_eq!(eng.active_json()["phase"], "notice");
        // 行動に入ったあとで、予告の id に答えても無視
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(!eng.answer(id, "later", e.now, &mut g, &mut fixed(0.0)).accepted);
        assert_eq!(eng.active_json()["phase"], "action");
        // 何もしていないときの答えも無視
        let mut idle = MischiefEngine::new();
        assert!(!idle.answer(1, "later", 0.0, &mut g, &mut fixed(0.0)).accepted);
    }

    #[test]
    fn 途中で全画面やオフになったら静かにやめる() {
        for change in [
            (|e: &mut Env| e.fullscreen = true) as fn(&mut Env),
            |e: &mut Env| e.enabled = false,
            |e: &mut Env| e.meeting = true,
            |e: &mut Env| e.pet_visible = false,
        ] {
            let mut e = Env::new();
            e.activity = "idle";
            let mut eng = MischiefEngine::new();
            let mut g = empty_gauges();
            roll(&mut e, &mut eng, &mut g, 0.0);
            assert!(eng.is_active());
            change(&mut e);
            e.now += 2.0;
            let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
            assert!(!eng.is_active());
            assert!(eng.bubble().is_none());
            assert!(out.bubble_changed && !out.counted);
        }
    }

    #[test]
    fn ブラウザに飛びこむ合図を出す() {
        let mut e = Env::new();
        e.is_browser = true;
        e.activity = "idle";
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "browser_dive")).collect();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        e.now += NOTICE_SEC;
        let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(out.browser_dive);
        assert!(eng.bubble().unwrap().text.contains("ブラウザ"), "{}", eng.bubble().unwrap().text);
        let outs = run_to_end(&mut e, &mut eng, &mut g);
        assert!(outs.iter().any(|o| o.counted));
        assert!(outs.iter().all(|o| !o.browser_dive), "合図は1回だけ");
    }

    #[test]
    fn デバッグの今すぐは条件を無視して始まる() {
        let mut e = Env::new();
        e.fullscreen = false;
        e.input_idle_sec = 0.0;
        let mut eng = MischiefEngine::new();
        let r = eng.force_start("lie_down", &e.ctx(), &mut fixed(0.0));
        assert!(r.is_ok());
        assert!(eng.is_active());
        assert_eq!(eng.active.as_ref().unwrap().side, Side::Seroru);
        let mut eng = MischiefEngine::new();
        e.adopted = false;
        assert!(eng.force_start("bounce", &e.ctx(), &mut fixed(0.0)).is_err());
        e.adopted = true;
        assert!(eng.force_start("nope", &e.ctx(), &mut fixed(0.0)).is_err());
        // ゲーム未登録なら案内だけ
        let mut eng = MischiefEngine::new();
        eng.force_start("game_invite", &e.ctx(), &mut fixed(0.0)).unwrap();
        assert_eq!(eng.bubble().unwrap().text, "ゲームを設定で登録してね");
        let mut g = empty_gauges();
        let outs = run_to_end(&mut e, &mut eng, &mut g);
        assert!(outs.iter().all(|o| !o.counted));
    }

    #[test]
    fn ゲージを空にする() {
        let mut g = Gauges::default();
        g.drain();
        assert_eq!(g, Gauges { shigeki: 0.0, ochitsuki: 0.0 });
    }

    // ── ゲームの登録 ──

    #[test]
    fn ゲームの登録_okの例() {
        let ok = [
            ("マイクラ", "steam://rungameid/12345"),
            ("  Fortnite ", " com.epicgames.launcher://apps/Fortnite?action=launch "),
            ("ブラウザゲーム", "https://example.com/game"),
            ("原神", "C:\\Program Files\\Genshin Impact\\launcher.exe"),
            ("ショートカット", "D:\\Games\\Game.LNK"),
            ("url", "c:\\Users\\me\\Desktop\\game.url"),
        ];
        for (n, t) in ok {
            let g = validate_game(n, t).unwrap_or_else(|e| panic!("{t}: {e}"));
            assert_eq!(g.name, n.trim());
            assert_eq!(g.target, t.trim());
        }
    }

    #[test]
    fn ゲームの登録_ngの例() {
        let ng = [
            ("ゲーム", "game.exe"),                       // 相対パス
            ("ゲーム", "Games\\game.exe"),                // 相対パス
            ("ゲーム", "C:\\Games\\run.bat"),             // .bat はだめ
            ("ゲーム", "C:\\Games\\a\" & calc.exe"),      // " 入り
            ("ゲーム", "C:\\Games\\a\ngame.exe"),         // 制御文字
            ("ゲーム", "http://example.com/game"),        // http はだめ
            ("ゲーム", ""),                               // 空
            ("ゲーム", "   "),                            // 空白だけ
            ("ゲーム", "steam://"),                       // 続きが無い
            ("", "steam://rungameid/1"),                  // 名前が空
            ("あいうえおかきくけこさしすせそたちつてとな", "steam://rungameid/1"), // 21文字
            ("名前\tタブ", "steam://rungameid/1"),         // 名前に制御文字
        ];
        for (n, t) in ng {
            assert!(validate_game(n, t).is_err(), "{n:?} {t:?} が通ってしまった");
        }
        let long = format!("C:\\{}.exe", "a".repeat(300));
        assert!(validate_game("長い", &long).is_err());
        // 20文字ちょうどは OK
        assert!(validate_game("あいうえおかきくけこさしすせそたちつてと", "steam://rungameid/1").is_ok());
    }

    #[test]
    fn 設定の入力を読む() {
        let cur = MischiefSettings::default();
        let v = json!({
            "enabled": false,
            "frequency": "wild",
            "kinds": {"bounce": false, "unknown_kind": true, "breathing": true},
            "game": {"name": " マイクラ ", "target": "steam://rungameid/1"}
        });
        let (en, s) = parse_settings_input(&v, &cur).unwrap();
        assert!(!en);
        assert_eq!(s.frequency, "wild");
        assert_eq!(s.kinds.get("bounce"), Some(&false));
        assert_eq!(s.kinds.get("breathing"), Some(&true));
        assert!(!s.kinds.contains_key("unknown_kind"));
        assert_eq!(s.game.as_ref().unwrap().name, "マイクラ");
        // 頻度が変ならエラー
        let bad = json!({"enabled": true, "frequency": "turbo", "game": null});
        assert!(parse_settings_input(&bad, &cur).is_err());
        // ゲームが空なら登録解除
        let v = json!({"enabled": true, "frequency": "calm", "game": {"name": "", "target": ""}});
        let (_, s2) = parse_settings_input(&v, &s).unwrap();
        assert!(s2.game.is_none());
        assert_eq!(s2.kinds, s.kinds, "kinds が無ければそのまま");
        // "game" を書かなければ今のゲームのまま。null なら登録解除
        let v = json!({"enabled": true, "frequency": "calm"});
        let (_, s3) = parse_settings_input(&v, &s).unwrap();
        assert_eq!(s3.game.as_ref().unwrap().name, "マイクラ");
        let v = json!({"enabled": true, "frequency": "calm", "game": null});
        assert!(parse_settings_input(&v, &s).unwrap().1.game.is_none());
        // ゲームが変ならエラー
        let v = json!({"enabled": true, "frequency": "calm", "game": {"name": "a", "target": "C:\\x.bat"}});
        assert!(parse_settings_input(&v, &s).is_err());
        // status の kinds は全種類そろう
        let k = s.kinds_json();
        assert_eq!(k.as_object().unwrap().len(), KINDS.len());
        assert_eq!(k["edge_flail"], true);
    }

    #[test]
    fn 会議アプリを見分ける() {
        assert!(is_meeting_app("Zoom.exe", ""));
        assert!(is_meeting_app("ms-teams.exe", "チャット | Microsoft Teams"));
        assert!(is_meeting_app("chrome.exe", "Meet - abc-defg-hij - Google Chrome"));
        assert!(is_meeting_app("msedge.exe", "Google Meet"));
        assert!(is_meeting_app("chrome.exe", "Zoom ミーティング"));
        assert!(is_meeting_app("chrome.exe", "定例会議 | Microsoft Teams"));
        assert!(is_meeting_app("chrome.exe", "Weekly Meeting | Microsoft Teams - Google Chrome"));
        assert!(!is_meeting_app("chrome.exe", "チャット | Microsoft Teams"));
        assert!(!is_meeting_app("slack.exe", "Slack - general"));
        assert!(!is_meeting_app("Code.exe", "main.rs - Visual Studio Code"));
        assert!(!is_meeting_app("", ""));
    }

    // ── セリフ ──

    #[test]
    fn アプリ名の置きかえ() {
        // 乱数で {app} 入りのセリフを選ばせる：全候補を回して、置きかえ忘れが無いか見る
        for i in 0..20 {
            let r = i as f64 / 20.0;
            let line = pick_line("dopa", "doparu_notice", "bounce", "Code", "", &mut fixed(r));
            assert!(!line.contains("{app}"), "{line}");
        }
        // {app} 入りのセリフが少なくとも1本は選ばれ、"Code" に置きかわっていること。
        // JSON の特定のセリフと完全一致で比べると、セリフを直しただけでテストが壊れるので、形だけ見る
        let with_app = (0..20)
            .map(|i| pick_line("dopa", "doparu_notice", "bounce", "Code", "", &mut fixed(i as f64 / 20.0)))
            .filter(|l| l.contains("Code"))
            .count();
        assert!(with_app > 0, "{{app}} 入りのセリフが一度も選ばれなかった");
        assert_eq!(display_app("Code.exe"), "Code");
        assert_eq!(display_app("youtube"), "youtube");
    }

    #[test]
    fn アプリ名が空なら_app_入りのセリフは選ばない() {
        for i in 0..50 {
            let r = i as f64 / 50.0;
            let line = pick_line("dopa", "doparu_notice", "bounce", "", "", &mut fixed(r));
            assert!(!line.contains("{app}") && !line.contains("それ"), "{line}");
        }
    }

    #[test]
    fn 全部が置きかえ記号入りなら言いかえる() {
        // データにはそういう場面が無いので、予備セリフ（{game} 入りの1本だけ）で仕組みを確かめる
        let line = pick_line("egg", "game_invite", "game_invite", "", "", &mut fixed(0.0));
        assert_eq!(line, "ねぇ、ゲームしよ？");
    }

    #[test]
    fn ゲーム名の置きかえ() {
        for i in 0..20 {
            let r = i as f64 / 20.0;
            let line = pick_line("dopa_max", "game_invite", "game_invite", "", "マイクラ", &mut fixed(r));
            assert!(!line.contains("{game}"), "{line}");
        }
        let line = pick_line("dopa_max", "game_invite", "game_invite", "", "マイクラ", &mut fixed(0.0));
        assert_eq!(line, "汝よ、マイクラで共に戦わぬか？");
    }

    #[test]
    fn セリフのjsonが読めて全部の見た目に必要な場面がある() {
        let l = lines();
        assert!(!l.is_empty(), "pet_lines.json が読めない");
        let doparu = ["doparu_notice", "doparu_action", "doparu_satisfied", "game_invite", "game_declined", "game_accepted"];
        let seroru = ["seroru_notice", "seroru_action", "seroru_calmed"];
        // look.rs の LOOKS と同じ並び（このファイルは crate:: を使えないので書き写す）
        let forms = [("dopa_max", "dopa"), ("dopa", "dopa"), ("neutral", "neutral"), ("sero", "sero"), ("sero_max", "sero")];
        let common = ["launch", "working", "playing", "away", "explore_dopa_go", "explore_sero_go", "explore_back", "dressup"];
        for (fid, align) in forms {
            let m = l.get(fid).unwrap_or_else(|| panic!("{fid} が無い"));
            for s in common {
                assert!(m.get(s).is_some_and(|v| !v.is_empty()), "{fid} に {s} が無い");
            }
            // 見た目が変わったときのセリフ：端の見た目には、そこへ向かう側のセリフだけあればよい
            if fid != "sero_max" {
                assert!(m.get("look_to_dopa").is_some_and(|v| !v.is_empty()), "{fid} に look_to_dopa が無い");
            }
            if fid != "dopa_max" {
                assert!(m.get("look_to_sero").is_some_and(|v| !v.is_empty()), "{fid} に look_to_sero が無い");
            }
            if fid.ends_with("_max") {
                assert!(m.get("explore_rare").is_some_and(|v| !v.is_empty()), "{fid} に explore_rare が無い");
            }
            if align != "sero" {
                for s in doparu {
                    assert!(m.get(s).is_some_and(|v| !v.is_empty()), "{fid} に {s} が無い");
                }
            }
            if align != "dopa" {
                for s in seroru {
                    assert!(m.get(s).is_some_and(|v| !v.is_empty()), "{fid} に {s} が無い");
                }
            }
            // 置きかえ記号は {app}・{game}・{item} だけ
            for v in m.values().flatten() {
                let rest = v.replace("{app}", "").replace("{game}", "").replace("{item}", "");
                assert!(!rest.contains('{'), "{fid}: 知らない置きかえ記号 {v}");
            }
        }
        // 「あとでね」の返事は40文字以内
        for l in LATER_DOPARU.iter().chain(LATER_SERORU) {
            assert!(l.chars().count() <= 40);
        }
    }

    #[test]
    fn 行動のセリフは動きに合うものを選ぶ() {
        for i in 0..10 {
            let r = i as f64 / 10.0;
            let line = pick_line("dopa", "doparu_action", "bounce", "", "", &mut fixed(r));
            assert!(kind_hints("bounce").iter().any(|h| line.contains(h)), "{line}");
            assert!(!line.contains("ブラウザ"), "{line}");
        }
    }

    #[test]
    fn statusのjsonの形() {
        let eng = MischiefEngine::new();
        let s = MischiefSettings { game: Some(game()), ..Default::default() };
        let v = eng.status_json(&s, true, &Gauges { shigeki: 72.6, ochitsuki: 100.0 }, 5);
        assert_eq!(v["enabled"], true);
        assert_eq!(v["frequency"], "normal");
        assert_eq!(v["shigeki"], 73);
        assert_eq!(v["ochitsuki"], 100);
        assert_eq!(v["active"], Value::Null);
        assert_eq!(v["count"], 5);
        assert_eq!(v["game"]["name"], "マイクラ");
        assert_eq!(v["kinds"]["browser_dive"], false);
        assert_eq!(eng.bubble_json(), Value::Null);
    }

    // ── レビューで足したテスト ──

    /// その種類だけオンにして、予告を出してから行動に入るところまで進める
    fn start_kind(e: &mut Env, eng: &mut MischiefEngine, g: &mut Gauges, kind: &str) {
        e.activity = "idle";
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == kind)).collect();
        roll(e, eng, g, 0.0);
        assert!(eng.is_active(), "{kind} が始まらない");
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), g, &mut fixed(0.0));
    }

    #[test]
    fn actははしでじたばたと寝そべるを返す() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        start_kind(&mut e, &mut eng, &mut g, "edge_flail");
        assert_eq!(eng.act(), Some("edge_flail"));

        let mut e = Env::new();
        e.form_id = "sero";
        e.alignment = "sero";
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        start_kind(&mut e, &mut eng, &mut g, "lie_down");
        assert_eq!(eng.act(), Some("lie_down"));
    }

    #[test]
    fn 深呼吸のお誘いに30秒答えなければ静かに終わる() {
        let mut e = Env::new();
        e.form_id = "sero_max";
        e.alignment = "sero";
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 100.0, ochitsuki: 0.0 };
        start_kind(&mut e, &mut eng, &mut g, "breathing");
        assert_eq!(eng.bubble().unwrap().buttons, vec![("breathe", "する"), ("later", "あとで")]);
        let asked = e.now;
        let before = g.ochitsuki;
        e.now = asked + ASK_SEC - 1.0;
        let o1 = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(eng.is_active(), "30秒たつ前に終わった");
        e.now = asked + ASK_SEC;
        let o2 = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert!(!o1.counted && !o2.counted, "答えなしは数えない");
        assert!(!eng.is_active());
        assert!(eng.bubble().is_none());
        assert_eq!(eng.act(), None);
        // 離席中（idle）で 2 回ぶん増えたぶん＋答えなしの +20
        assert!(g.ochitsuki >= before + LATER_BONUS, "答えなしでも少しは満たされる");
    }

    #[test]
    fn ゲームの予告であとでねを押してもすねない() {
        let mut e = Env::new();
        e.settings.game = Some(game());
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "game_invite")).collect();
        e.activity = "idle";
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        roll(&mut e, &mut eng, &mut g, 0.0);
        assert_eq!(eng.active_json()["phase"], "notice");
        let id = eng.bubble().unwrap().id;
        let out = eng.answer(id, "later", e.now, &mut g, &mut fixed(0.0));
        assert!(out.accepted && !out.counted);
        assert!(out.launch_game.is_none());
        run_to_end(&mut e, &mut eng, &mut g);
        // 断った（「あとで」）のではなく、予告の「あとでね」なので、すねない
        assert_eq!(eng.sulk_until, 0.0);
        assert!(cands(&e, &eng, &empty_gauges(), Side::Doparu).contains(&"game_invite"), "あとでまた誘える");
    }

    #[test]
    fn 途中で飼うのをやめたり探検に出たら止まる() {
        for change in [(|e: &mut Env| e.adopted = false) as fn(&mut Env), |e: &mut Env| e.pet_visible = false] {
            let mut e = Env::new();
            let mut eng = MischiefEngine::new();
            let mut g = empty_gauges();
            start_kind(&mut e, &mut eng, &mut g, "bounce");
            assert_eq!(eng.act(), Some("bounce"));
            change(&mut e);
            e.now += 2.0;
            let out = eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
            assert!(!eng.is_active());
            assert_eq!(eng.act(), None);
            assert!(eng.bubble().is_none());
            assert!(out.bubble_changed && !out.counted);
        }
    }

    #[test]
    fn statusのactiveの形() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        e.settings.kinds = KINDS.iter().map(|k| (k.id.to_string(), k.id == "bounce")).collect();
        e.activity = "idle";
        roll(&mut e, &mut eng, &mut g, 0.0);
        let v = eng.status_json(&e.settings, true, &g, 0);
        assert_eq!(v["active"], json!({"kind": "bounce", "side": "doparu", "phase": "notice"}));
        e.now += NOTICE_SEC;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
        assert_eq!(eng.active_json(), json!({"kind": "bounce", "side": "doparu", "phase": "action"}));
    }

    #[test]
    fn 吹き出しのjsonの形() {
        let mut e = Env::new();
        let mut eng = MischiefEngine::new();
        let mut g = empty_gauges();
        e.activity = "idle";
        roll(&mut e, &mut eng, &mut g, 0.0);
        let v = eng.bubble_json();
        let id = eng.bubble().unwrap().id;
        assert_eq!(v["id"], id);
        assert!(v["text"].as_str().is_some_and(|t| !t.is_empty()));
        assert_eq!(v["accent"], "#EC4899");
        assert_eq!(v["slow"], false);
        // ボタンは [{id, label}] の配列（React 側はこの形で読む）
        assert_eq!(v["buttons"], json!([{"id": "later", "label": "あとでね"}]));
        let obj = v.as_object().unwrap();
        let mut keys: Vec<&str> = obj.keys().map(|k| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, vec!["accent", "buttons", "id", "slow", "text"]);
    }

    #[test]
    fn statusのゲームは名前だけ() {
        let eng = MischiefEngine::new();
        let s = MischiefSettings {
            game: Some(GameEntry { name: "原神".into(), target: "C:\\Users\\taro\\game.exe".into() }),
            ..Default::default()
        };
        let v = eng.status_json(&s, true, &Gauges::default(), 0);
        assert_eq!(v["game"], json!({"name": "原神"}));
        assert!(!v.to_string().contains("taro"), "起動先（ユーザー名入り）が出ている");
    }

    #[test]
    fn ゲームの登録_レビューで足したngとok() {
        let ng = [
            "\\\\srv\\x.exe",                               // UNC（ネットワーク上のファイル）
            "C:/x.exe",                                     // / 区切り
            "file:///C:/x.exe",                             // file://
            "C:\\Games\\game.exe:hidden.exe",               // 代替データストリーム
            "C:\\Games\\a,b.exe",                           // カンマ
            "steam://rungameid/1,2",                        // カンマ（アドレスでも）
            "C:\\Games\\\u{202E}exe.txt",                   // 向き制御文字（RLO）
            "C:\\Games\\a\u{2066}b.exe",                    // 向き制御文字（LRI）
            "https://example.com/\u{202A}x",                // 向き制御文字（LRE）
        ];
        for t in ng {
            assert!(validate_game("ゲーム", t).is_err(), "{t:?} が通ってしまった");
        }
        // 名前に向き制御文字もだめ
        assert!(validate_game("ゲ\u{202E}ム", "steam://rungameid/1").is_err());
        assert!(validate_game("ゲーム\u{2069}", "steam://rungameid/1").is_err());
        // 大文字の STEAM:// は OK（スキームは大文字小文字を区別しない）
        let g = validate_game("ゲーム", "STEAM://rungameid/570").unwrap();
        assert_eq!(g.target, "STEAM://rungameid/570");
        // https のポート番号の : は OK（: を弾くのはファイルの場所だけ）
        assert!(validate_game("ゲーム", "https://example.com:8443/play").is_ok());
    }

    #[test]
    fn 会議アプリを見分ける_レビューで足した例() {
        assert!(is_meeting_app("chrome.exe", "Zoom Meeting"));
        assert!(is_meeting_app("Zoom.exe", "Zoom Meeting"));
        assert!(is_meeting_app("webex.exe", ""));
        assert!(is_meeting_app("CiscoWebexStart.exe", ""));
        assert!(is_meeting_app("msedge.exe", "Cisco Webex - Microsoft Edge"));
    }

    #[test]
    fn 飼っていないときや全体オフのときはゲージが減らない() {
        for change in [
            (|e: &mut Env| e.enabled = false) as fn(&mut Env),
            |e: &mut Env| e.adopted = false,
        ] {
            let mut e = Env::new();
            change(&mut e);
            let mut eng = MischiefEngine::new();
            // 作業中（sero）：ふだんなら刺激が減り、落ち着きが増える
            e.activity = "sero";
            let mut g = Gauges { shigeki: 60.0, ochitsuki: 40.0 };
            for _ in 0..100 {
                e.now += 2.0;
                eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
            }
            assert_eq!(g.shigeki, 60.0, "減らない");
            assert!(g.ochitsuki > 40.0, "増えるほうは動く");
            // 動画（dopa）：落ち着きは減らず、刺激は増える
            e.activity = "dopa";
            let before = g.ochitsuki;
            for _ in 0..10 {
                e.now += 2.0;
                eng.tick(&e.ctx(), &mut g, &mut fixed(0.0));
            }
            assert_eq!(g.ochitsuki, before, "減らない");
            assert!(g.shigeki > 60.0, "増えるほうは動く");
            assert!(!eng.is_active());
        }
        // 条件がそろえば減る（くらべるため）
        let mut e = Env::new();
        e.activity = "sero";
        let mut eng = MischiefEngine::new();
        let mut g = Gauges { shigeki: 60.0, ochitsuki: 40.0 };
        e.now += 2.0;
        eng.tick(&e.ctx(), &mut g, &mut fixed(0.99));
        assert!(g.shigeki < 60.0);
    }

    #[test]
    fn セリフは動きとずれない() {
        let forms_doparu = ["dopa_max", "dopa", "neutral"];
        let forms_seroru = ["neutral", "sero", "sero_max"];
        let all = |f: &str, scene: &str, kind: &str| -> Vec<String> {
            (0..40).map(|i| pick_line(f, scene, kind, "Code", "", &mut fixed(i as f64 / 40.0))).collect()
        };
        for f in forms_doparu {
            for l in all(f, "doparu_action", "edge_flail") {
                assert!(l.contains("はし"), "{f} edge_flail: {l}");
            }
        }
        for f in forms_seroru {
            for l in all(f, "seroru_action", "lie_down") {
                assert!(kind_hints("lie_down").iter().any(|h| l.contains(h)), "{f} lie_down: {l}");
            }
            for kind in ["slow_talk", "lie_down"] {
                for l in all(f, "seroru_action", kind) {
                    assert!(!BREATH_WORDS.iter().any(|w| l.contains(w)), "{f} {kind} で深呼吸に誘った: {l}");
                }
            }
            for l in all(f, "seroru_action", "slow_talk") {
                assert!(!["ごろ", "横", "寝そべ"].iter().any(|w| l.contains(w)), "{f} slow_talk で寝そべった: {l}");
            }
            // ウィンドウに乗らない動きでは「まどのうえいくよ」と予告しない
            for kind in ["slow_talk", "breathing"] {
                for l in all(f, "seroru_notice", kind) {
                    assert!(!["まど", "ウィンドウ", "窓"].iter().any(|w| l.contains(w)), "{f} {kind} の予告: {l}");
                }
            }
        }
        // 寝そべるときは、まどの予告も選ばれうる（除外しすぎていない）
        assert!(all("sero", "seroru_notice", "lie_down").iter().any(|l| l.contains("まどのうえ")));
    }

    #[test]
    fn ふだんのセリフは見た目ごとに選べてitemを置きかえる() {
        for look in ["dopa_max", "dopa", "neutral", "sero", "sero_max"] {
            for i in 0..20 {
                let l = pick_look_line(look, "explore_back", "", "ヘッドホン", &mut fixed(i as f64 / 20.0)).unwrap();
                assert!(!l.contains('{'), "{look}: {l}");
            }
            // アプリ名が無いときは {app} を含むセリフをよける（全部含むなら「それ」）
            for i in 0..20 {
                let l = pick_look_line(look, "working", "", "", &mut fixed(i as f64 / 20.0)).unwrap();
                assert!(!l.contains("{app}"), "{look}: {l}");
            }
        }
        assert!(pick_look_line("dopa_max", "look_to_sero_nope", "", "", &mut fixed(0.0)).is_none());
        assert!(pick_look_line("nope", "launch", "", "", &mut fixed(0.0)).is_none());
    }

    #[test]
    fn どの見た目にも動きに合う行動のセリフがある() {
        // 目印に合うセリフが1つも無いと、ずれたセリフに戻ってしまうので、データの側を見張る
        let doparu = [("dopa_max", ["bounce", "edge_flail", "browser_dive"]), ("dopa", ["bounce", "edge_flail", "browser_dive"]), ("neutral", ["bounce", "edge_flail", "browser_dive"])];
        for (look, kinds) in doparu {
            for kind in kinds {
                let v = &lines()[look]["doparu_action"];
                let ex = kind_excludes(kind, false);
                assert!(
                    v.iter().any(|l| !ex.iter().any(|w| l.contains(w)) && kind_hints(kind).iter().any(|h| l.contains(h))),
                    "{look} {kind} に合うセリフが無い"
                );
            }
        }
        for look in ["neutral", "sero", "sero_max"] {
            for kind in ["lie_down", "slow_talk"] {
                let v = &lines()[look]["seroru_action"];
                let ex = kind_excludes(kind, false);
                assert!(
                    v.iter().any(|l| !ex.iter().any(|w| l.contains(w)) && kind_hints(kind).iter().any(|h| l.contains(h))),
                    "{look} {kind} に合うセリフが無い"
                );
            }
        }
    }

    // ── YouTube ──

    #[test]
    fn 古い保存データ_youtubeなし_は既定値になる() {
        // youtube を足す前の save_data.json の形
        let old: MischiefSettings = serde_json::from_value(json!({
            "frequency": "wild",
            "kinds": {"bounce": false},
            "game": null
        }))
        .unwrap();
        assert_eq!(old.frequency, "wild");
        assert_eq!(old.youtube, YoutubeSettings::default());
        let y = &old.youtube;
        assert!(y.enabled && !y.any_look && y.speed.on && y.skip.on && y.seek.on && y.calm.on);
        assert_eq!((y.speed.every_sec, y.speed.rate, y.speed.revert_sec), (600, 2.0, 60));
        assert_eq!((y.skip.every_sec, y.skip.scope.as_str()), (600, "shorts"));
        assert_eq!((y.seek.every_sec, y.seek.seconds), (600, 5));
        assert_eq!((y.calm.every_sec, y.calm.rate, y.calm.mono, y.calm.revert_sec), (600, 0.75, true, 60));
        // youtube の中が一部だけ書いてあっても、残りは既定値
        let part: MischiefSettings = serde_json::from_value(json!({"youtube": {"speed": {"rate": 1.5}}})).unwrap();
        assert_eq!(part.youtube.speed.rate, 1.5);
        assert!(part.youtube.speed.on);
        assert_eq!(part.youtube.calm, YoutubeCalm::default());
        assert_eq!(part.youtube.seek, YoutubeSeek::default());
    }

    #[test]
    fn youtubeを送らない保存では今の値が残る() {
        let mut cur = MischiefSettings::default();
        cur.youtube.enabled = false;
        cur.youtube.speed.rate = 1.25;
        cur.youtube.skip.scope = "all".into();
        cur.youtube.seek.seconds = 30;
        // GameRow の保存（youtube を送らない）
        let v = json!({"enabled": true, "frequency": "normal", "game": {"name": "マイクラ", "target": "steam://rungameid/1"}});
        let (_, s) = parse_settings_input(&v, &cur).unwrap();
        assert_eq!(s.youtube, cur.youtube);
        // null でも今のまま
        let v = json!({"enabled": true, "frequency": "normal", "youtube": null});
        assert_eq!(parse_settings_input(&v, &cur).unwrap().1.youtube, cur.youtube);
    }

    #[test]
    fn youtubeは書いたところだけ上書きする() {
        let mut cur = MischiefSettings::default();
        cur.youtube.calm.mono = false;
        let v = json!({
            "enabled": true,
            "frequency": "normal",
            "youtube": {"any_look": true, "speed": {"rate": 3.0, "every_sec": 10}, "skip": {"scope": "all"}, "seek": {"seconds": 15}}
        });
        let (_, s) = parse_settings_input(&v, &cur).unwrap();
        let y = &s.youtube;
        assert!(y.enabled, "書いていない enabled は今のまま");
        assert!(y.any_look);
        assert_eq!(y.speed.rate, 3.0);
        assert_eq!(y.speed.every_sec, 10, "撮影用に10秒まで短くできる");
        assert_eq!(y.speed.revert_sec, 60, "書いていない revert_sec は今のまま");
        assert!(y.speed.on);
        assert_eq!(y.skip.scope, "all");
        assert_eq!(y.skip.every_sec, 600);
        assert_eq!(y.seek.seconds, 15);
        assert!(!y.calm.mono, "書いていない calm は今のまま");
        // 小数は第2位までに丸める。0 は「戻さない」
        let v = json!({"enabled": true, "frequency": "normal", "youtube": {"calm": {"rate": 0.7500000001, "revert_sec": 0, "on": false}}});
        let (_, s) = parse_settings_input(&v, &cur).unwrap();
        assert_eq!(s.youtube.calm.rate, 0.75);
        assert_eq!(s.youtube.calm.revert_sec, 0);
        assert!(!s.youtube.calm.on);
        // 数字で入れた中途半端な値も、範囲の中なら受け付ける
        let v = json!({"enabled": true, "frequency": "normal", "youtube": {"speed": {"rate": 1.2345, "every_sec": 45, "revert_sec": 7}, "seek": {"seconds": 7}}});
        let y = parse_settings_input(&v, &cur).unwrap().1.youtube;
        assert_eq!((y.speed.rate, y.speed.every_sec, y.speed.revert_sec, y.seek.seconds), (1.23, 45, 7, 7));
        let v = json!({"enabled": true, "frequency": "normal", "youtube": {"speed": {"rate": 4.0}, "calm": {"rate": 0.25}}});
        let y = parse_settings_input(&v, &cur).unwrap().1.youtube;
        assert_eq!((y.speed.rate, y.calm.rate), (4.0, 0.25));
        // 1.0（速さを変えない）も選べる。範囲の端も受け付ける
        let v = json!({"enabled": true, "frequency": "normal", "youtube": {
            "calm": {"rate": 1.0, "every_sec": 3600, "revert_sec": 5},
            "seek": {"seconds": 1, "every_sec": 3600}
        }});
        let y = parse_settings_input(&v, &cur).unwrap().1.youtube;
        assert_eq!((y.calm.rate, y.calm.every_sec, y.calm.revert_sec), (1.0, 3600, 5));
        assert_eq!(y.seek.seconds, 1);
        let v = json!({"enabled": true, "frequency": "normal", "youtube": {"seek": {"seconds": 120}}});
        assert_eq!(parse_settings_input(&v, &cur).unwrap().1.youtube.seek.seconds, 120);
    }

    #[test]
    fn youtubeの変な値はエラー() {
        let cur = MischiefSettings::default();
        let bad = |yt: Value| {
            let v = json!({"enabled": true, "frequency": "normal", "youtube": yt});
            parse_settings_input(&v, &cur)
        };
        assert!(bad(json!({"speed": {"rate": 4.1}})).is_err());
        assert!(bad(json!({"speed": {"rate": 1.0}})).is_err(), "速くするのに 1倍 は意味がない");
        assert!(bad(json!({"speed": {"rate": 0.75}})).is_err(), "速くするのに 0.75 は選べない");
        assert!(bad(json!({"calm": {"rate": 1.2}})).is_err());
        assert!(bad(json!({"calm": {"rate": 0.2}})).is_err());
        assert!(bad(json!({"speed": {"rate": "2"}})).is_err());
        assert!(bad(json!({"speed": {"every_sec": 9}})).is_err(), "予告より短い間隔はだめ");
        assert!(bad(json!({"speed": {"every_sec": 0}})).is_err());
        assert!(bad(json!({"calm": {"every_sec": 3601}})).is_err());
        assert!(bad(json!({"skip": {"every_sec": "600"}})).is_err());
        assert!(bad(json!({"speed": {"revert_sec": 4}})).is_err());
        assert!(bad(json!({"calm": {"revert_sec": 60.5}})).is_err());
        assert!(bad(json!({"calm": {"revert_sec": -1}})).is_err());
        assert!(bad(json!({"seek": {"seconds": 0}})).is_err());
        assert!(bad(json!({"seek": {"seconds": 121}})).is_err());
        assert!(bad(json!({"skip": {"scope": "x"}})).is_err());
        assert!(bad(json!({"enabled": "yes"})).is_err());
        assert!(bad(json!({"any_look": 1})).is_err());
        assert!(bad(json!({"speed": true})).is_err());
        assert!(bad(json!("on")).is_err());
        // エラーは日本語でそのまま画面に出す
        let e = bad(json!({"speed": {"rate": 5.0}})).unwrap_err();
        assert!(e.contains("4倍"), "{e}");
    }

    #[test]
    fn statusにyoutubeが全部そろう() {
        let eng = MischiefEngine::new();
        let v = eng.status_json(&MischiefSettings::default(), true, &Gauges::default(), 0);
        let y = &v["youtube"];
        assert_eq!(y["enabled"], true);
        assert_eq!(y["any_look"], false);
        assert_eq!(y["speed"], json!({"on": true, "every_sec": 600, "rate": 2.0, "revert_sec": 60}));
        assert_eq!(y["skip"], json!({"on": true, "every_sec": 600, "scope": "shorts"}));
        assert_eq!(y["seek"], json!({"on": true, "every_sec": 600, "seconds": 5}));
        assert_eq!(y["calm"], json!({"on": true, "every_sec": 600, "rate": 0.75, "mono": true, "revert_sec": 60}));
    }
}
