//! デスクトップペット（試作）：キャラが本当にデスクトップの上を歩き、
//! ほかのアプリのウィンドウのタイトルバーに乗る。
//!
//! しくみ：
//! - キャラと同じ大きさの、透明・枠なし・最前面の小さなウィンドウ（ラベル "pet"）を1枚用意する。
//!   画面全体をおおう大きなウィンドウにしないので、キャラのまわり以外のクリックは下のアプリに届く。
//!   （Tauri の set_ignore_cursor_events でクリックを下に通す方法は使わない。
//!   Windows ではウィンドウが WS_EX_LAYERED になり、透明ウィンドウごと描かれなくなって
//!   キャラが消えてしまうため）
//! - このファイルのループが約30回/秒、
//!   ① Windows API でほかのウィンドウの位置を読む
//!   ② pet_sim.rs で「次にどこへ動くか」を計算する
//!   ③ "pet" ウィンドウをその位置へ動かす
//!   をくり返す。デスクトップマスコットの「しめじ」と同じ考え方。
//! - 見た目（どの画像を出すか・向き）は React 側（DesktopPet.tsx）が担当し、
//!   ここからは "desktop-pet" イベントで「今の動き」と「向き」だけを送る。
//! - 動画やゲームを全画面で見ているときは、じゃまにならないように隠れる。
//! - ドパる・セロるの吹き出しは、別の小さなウィンドウ（ラベル "bubble"）をペットの真上に置いて出す。
//!   中身（セリフ・ボタン）は lib.rs の MischiefEngine が持っていて、ここは200msごとに読んで
//!   位置を合わせ、中身が変わったら "pet-bubble" イベントで React に知らせるだけ。

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, InternalGetWindowText, IsIconic,
    IsWindowVisible, ShowWindow, GWL_EXSTYLE, GWL_STYLE, SM_SWAPBUTTON, SW_HIDE, SW_SHOWNOACTIVATE, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

use crate::pet_sim::{Act, Ground, Mode, Pet, Rect, Tuning, Win, World};
use crate::AppRuntime;

/// ペットの大きさ（論理ピクセル）。tauri.conf.json の "pet" ウィンドウと同じ値にする
const PET_SIZE: f64 = 72.0;
/// 1フレームの間隔（約30fps）
const FRAME: Duration = Duration::from_millis(33);
/// これより小さいウィンドウには乗らない（通知やツールチップなど）
const MIN_WIN_W: i32 = 160;
const MIN_WIN_H: i32 = 60;
/// ウィンドウ一覧を読み直す間隔（床で歩いているだけのとき）。
/// 落下中・ドラッグ中・ウィンドウの上にいる間は毎フレーム読み直す
const WINDOWS_REFRESH: Duration = Duration::from_millis(250);
/// 吹き出しとドパる・セロるの動きを読み直す間隔
const MISCHIEF_REFRESH: Duration = Duration::from_millis(200);
/// 吹き出しの下端を、ペットの頭にこれだけ重ねる（論理ピクセル）。しっぽが頭を指すように
const BUBBLE_OVERLAP: f64 = 10.0;


/// React 側やミニバーから操作するためのスイッチ。Tauri の State として登録する
pub struct DesktopPetCtl {
    /// デスクトップペットを出すかどうか（ミニバーの肉球ボタンで切り替え）
    pub enabled: AtomicBool,
    /// 「つかまれた」合図。ペットの画像でマウスを押すと立つ
    grab_requested: AtomicBool,
    /// 「呼び出して」の合図。デバッグタブのボタンで立つ
    summon_requested: AtomicBool,
    /// 「近くのウィンドウに乗って」の合図。デバッグタブのボタンで立つ
    jump_requested: AtomicBool,
    /// ペットが今画面に出ているか（このファイルのループが書き、監視ループが読む）。
    /// 出ていないときはドパる・セロるをしない
    pub shown: AtomicBool,
    /// 全画面のアプリ（動画・ゲーム）が前に出ているか（同じく、監視ループが読む）
    pub fullscreen: AtomicBool,
}

impl DesktopPetCtl {
    pub fn new(enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(enabled),
            grab_requested: AtomicBool::new(false),
            summon_requested: AtomicBool::new(false),
            jump_requested: AtomicBool::new(false),
            shown: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
        })
    }

    pub fn request_grab(&self) {
        self.grab_requested.store(true, Ordering::SeqCst);
    }

    /// ペットをオンにして、カーソルがある画面の真ん中に呼び出す
    pub fn request_summon(&self) {
        self.enabled.store(true, Ordering::SeqCst);
        self.summon_requested.store(true, Ordering::SeqCst);
    }

    /// ペットをオンにして、いちばん近い乗れるウィンドウへ乗りにいかせる
    pub fn request_jump(&self) {
        self.enabled.store(true, Ordering::SeqCst);
        self.jump_requested.store(true, Ordering::SeqCst);
    }
}

/// ループを別スレッドで動かし始める（setup から1回だけ呼ぶ）
pub fn start(app: AppHandle, ctl: Arc<DesktopPetCtl>, runtime: Arc<AppRuntime>) {
    thread::spawn(move || run_loop(app, ctl, runtime));
}

/// つかまれている間の記録
struct DragInfo {
    /// カーソルとペット左上のずれ（つかんだ場所がずれないように）
    offset: (f64, f64),
    /// つかんだときのカーソル位置
    start: (i32, i32),
    /// 少しでも引っぱったか（引っぱらずに離したら「クリック」とみなす）
    moved: bool,
}

fn run_loop(app: AppHandle, ctl: Arc<DesktopPetCtl>, runtime: Arc<AppRuntime>) {
    let my_pid = std::process::id();
    let mut pet: Option<Pet> = None;
    let mut shown = false;
    let mut last = Instant::now();
    let mut last_pos = (i32::MIN, i32::MIN);
    let mut last_size = 0u32;
    let mut last_view: (String, i32, Option<&'static str>, Option<&'static str>) =
        (String::new(), 0, None, None);
    let mut prev_mode = Mode::Fall;
    let mut view_sent_at = Instant::now();
    let mut tuning = Tuning::default();
    let mut tuning_at = Instant::now() - Duration::from_secs(10);
    let mut drag: Option<DragInfo> = None;
    let mut windows_cache: Vec<Win> = Vec::new();
    let mut windows_at = Instant::now() - Duration::from_secs(10);
    // ログ用：前に出したウィンドウの数（見つけた数, 乗れる数）と、前の足場
    let mut last_counts = (usize::MAX, usize::MAX);
    let mut counts_logged_at = Instant::now() - Duration::from_secs(10);
    let mut last_ground_id: Option<isize> = None;
    // 全画面アプリが前に出ているなら、そのウィンドウのクラス名（ログ用）
    let mut fullscreen: Option<String> = None;
    let mut fullscreen_at = Instant::now() - Duration::from_secs(10);
    let mut was_enabled = true;
    // ドパる・セロる：今の動きと吹き出し（MISCHIEF_REFRESH ごとに読み直す）
    let mut act_name: Option<&'static str> = None;
    let mut bubble: Option<Value> = None;
    let mut bubble_id: Option<u64> = None;
    let mut mischief_at = Instant::now() - Duration::from_secs(10);
    let mut bubble_shown = false;
    let mut bubble_pos = (i32::MIN, i32::MIN);
    // 吹き出しウィンドウの大きさ（物理ピクセル）。React が中身に合わせて大きさを変えるので、
    // 毎フレーム outer_size を聞かず（ウィンドウへの問い合わせは重めなので）、
    // MISCHIEF_REFRESH ごとの読み直しのときだけ聞いて、ここに覚えておく
    let mut bubble_size: Option<(f64, f64)> = None;
    // 新しい吹き出しは、React が大きさを合わせる時間を少しとってから出す（一瞬ずれた位置に出ないように）
    let mut bubble_ready = false;

    loop {
        thread::sleep(FRAME);

        let Some(win) = app.get_webview_window("pet") else {
            continue;
        };

        // オフのとき・全画面のアプリを見ているときは、隠して待つだけ（CPU をほとんど使わない）
        let now = Instant::now();
        // デバッグの「呼び出す」ボタン。全画面アプリで隠れている最中でも受け取れるよう、
        // 隠す判定より先に置き直し、新しい場所で全画面かどうかをすぐ調べ直す
        if let Some(p) = pet.as_mut() {
            if ctl.summon_requested.swap(false, Ordering::SeqCst) {
                drag = None;
                summon_to_center(p);
                fullscreen = None;
                fullscreen_at = now.checked_sub(Duration::from_secs(1)).unwrap_or(now);
            }
        }
        let enabled = ctl.enabled.load(Ordering::SeqCst);
        if enabled != was_enabled {
            eprintln!("[desktop-pet] {}", if enabled { "オンにしました" } else { "オフにしました" });
            was_enabled = enabled;
            if enabled {
                // オフの間は調べていないので、オンになったらすぐ調べ直す
                fullscreen = None;
                fullscreen_at = now.checked_sub(Duration::from_secs(1)).unwrap_or(now);
            }
        }
        // 前に出ているウィンドウ（クラス名）を読むのは、ペットがオンのときだけ。
        // オフの間や、まだ飼っていない（同意の前）間は、ほかのアプリのことを読まないため
        if let Some(p) = pet.as_ref().filter(|_| enabled) {
            if now.duration_since(fullscreen_at) >= Duration::from_millis(500) {
                let (cx, cy) = (p.x + p.w / 2.0, p.y + p.h / 2.0);
                let fs = fullscreen_app_at(cx as i32, cy as i32, my_pid);
                // 切り替わったときだけターミナルに出す（npm run tauri dev のときに見える）
                if fs != fullscreen {
                    match &fs {
                        Some(class) => eprintln!("[desktop-pet] 全画面アプリ（{class}）が前にあるので隠します"),
                        None => eprintln!("[desktop-pet] 全画面アプリがなくなったので出します"),
                    }
                }
                fullscreen = fs;
                fullscreen_at = now;
                ctl.fullscreen.store(fullscreen.is_some(), Ordering::SeqCst);
            }
        }
        if !enabled || (fullscreen.is_some() && drag.is_none()) {
            if shown || win.is_visible().unwrap_or(false) {
                hide_immediately(&win);
                shown = false;
            }
            ctl.shown.store(false, Ordering::SeqCst);
            runtime.desktop_pet_shown.store(false, Ordering::SeqCst);
            // ペットが隠れているときは吹き出しも確実に隠す
            if let Some(bw) = app.get_webview_window("bubble") {
                if bubble_shown || bw.is_visible().unwrap_or(false) {
                    hide_immediately(&bw);
                }
            }
            bubble_shown = false;
            drag = None;
            thread::sleep(Duration::from_millis(200));
            last = Instant::now();
            continue;
        }

        let dt = now.duration_since(last).as_secs_f64();
        last = now;

        // 画面の拡大率（125% なら 1.25）に合わせてペットの大きさを決める
        let scale = win.scale_factor().unwrap_or(1.0);
        let size = (PET_SIZE * scale).round() as u32;
        if size != last_size {
            let _ = win.set_size(PhysicalSize::new(size, size));
            last_size = size;
            // 拡大率の違う画面へ移ると Windows が位置もずらすので、次は必ず置き直す
            last_pos = (i32::MIN, i32::MIN);
        }

        // 育成の状態（ドパ寄り・セロ寄り・一時停止）は1秒に1回読めば十分
        if now.duration_since(tuning_at) >= Duration::from_secs(1) {
            tuning = read_tuning(&runtime);
            tuning_at = now;
        }
        tuning.scale = scale;

        // ドパる・セロるの動きと吹き出しを読む。ロックは中身をコピーする間だけ持つ
        if now.duration_since(mischief_at) >= MISCHIEF_REFRESH {
            let (a, b, id) = {
                let g = runtime.inner.lock().unwrap();
                let b = g.mischief.bubble();
                (g.mischief.act(), b.map(|b| b.to_json()), b.map(|b| b.id))
            };
            act_name = a;
            if id != bubble_id {
                // 中身が変わったときだけ React に知らせる（無くなったときは null）
                let _ = app.emit_to("bubble", "pet-bubble", b.clone().unwrap_or(Value::Null));
                bubble_id = id;
                // まだ隠れているなら、次の読み直し（200ms 後）まで出すのを待つ。
                // その間に React が中身を受け取って、ウィンドウを中身の高さにしてくれる
                bubble_ready = bubble_shown;
            } else if b.is_some() {
                bubble_ready = true;
            }
            // 大きさは、吹き出しが変わったときと、この 200ms ごとの読み直しのときだけ聞く
            bubble_size = if b.is_some() {
                app.get_webview_window("bubble")
                    .and_then(|bw| bw.outer_size().ok())
                    .map(|sz| (sz.width as f64, sz.height as f64))
            } else {
                None
            };
            bubble = b;
            mischief_at = now;
        }

        // はじめてオンになったときは、カーソルがある画面の上のほうから落ちてくる
        let p = pet.get_or_insert_with(|| {
            let c = cursor_pos();
            let wa = work_area_at(c.0, c.1);
            let x = (wa.right - (300.0 * scale) as i32).max(wa.left) as f64;
            Pet::new(x, wa.top as f64, size as f64, size as f64, seed())
        });
        p.w = size as f64;
        p.h = size as f64;

        // ── デバッグの「呼び出す」ボタン（ペットをはじめて作ったフレーム用） ──
        if ctl.summon_requested.swap(false, Ordering::SeqCst) {
            drag = None;
            summon_to_center(p);
        }

        // ── つかむ・はなす ──
        if ctl.grab_requested.swap(false, Ordering::SeqCst) {
            let c = cursor_pos();
            p.grab();
            drag = Some(DragInfo {
                offset: (c.0 as f64 - p.x, c.1 as f64 - p.y),
                start: c,
                moved: false,
            });
        }
        if let Some(d) = drag.as_mut() {
            let c = cursor_pos();
            let dist = (((c.0 - d.start.0).pow(2) + (c.1 - d.start.1).pow(2)) as f64).sqrt();
            if dist > 6.0 * scale {
                d.moved = true;
            }
            p.drag_to(c.0 as f64 - d.offset.0, c.1 as f64 - d.offset.1, dt);
            if !main_button_down() {
                p.release(&tuning);
                if !d.moved {
                    p.hop(&tuning); // 引っぱらずに離した＝クリック → ぴょんと跳ねる
                }
                drag = None;
            }
        }

        // ── 世界を読んで1フレーム進める ──
        // ウィンドウ一覧は、足場として使っているときだけ毎フレーム読み直す
        let needs_fresh = !matches!(p.ground, Some(Ground::Floor));
        if needs_fresh || now.duration_since(windows_at) >= WINDOWS_REFRESH {
            windows_cache = collect_windows(my_pid);
            windows_at = now;
        }
        let (cx, cy) = (p.x + p.w / 2.0, p.y + p.h / 2.0);
        let world = World {
            floor: work_area_at(cx as i32, cy as i32),
            windows: std::mem::take(&mut windows_cache),
        };

        // ── ログ：見つけたウィンドウの数が変わったら出す（2秒に1回まで）──
        let counts = (world.windows.len(), (0..world.windows.len()).filter(|&i| p.explain(&world, i) == "乗れる").count());
        if counts != last_counts && now.duration_since(counts_logged_at) >= Duration::from_secs(2) {
            eprintln!("[desktop-pet] ウィンドウを {} 個見つけました（いまの画面で乗れるのは {} 個）", counts.0, counts.1);
            last_counts = counts;
            counts_logged_at = now;
        }

        // ── デバッグの「近くのウィンドウに乗せる」ボタン ──
        if ctl.jump_requested.swap(false, Ordering::SeqCst) {
            drag = None;
            log_windows(p, &world, scale);
            match p.jump_to_nearest(&world, &tuning) {
                Some(id) => eprintln!("[desktop-pet] → {} に乗りにいきます", describe_window(id)),
                None => eprintln!("[desktop-pet] → 乗れるウィンドウがありません（最大化していないウィンドウを、画面の下のほうに置いてみてください）"),
            }
        }

        // ドパる・セロるの動き（変わったときだけ pet_sim 側で準備し直す）
        p.set_act(pet_act(act_name), &world, &tuning);

        p.step(dt, &world, &tuning);
        windows_cache = world.windows;

        // ── マウス追従＆眺める動き ──
        let mut gaze: Option<&'static str> = None;
        if drag.is_none() && act_name.is_none() && tuning.can_move {
            let (mx, my) = cursor_pos();
            let px = p.x + p.w / 2.0;
            let py = p.y + p.h / 2.0;
            let dx = mx as f64 - px;
            let dy = my as f64 - py;
            let dist = dx.hypot(dy);

            if matches!(p.mode, Mode::Idle | Mode::Sit) {
                if dx.abs() > 14.0 * scale && dx.abs() < 440.0 * scale && dy.abs() < 360.0 * scale {
                    p.facing = if dx > 0.0 { 1 } else { -1 };
                    if dy < -36.0 * scale {
                        gaze = Some("up");
                    } else if dist < 180.0 * scale {
                        gaze = Some("near");
                    }
                }
            } else if p.mode == Mode::Walk {
                // 歩き始めた瞬間、マウスが程よい距離にあればマウス方向へ寄っていく
                if prev_mode != Mode::Walk
                    && dx.abs() > 95.0 * scale
                    && dx.abs() < 540.0 * scale
                    && dy.abs() < 300.0 * scale
                {
                    p.facing = if dx > 0.0 { 1 } else { -1 };
                } else if dx.abs() < 68.0 * scale
                    && dy.abs() < 220.0 * scale
                    && (dx * p.facing as f64) > 0.0
                {
                    // マウスの近くまで来たら立ち止まって見上げる
                    p.start_idle(2.4);
                    if dy < -30.0 * scale {
                        gaze = Some("up");
                    } else {
                        gaze = Some("near");
                    }
                }
            }
        }
        prev_mode = p.mode;

        // ── ログ：ウィンドウに乗った・降りたとき ──
        let ground_id = match p.ground {
            Some(Ground::Window { id, .. }) => Some(id),
            _ => None,
        };
        if ground_id != last_ground_id {
            if let Some(id) = ground_id {
                eprintln!("[desktop-pet] {} に乗りました", describe_window(id));
            } else if matches!(p.ground, Some(Ground::Floor)) && last_ground_id.is_some() {
                eprintln!("[desktop-pet] 床に戻りました");
            }
            if ground_id.is_some() || p.ground.is_some() {
                last_ground_id = ground_id;
            }
        }

        // ── ウィンドウを動かす（位置が変わったときだけ）──
        let pos = p.pos();
        if pos != last_pos {
            let _ = win.set_position(PhysicalPosition::new(pos.0, pos.1));
            last_pos = pos;
        }
        if !shown {
            show_without_focus(&win);
            shown = true;
            ctl.shown.store(true, Ordering::SeqCst);
            runtime.desktop_pet_shown.store(true, Ordering::SeqCst);
        }

        // ── 吹き出し：ペットの真上に置く（ペットが動いたら一緒に動く）──
        if let Some(bw) = app.get_webview_window("bubble") {
            if bubble.is_some() && bubble_ready {
                // outer_size は毎フレームは呼ばない（上で覚えておいた大きさを使う）
                if let Some((bw_w, bw_h)) = bubble_size {
                    let bpos = bubble_position(pos, p.w, bw_w, bw_h, scale);
                    if bpos != bubble_pos || !bubble_shown {
                        let _ = bw.set_position(PhysicalPosition::new(bpos.0, bpos.1));
                        bubble_pos = bpos;
                    }
                }
                if !bubble_shown {
                    show_without_focus(&bw);
                    bubble_shown = true;
                }
            } else if bubble.is_none() && bubble_shown {
                let _ = bw.hide();
                bubble_shown = false;
            }
        }

        // ── 見た目が変わったとき（と、念のため2秒に1回）React に知らせる ──
        let view = (p.mode.as_str().to_string(), p.facing, view_act(p, act_name), gaze);
        if view != last_view || now.duration_since(view_sent_at) >= Duration::from_secs(2) {
            let _ = app.emit_to(
                "pet",
                "desktop-pet",
                json!({ "mode": view.0, "facing": view.1, "act": view.2, "gaze": view.3 }),
            );
            last_view = view;
            view_sent_at = now;
        }
    }
}

/// mischief.rs の動きの名前を、pet_sim の Act に直す
fn pet_act(name: Option<&str>) -> Act {
    match name {
        Some("bounce") => Act::Bounce,
        Some("edge_flail") => Act::EdgeFlail,
        Some("lie_down") => Act::LieDown,
        // のろのろ話す・深呼吸は、その場で止まる
        Some("slow_talk") | Some("breathing") => Act::Stay,
        _ => Act::None,
    }
}

/// React（DesktopPet.tsx）に送る特別な見た目。"flail" | "lie" | "bounce" | "breathe" か、なし
fn view_act(p: &Pet, name: Option<&str>) -> Option<&'static str> {
    if name == Some("breathing") {
        return Some("breathe"); // すー…はー…の間は、ゆっくりふくらむ
    }
    p.act_view()
}

/// 吹き出しウィンドウの左上の位置。ペットの真上に中央そろえで置き、下端を頭に少し重ねる。
/// ペットがいる画面（作業領域）からはみ出さないようにおさえる
fn bubble_position(pet_pos: (i32, i32), pet_w: f64, bw: f64, bh: f64, scale: f64) -> (i32, i32) {
    let cx = pet_pos.0 as f64 + pet_w / 2.0;
    let wa = work_area_at(cx as i32, pet_pos.1 + (pet_w / 2.0) as i32);
    let x = (cx - bw / 2.0).round() as i32;
    let y = (pet_pos.1 as f64 - bh + BUBBLE_OVERLAP * scale).round() as i32;
    let max_x = (wa.right - bw as i32).max(wa.left);
    let max_y = (wa.bottom - bh as i32).max(wa.top);
    (x.clamp(wa.left, max_x), y.clamp(wa.top, max_y))
}

/// ウィンドウを確実に隠す（Win32 の SW_HIDE と Tauri の hide の両方を呼ぶ）
pub fn hide_immediately(win: &tauri::WebviewWindow) {
    if let Ok(h) = win.hwnd() {
        unsafe {
            let _ = ShowWindow(HWND(h.0), SW_HIDE);
        }
    }
    let _ = win.hide();
}

/// フォーカスを奪わずにペットのウィンドウを出す。
/// ふつうの show() だと、使っているアプリからキーボード入力を横取りしてしまう
fn show_without_focus(win: &tauri::WebviewWindow) {
    match win.hwnd() {
        Ok(h) => unsafe {
            let _ = ShowWindow(HWND(h.0), SW_SHOWNOACTIVATE);
        },
        Err(_) => {
            let _ = win.show();
        }
    }
}

/// 育成の状態から動き方を決める
fn read_tuning(runtime: &AppRuntime) -> Tuning {
    let g = runtime.inner.lock().unwrap();
    let look = g.state.get_look();
    let speed_mult = match look.look_id {
        "dopa_max" => 2.3, // ドパ暴走はとてもせかせか
        "dopa" => 1.8,     // ドパ寄りはせかせか
        "sero" => 0.6,     // セロ寄りはのんびり
        "sero_max" => 0.4, // セロ極みはとてものんびり
        _ => 1.0,
    };
    Tuning {
        scale: 1.0, // 呼び出し側で上書きする
        speed_mult,
        // 一時停止中と探検中（画面にいない）はじっとしている
        can_move: !g.paused && g.state.trip.is_none(),
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

// ───────── ここから Windows API ─────────

fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

/// メインのボタン（ふつうは左ボタン）が今押されているか。
/// GetAsyncKeyState は物理的なボタンを見るので、左右を入れ替えている人（左利き設定）なら右ボタンを見る。
/// 戻り値の一番上のビットが「押されている」
fn main_button_down() -> bool {
    unsafe {
        let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        let vk = if swapped { VK_RBUTTON } else { VK_LBUTTON };
        (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0
    }
}

fn monitor_info(mon: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(mon, &mut info).as_bool().then_some(info) }
}

/// カーソルがある画面（作業領域）の真ん中にペットを置き、そこから落とす
fn summon_to_center(p: &mut Pet) {
    let c = cursor_pos();
    let wa = work_area_at(c.0, c.1);
    let x = ((wa.left + wa.right) as f64 - p.w) / 2.0;
    let y = ((wa.top + wa.bottom) as f64 - p.h) / 2.0;
    p.place(x, y);
    eprintln!("[desktop-pet] 画面の真ん中に呼び出しました ({x:.0}, {y:.0})");
}

/// 点 (x, y) の画面で、全画面のアプリ（動画・ゲーム・スライドショー）が前に出ているか。
/// 出ていれば、そのウィンドウのクラス名を返す（ログに出して、まちがって隠れたときに原因を探すため）。
/// 最大化したウィンドウはタスクバーの分だけ小さく、タイトルバーもあるので「全画面」に入らない
fn fullscreen_app_at(x: i32, y: i32, my_pid: u32) -> Option<String> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == my_pid {
            return None;
        }
        // デスクトップそのもの（壁紙）・タスクバー・スタートメニューや検索は画面いっぱいでも全画面アプリではない
        let class = class_name(fg);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
        ) {
            return None;
        }
        // タイトルバーがあるウィンドウは全画面ではない（全画面の動画やゲームはタイトルバーを消す）
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        if style & WS_CAPTION.0 == WS_CAPTION.0 {
            return None;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if mon != MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) {
            return None; // 別のモニターの話
        }
        let info = monitor_info(mon)?;
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return None;
        }
        let m = info.rcMonitor;
        let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        covers.then_some(class)
    }
}

/// ログ用：ウィンドウのクラス名と、タイトルの先頭
fn describe_window(id: isize) -> String {
    let hwnd = HWND(id as *mut c_void);
    let mut buf = [0u16; 64];
    let n = unsafe { InternalGetWindowText(hwnd, &mut buf) };
    let title: String = String::from_utf16_lossy(&buf[..n.max(0) as usize]).chars().take(24).collect();
    format!("{}「{}」", class_name(hwnd), title)
}

/// ログ用：ペットの位置・画面の範囲と、見つけたウィンドウを1つずつ（乗れるかどうかの理由つき）
fn log_windows(p: &Pet, world: &World, scale: f64) {
    let f = world.floor;
    eprintln!(
        "[desktop-pet] ペット ({:.0}, {:.0}) 大きさ {:.0}px / 画面の作業領域 ({}, {})-({}, {}) / 拡大率 {:.0}%",
        p.x, p.y, p.w, f.left, f.top, f.right, f.bottom, scale * 100.0
    );
    eprintln!("[desktop-pet] 見つけたウィンドウ {} 個（手前から順に）:", world.windows.len());
    for (i, w) in world.windows.iter().enumerate() {
        let r = w.rect;
        eprintln!(
            "[desktop-pet]   {:>2}. {} ({}, {})-({}, {}) → {}",
            i + 1,
            describe_window(w.id),
            r.left,
            r.top,
            r.right,
            r.bottom,
            p.explain(world, i)
        );
    }
}

fn class_name(hwnd: HWND) -> String {
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut cls) };
    String::from_utf16_lossy(&cls[..n.max(0) as usize])
}

/// 点 (x, y) に一番近いモニターの「作業領域」（タスクバーを除いた範囲）
fn work_area_at(x: i32, y: i32) -> Rect {
    let mon = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    match monitor_info(mon) {
        Some(info) => {
            let r = info.rcWork;
            Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
        }
        None => Rect { left: 0, top: 0, right: 1920, bottom: 1040 }, // 取れなかったときの予備
    }
}

/// EnumWindows のコールバックに渡す入れ物
struct Collect {
    my_pid: u32,
    out: Vec<Win>,
}

/// 乗れる候補のウィンドウを、手前（最前面）から順に集める。
/// EnumWindows はもともと手前から順にウィンドウを返してくれる。
fn collect_windows(my_pid: u32) -> Vec<Win> {
    let mut c = Collect { my_pid, out: Vec::with_capacity(32) };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut c as *mut Collect as isize));
    }
    c.out
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let c = &mut *(lparam.0 as *mut Collect);
    if let Some(rect) = candidate_rect(hwnd, c.my_pid) {
        c.out.push(Win { id: hwnd.0 as isize, rect });
    }
    BOOL(1) // 1 = 続ける
}

/// 乗ってよいウィンドウなら、その見えている範囲を返す
unsafe fn candidate_rect(hwnd: HWND, my_pid: u32) -> Option<Rect> {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return None; // 見えていない・最小化されている
    }

    // 自分のアプリ（ミニバー・詳細ウィンドウ・ペット自身）には乗らない
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == my_pid {
        return None;
    }

    // ほかの仮想デスクトップにあるもの・裏で隠れているストアアプリ（"cloaked"）は除く
    let mut cloaked = 0u32;
    let ok = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok();
    if ok && cloaked != 0 {
        return None;
    }

    // ツールウィンドウ（小さな補助窓）や、クリックが素通りする透明窓は除く
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_TRANSPARENT.0 != 0 {
        return None;
    }

    // 見えている枠の位置。Windows 10/11 の GetWindowRect は見えない影の分だけ大きいので、
    // DWM に「実際に見えている範囲」を聞く。だめなら GetWindowRect を使う
    let mut r = RECT::default();
    let ok = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut RECT as *mut c_void,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_ok();
    if !ok && GetWindowRect(hwnd, &mut r).is_err() {
        return None;
    }
    if r.right - r.left < MIN_WIN_W || r.bottom - r.top < MIN_WIN_H {
        return None; // 小さすぎる
    }

    // タイトルのないウィンドウ・デスクトップ本体・タスクバーは除く。
    // InternalGetWindowText は相手のアプリにメッセージを送らないので、
    // 応答しないアプリがあってもこのループが止まらない
    let mut title = [0u16; 2];
    if InternalGetWindowText(hwnd, &mut title) <= 0 {
        return None;
    }
    if matches!(
        class_name(hwnd).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return None;
    }
    Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
}
