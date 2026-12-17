//! デスクトップペットの「動き」だけを計算するモジュール。
//!
//! ここには Windows API も Tauri も出てこない（純粋な計算だけ）。
//! そのおかげで Linux / Mac でも `cargo test` で動きのテストができる。
//! 実際に画面のウィンドウを読んだり、ペットのウィンドウを動かしたりするのは
//! desktop_pet.rs の担当。
//!
//! 座標はすべて「物理ピクセル」。画面の左上が (0, 0) で、右へ x、下へ y が増える。
//! ペットの位置 (x, y) はキャラ画像の左上の角。足元は y + h。

/// 長方形（ウィンドウや作業領域）。right / bottom はその1つ外側の座標。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.left as f64 && x < self.right as f64 && y >= self.top as f64 && y < self.bottom as f64
    }
}

/// 乗れる候補のウィンドウ1枚分。id は Windows の HWND（ウィンドウを見分ける番号）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Win {
    pub id: isize,
    pub rect: Rect,
}

/// 1フレーム分の「世界」の様子。
pub struct World {
    /// 床にする範囲。タスクバーを除いた画面（作業領域）。下端が床になる
    pub floor: Rect,
    /// ほかのアプリのウィンドウ。**手前（最前面）にあるものから順に**並べる。
    /// 「タイトルバーがほかのウィンドウに隠れていないか」を調べるのに順番を使う
    pub windows: Vec<Win>,
}

impl World {
    fn find(&self, id: isize) -> Option<(usize, &Win)> {
        self.windows.iter().enumerate().find(|(_, w)| w.id == id)
    }

    /// windows[idx] の上のふち（タイトルバーの上端）が、横位置 x で見えているか。
    /// 自分より手前のウィンドウがその点をおおっていたら「隠れている」= 乗れない。
    pub fn top_visible_at(&self, idx: usize, x: f64) -> bool {
        let w = &self.windows[idx];
        let probe_y = w.rect.top as f64 + 2.0; // ふちのすぐ内側の点で調べる
        !self.windows[..idx].iter().any(|o| o.rect.contains(x, probe_y))
    }
}

/// 動きの調整値。速さは「論理ピクセル毎秒」で書き、scale（画面の拡大率）を掛けて使う。
#[derive(Debug, Clone, Copy)]
pub struct Tuning {
    /// 画面の拡大率（125% なら 1.25）
    pub scale: f64,
    /// 歩く速さの倍率。ドパ寄りは速く、セロ寄りはゆっくり
    pub speed_mult: f64,
    /// false のとき（たまご・一時停止中）は歩かず、その場でじっとする
    pub can_move: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { scale: 1.0, speed_mult: 1.0, can_move: true }
    }
}

const WALK_SPEED: f64 = 60.0; // 論理px/秒
const CLIMB_SPEED: f64 = 120.0; // 壁よじ登りの速さ（論理px/秒）
const GRAVITY: f64 = 2200.0; // 論理px/秒^2
const MAX_FALL_SPEED: f64 = 1800.0;
// 1回のジャンプで届く自然な高さ（従来の1400pxから約1/3に抑えたマリオ高さ）。
// これより高いウィンドウへは、側面や画面の端をよじ登って乗る！
const MAX_JUMP_HEIGHT: f64 = 520.0;
const MAX_CLIMB_TARGET_HEIGHT: f64 = 1400.0;
const MAX_JUMP_REACH: f64 = 1600.0; // 横にこれより遠いウィンドウには跳ばない
/// 床にいるとき、次の動きを決めるたびに跳び乗りを試す確率
const JUMP_CHANCE_FLOOR: f64 = 0.25;
/// ウィンドウの上にいるとき、ほかのウィンドウへマリオ風に跳び移る確率
const JUMP_CHANCE_WINDOW: f64 = 0.15;
/// 床にこの秒数いたら、乗れるウィンドウがあれば必ず向かう
const FLOOR_BORED_SEC: f64 = 7.0;
const JUMP_CLEARANCE: f64 = 64.0; // 着地するふちと出発点の高いほうより、これだけ高く放物線の頂点をとる
/// 乗っているウィンドウがこれより速く動いたら、しがみつけずに振り落とされる（論理px/秒）
const SHAKE_OFF_SPEED: f64 = 1500.0;
/// 1フレームを細かく分けて計算するときの、1回分の最大の秒数。
/// フレームの間隔がばらついても、ジャンプの届き方が変わらないようにするため
const SUB_STEP: f64 = 1.0 / 120.0;

/// 今している動き。フロントエンド（DesktopPet.tsx）はこれを見て見た目を変える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Walk,
    Idle,
    /// ウィンドウのふちに腰かけている
    Sit,
    /// 落ちている・跳んでいる途中（上向きの速度でもこれ）
    Fall,
    /// ウィンドウの側面や画面の端をよじ登っている
    Climb,
    /// ユーザーにつかまれている
    Dragged,
}

impl Mode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Mode::Walk => "walk",
            Mode::Idle => "idle",
            Mode::Sit => "sit",
            Mode::Fall => "fall",
            Mode::Climb => "climb",
            Mode::Dragged => "dragged",
        }
    }
}

/// よじ登っている壁の種類
#[derive(Debug, Clone, Copy, PartialEq)]
enum ClimbWall {
    /// ウィンドウの側面（side: -1 = 左壁, 1 = 右壁）
    Window { id: isize, side: i32 },
    /// 画面の左右の端（side: -1 = 左端, 1 = 右端, target_y = 登る目標の y）
    ScreenEdge { side: i32, target_y: f64 },
}

/// ドパる・セロる中の特別な動き。mischief.rs の act を desktop_pet.rs がこれに直して渡す
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// ふだんどおり（歩く・休む・跳び乗る）
    None,
    /// 近くのウィンドウのタイトルバーに乗って、ぴょんぴょん跳ねる
    Bounce,
    /// 床の左右の近いほうのはしまで歩いて、じたばたする
    EdgeFlail,
    /// 近くのウィンドウの上に乗って寝そべる（動かない）
    LieDown,
    /// その場で止まる（のろのろ話す・深呼吸）
    Stay,
}

/// bounce で跳ねる間隔（秒）
const BOUNCE_INTERVAL: f64 = 1.2;
/// bounce の1回の跳ねの強さ（論理px/秒）。クリックのジャンプより小さめ
const BOUNCE_SPEED: f64 = 320.0;
/// edge_flail で、画面のはしからこれだけ内側で止まる（論理px）
const EDGE_INSET: f64 = 24.0;
/// edge_flail で、はしへ向かう速さの倍率（あわてている感じを出す）
const FLAIL_WALK_MULT: f64 = 1.5;

/// どこに立っているか
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Floor,
    /// ウィンドウの上。前のフレームでのそのウィンドウの (left, top) も覚えておき、
    /// ウィンドウが動いた分だけペットも一緒に動かす
    Window { id: isize, last_left: i32, last_top: i32 },
}

/// ペット本体の状態
#[derive(Debug, Clone)]
pub struct Pet {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    /// 向き。1 = 右、-1 = 左
    pub facing: i32,
    pub mode: Mode,
    /// None なら空中
    pub ground: Option<Ground>,
    /// よじ登り中の壁（Mode::Climb のとき Some）
    climb: Option<ClimbWall>,
    /// 今の動き（歩く・休む・座る）を続ける残り秒数
    timer: f64,
    /// つかまれている間の、直前のフレームの位置（投げたときの速さを出すため）
    drag_prev: (f64, f64),
    /// 投げる速さ（つかまれている間に毎フレーム更新）
    drag_v: (f64, f64),
    /// 床にいる時間（長くなったら、ウィンドウに乗りにいく）
    floor_time: f64,
    /// ドパる・セロる中の動き。set_act で変える
    pub act: Act,
    /// bounce の次の跳ねまでの秒数
    act_timer: f64,
    /// edge_flail で向かっている x（キャラの左上）。着いたら None
    target_x: Option<f64>,
    /// edge_flail ではしに着いたか
    at_edge: bool,
    /// つかまれている間に act が変わったら true。準備（ジャンプ・目標 x 決め）は、
    /// 離して地面に降りたあとの step でやる（つかまれたまま跳んだり目標を決めたりしないため）
    act_pending: bool,
    rng: XorShift,
}

impl Pet {
    pub fn new(x: f64, y: f64, w: f64, h: f64, seed: u64) -> Self {
        Self {
            x,
            y,
            w,
            h,
            vx: 0.0,
            vy: 0.0,
            facing: 1,
            mode: Mode::Fall,
            ground: None,
            climb: None,
            timer: 0.0,
            drag_prev: (x, y),
            drag_v: (0.0, 0.0),
            floor_time: 0.0,
            act: Act::None,
            act_timer: 0.0,
            target_x: None,
            at_edge: false,
            act_pending: false,
            rng: XorShift::new(seed),
        }
    }

    fn center_x(&self) -> f64 {
        self.x + self.w / 2.0
    }

    fn feet(&self) -> f64 {
        self.y + self.h
    }

    /// 画面に置く位置（整数に丸める）
    pub fn pos(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }

    // ───────── ドパる・セロるの動き ─────────

    /// 特別な動きを変える。同じ動きのまま毎フレーム呼んでもよい（変わったときだけ準備する）
    pub fn set_act(&mut self, act: Act, world: &World, t: &Tuning) {
        if act == self.act {
            return;
        }
        self.act = act;
        self.target_x = None;
        self.at_edge = false;
        if self.mode == Mode::Dragged {
            // つかまれている間は act だけ覚えておく。ここで jump_to_nearest や目標 x を決めると、
            // 離した場所とずれた目標に向かったり、跳べずに準備が空振りしたりするため
            self.act_pending = true;
            return;
        }
        self.prepare_act(world, t);
    }

    /// act が変わったときの準備（set_act か、離したあとの step から呼ぶ）
    fn prepare_act(&mut self, world: &World, t: &Tuning) {
        self.act_pending = false;
        self.target_x = None;
        self.at_edge = false;
        self.act_timer = BOUNCE_INTERVAL;
        match self.act {
            Act::Bounce => {
                // 床にいたら近くのウィンドウへ。乗れるものが無ければ、その場で跳ねる
                if !matches!(self.ground, Some(Ground::Window { .. })) && self.jump_to_nearest(world, t).is_none() {
                    self.bounce_hop(t);
                }
            }
            Act::EdgeFlail => {
                // 床の左右のうち、近いほうのはしの少し内側をめざす
                let f = world.floor;
                let inset = EDGE_INSET * t.scale;
                let mid = (f.left + f.right) as f64 / 2.0;
                let tx = if self.center_x() < mid {
                    f.left as f64 + inset
                } else {
                    f.right as f64 - self.w - inset
                };
                self.target_x = Some(tx.clamp(f.left as f64, (f.right as f64 - self.w).max(f.left as f64)));
            }
            Act::LieDown => {
                // 乗れるウィンドウが無ければ、今いる場所（床）で寝そべる
                if !matches!(self.ground, Some(Ground::Window { .. })) {
                    let _ = self.jump_to_nearest(world, t);
                }
            }
            Act::Stay => {}
            Act::None => {
                // ふつうに戻る。歩いている途中の向きのまま、少し休んでから動き出す
                if self.mode != Mode::Fall && self.mode != Mode::Dragged {
                    self.start_idle(0.8);
                }
            }
        }
    }

    /// React に送る特別な見た目。"flail"（はしでじたばた）| "lie"（寝そべる）| "bounce"、なければ None
    pub fn act_view(&self) -> Option<&'static str> {
        match self.act {
            Act::EdgeFlail if self.at_edge => Some("flail"),
            Act::LieDown if self.mode != Mode::Fall && self.mode != Mode::Dragged => Some("lie"),
            Act::Bounce => Some("bounce"),
            _ => None,
        }
    }

    /// bounce の小さな跳ね。横には動かないので、同じふちに着地し直す
    fn bounce_hop(&mut self, t: &Tuning) {
        self.vy = -BOUNCE_SPEED * t.scale;
        self.vx = 0.0;
        self.mode = Mode::Fall;
        self.ground = None;
    }

    /// 地面にいるときの、特別な動きの1ステップ
    fn step_act(&mut self, dt: f64, world: &World, t: &Tuning) {
        let on_window = matches!(self.ground, Some(Ground::Window { .. }));
        let rest = if on_window { Mode::Sit } else { Mode::Idle };
        match self.act {
            Act::Bounce => {
                self.mode = Mode::Idle;
                self.act_timer -= dt;
                if self.act_timer <= 0.0 {
                    self.act_timer = BOUNCE_INTERVAL;
                    self.bounce_hop(t);
                }
            }
            Act::EdgeFlail => {
                let Some(tx) = self.target_x else {
                    self.mode = Mode::Idle; // 着いた：その場でじたばた（見た目は React 側）
                    return;
                };
                let dx = tx - self.x;
                let step = WALK_SPEED * t.speed_mult.max(1.0) * FLAIL_WALK_MULT * t.scale * dt;
                if dx.abs() <= step {
                    self.x = tx;
                    self.target_x = None;
                    self.at_edge = true;
                    self.mode = Mode::Idle;
                    return;
                }
                self.facing = if dx > 0.0 { 1 } else { -1 };
                self.x += self.facing as f64 * step;
                self.mode = Mode::Walk;
                // ウィンドウの上にいたら、ふちから降りて床へ向かう（引き返さない）
                if let Some(Ground::Window { id, .. }) = self.ground {
                    if let Some((_, w)) = world.find(id) {
                        let cx = self.center_x();
                        if cx < w.rect.left as f64 || cx >= w.rect.right as f64 {
                            self.start_fall();
                        }
                    }
                }
            }
            Act::LieDown | Act::Stay => self.mode = rest,
            Act::None => {}
        }
    }

    // ───────── つかむ・はなす ─────────

    /// マウスでつかまれた
    pub fn grab(&mut self) {
        self.mode = Mode::Dragged;
        self.ground = None;
        self.climb = None;
        self.vx = 0.0;
        self.vy = 0.0;
        self.drag_prev = (self.x, self.y);
        self.drag_v = (0.0, 0.0);
    }

    /// つかまれたまま (x, y) に動かされた。dt はそのフレームの秒数
    pub fn drag_to(&mut self, x: f64, y: f64, dt: f64) {
        if dt > 0.0 {
            let vx = (x - self.drag_prev.0) / dt;
            let vy = (y - self.drag_prev.1) / dt;
            // 少しなめらかにする（1フレームだけの急な動きで飛んでいかないように）
            self.drag_v = (self.drag_v.0 * 0.5 + vx * 0.5, self.drag_v.1 * 0.5 + vy * 0.5);
        }
        if x > self.x + 0.5 {
            self.facing = 1;
        } else if x < self.x - 0.5 {
            self.facing = -1;
        }
        self.drag_prev = (x, y);
        self.x = x;
        self.y = y;
    }

    /// はなされた。動かしていた勢いのまま投げられて落ちる
    pub fn release(&mut self, t: &Tuning) {
        let cap = 1400.0 * t.scale;
        self.vx = self.drag_v.0.clamp(-cap, cap);
        self.vy = self.drag_v.1.clamp(-cap, cap);
        self.mode = Mode::Fall;
        self.ground = None;
    }

    /// (x, y) に置き直して、そこから落とす（デバッグの「呼び出す」ボタン用）
    pub fn place(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.mode = Mode::Fall;
        self.ground = None;
        self.climb = None;
        self.drag_prev = (x, y);
        self.drag_v = (0.0, 0.0);
    }

    /// クリックされたときの小さなジャンプ
    pub fn hop(&mut self, t: &Tuning) {
        if self.mode == Mode::Dragged {
            return;
        }
        self.vy = -420.0 * t.scale;
        self.vx = 0.0;
        self.mode = Mode::Fall;
        self.ground = None;
        self.climb = None;
    }

    // ───────── 1フレーム進める ─────────

    /// dt 秒ぶん時間を進める。デスクトップ側のループから毎フレーム呼ばれる
    pub fn step(&mut self, dt: f64, world: &World, t: &Tuning) {
        let dt = dt.clamp(0.0, 0.1); // 処理が止まっていても一気にワープしないように
        if self.mode == Mode::Dragged {
            return; // 位置は drag_to で決まる
        }
        // つかまれている間に変わった act の準備は、離して地面に降りてから始める
        // （落ちている途中に近くのウィンドウへ跳ぶと、投げた勢いが消えて不自然なため）
        if self.act_pending && self.mode != Mode::Fall {
            self.prepare_act(world, t);
        }
        // ① 足場（床・ウィンドウ）が動いた・消えた・縮んだのに合わせる。フレームに1回だけ
        if self.mode != Mode::Fall && self.mode != Mode::Climb {
            self.follow_ground(dt, world, t);
        }
        // ② 動きは細かい時間に分けて計算する（重力の計算がフレーム間隔に左右されないように）
        let n = (dt / SUB_STEP).ceil().max(1.0) as usize;
        let sub = dt / n as f64;
        for _ in 0..n {
            match self.mode {
                Mode::Dragged => {}
                Mode::Fall => self.step_fall(sub, world, t),
                Mode::Climb => self.step_climb(sub, world, t),
                _ => self.step_grounded(sub, world, t),
            }
        }
        self.keep_inside(world);
    }

    /// 地面にいるとき、足場の変化についていく
    fn follow_ground(&mut self, dt: f64, world: &World, t: &Tuning) {
        match self.ground {
            Some(Ground::Floor) => {
                // 床の高さが変わった（タスクバーの自動非表示・解像度の変更など）
                let floor_y = world.floor.bottom as f64;
                if self.feet() < floor_y - 1.0 {
                    self.start_fall(); // 床が下がった → 落ちて着地し直す
                } else {
                    self.y = floor_y - self.h;
                }
            }
            Some(Ground::Window { id, last_left, last_top }) => {
                let Some((idx, w)) = world.find(id) else {
                    return self.start_fall(); // 閉じた・最小化された
                };
                let dx = (w.rect.left - last_left) as f64;
                let dy = (w.rect.top - last_top) as f64;
                let speed = (dx * dx + dy * dy).sqrt() / dt.max(0.016);
                if speed > SHAKE_OFF_SPEED * t.scale {
                    // 勢いよく動かされた → 振り落とされる
                    self.start_fall();
                    self.vx = (dx / dt.max(0.016)).clamp(-900.0 * t.scale, 900.0 * t.scale) * 0.5;
                    self.vy = -300.0 * t.scale;
                    return;
                }
                self.x += dx;
                self.y = w.rect.top as f64 - self.h;
                self.ground = Some(Ground::Window { id, last_left: w.rect.left, last_top: w.rect.top });
                let cx = self.center_x();
                // ウィンドウが縮んで足元がなくなった・ほかのウィンドウが上にかぶさった
                if !self.can_stand_on(world, idx, cx) {
                    self.start_fall();
                }
            }
            None => self.start_fall(),
        }
    }

    /// 空中：重力で落ちて、床かウィンドウのふちに着地する
    fn step_fall(&mut self, dt: f64, world: &World, t: &Tuning) {
        let prev_x = self.x;
        let prev_feet = self.feet();
        self.vy = (self.vy + GRAVITY * t.scale * dt).min(MAX_FALL_SPEED * t.scale);
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        // 左右の壁（作業領域のはし）に当たったら跳ね返る
        let min_x = world.floor.left as f64;
        let max_x = world.floor.right as f64 - self.w;
        if self.x < min_x {
            self.x = min_x;
            self.vx = -self.vx * 0.5;
        } else if self.x > max_x {
            self.x = max_x;
            self.vx = -self.vx * 0.5;
        }

        // 落下中・横投げ中にウィンドウの側面へぶつかったらはね返る（上向きジャンプ中はすり抜ける）
        if self.vy > -120.0 * t.scale {
            self.collide_window_sides(prev_x, world, t, true);
        }

        // 下向きに動いているときだけ着地を調べる（跳び上がる途中はすり抜ける）
        if self.vy > 0.0 {
            let new_feet = self.feet();
            let cx = self.center_x();
            // 手前のウィンドウから順に、ふちを足が通り過ぎたかを見る
            for (i, w) in world.windows.iter().enumerate() {
                let top = w.rect.top as f64;
                let crossed = prev_feet <= top && new_feet >= top;
                let on_x = cx >= w.rect.left as f64 && cx < w.rect.right as f64;
                if crossed && on_x && self.can_stand_on(world, i, cx) {
                    self.land_on_window(w, t);
                    return;
                }
            }
        }

        // 床（タスクバーの上）
        let floor_y = world.floor.bottom as f64;
        if self.feet() >= floor_y {
            self.y = floor_y - self.h;
            self.vx = 0.0;
            self.vy = 0.0;
            self.ground = Some(Ground::Floor);
            self.start_idle(0.6);
        }
    }

    /// windows[i] のふちの、横位置 cx に立てるか
    fn can_stand_on(&self, world: &World, i: usize, cx: f64) -> bool {
        let w = &world.windows[i];
        if cx < w.rect.left as f64 || cx >= w.rect.right as f64 {
            return false; // ふちの外
        }
        // ふちの上に立つとペットの頭が画面の上にはみ出す（最大化ウィンドウなど）なら乗らない
        let head = w.rect.top as f64 - self.h;
        head >= world.floor.top as f64 && world.top_visible_at(i, cx)
    }

    fn land_on_window(&mut self, w: &Win, t: &Tuning) {
        self.y = w.rect.top as f64 - self.h;
        self.vx = 0.0;
        self.vy = 0.0;
        self.climb = None;
        self.ground = Some(Ground::Window { id: w.id, last_left: w.rect.left, last_top: w.rect.top });
        if t.can_move {
            // 着地したら、まず少し腰かける
            self.mode = Mode::Sit;
            self.timer = self.rng.range(1.5, 3.5);
        } else {
            self.start_idle(1.0);
        }
    }

    /// ウィンドウの側面をよじ登り始める (side: -1 = 左壁, 1 = 右壁)
    fn start_climb_window(&mut self, w: &Win, side: i32, t: &Tuning) {
        self.mode = Mode::Climb;
        self.ground = None;
        self.vx = 0.0;
        self.vy = 0.0;
        self.floor_time = 0.0;
        self.climb = Some(ClimbWall::Window { id: w.id, side });
        self.x = if side < 0 {
            w.rect.left as f64 - self.w + 8.0 * t.scale
        } else {
            w.rect.right as f64 - 8.0 * t.scale
        };
        // ウィンドウの下端より下にいたら、下端付近につかまらせる
        if self.y > w.rect.bottom as f64 - self.h * 0.5 {
            self.y = (w.rect.bottom as f64 - self.h * 0.5).max(w.rect.top as f64);
        }
        self.facing = if side < 0 { 1 } else { -1 };
    }

    /// 画面の左右の端をよじ登り始める (side: -1 = 左端, 1 = 右端)
    fn start_climb_screen_edge(&mut self, world: &World, side: i32, target_y: f64) {
        self.mode = Mode::Climb;
        self.ground = None;
        self.vx = 0.0;
        self.vy = 0.0;
        let clamped_target = target_y.clamp(world.floor.top as f64 + 4.0, self.y);
        self.climb = Some(ClimbWall::ScreenEdge { side, target_y: clamped_target });
        self.x = if side < 0 {
            world.floor.left as f64
        } else {
            world.floor.right as f64 - self.w
        };
        self.facing = if side < 0 { -1 } else { 1 };
    }

    /// よじ登り中の1サブステップ
    fn step_climb(&mut self, dt: f64, world: &World, t: &Tuning) {
        if !t.can_move || self.act != Act::None {
            self.start_fall();
            return;
        }
        let Some(wall) = self.climb else {
            self.start_fall();
            return;
        };
        let dy = CLIMB_SPEED * t.speed_mult * t.scale * dt;
        match wall {
            ClimbWall::Window { id, side } => {
                let Some((_, w)) = world.find(id) else {
                    self.start_fall();
                    return;
                };
                self.x = if side < 0 {
                    w.rect.left as f64 - self.w + 8.0 * t.scale
                } else {
                    w.rect.right as f64 - 8.0 * t.scale
                };
                self.facing = if side < 0 { 1 } else { -1 };
                self.y -= dy;

                // タイトルバーの上端まで登りきったら、ぽこっと上に乗る！
                if self.feet() <= w.rect.top as f64 + 6.0 * t.scale {
                    let target_x = if side < 0 {
                        w.rect.left as f64 + 6.0 * t.scale
                    } else {
                        w.rect.right as f64 - self.w - 6.0 * t.scale
                    };
                    self.x = target_x.clamp(
                        world.floor.left as f64,
                        (world.floor.right as f64 - self.w).max(world.floor.left as f64),
                    );
                    self.land_on_window(w, t);
                }
            }
            ClimbWall::ScreenEdge { side, target_y } => {
                self.x = if side < 0 {
                    world.floor.left as f64
                } else {
                    world.floor.right as f64 - self.w
                };
                self.facing = if side < 0 { -1 } else { 1 };
                self.y -= dy;

                if self.y <= target_y.max(world.floor.top as f64) {
                    self.climb = None;
                    // 登りきった高さから届くウィンドウがあればマリオ風に飛び乗る
                    if self.try_jump_only(world, t) {
                        return;
                    }
                    // なければ壁からふわっと飛び降りる
                    self.start_fall();
                    self.vx = -side as f64 * 150.0 * t.scale;
                    self.vy = -220.0 * t.scale;
                    self.facing = -side;
                }
            }
        }
    }

    /// 地面（床かウィンドウの上）にいるとき。足場の変化は follow_ground が先に済ませている
    fn step_grounded(&mut self, dt: f64, world: &World, t: &Tuning) {
        // ドパる・セロる中は、ふだんの「歩く・休む・跳び乗る」をしない
        if self.act != Act::None && t.can_move {
            self.floor_time = 0.0;
            return self.step_act(dt, world, t);
        }
        if !t.can_move {
            self.mode = if matches!(self.ground, Some(Ground::Window { .. })) { Mode::Sit } else { Mode::Idle };
            return;
        }

        // 床にいる時間を数える（ウィンドウの上にいるときは 0 に戻す）
        if matches!(self.ground, Some(Ground::Floor)) {
            self.floor_time += dt;
        } else {
            self.floor_time = 0.0;
        }

        // 今の動きを続ける
        self.timer -= dt;
        if self.mode == Mode::Walk {
            let prev_x = self.x;
            self.x += self.facing as f64 * WALK_SPEED * t.speed_mult * t.scale * dt;
            if self.collide_window_sides(prev_x, world, t, false) && self.mode == Mode::Fall {
                return;
            }
            self.check_edges(world, t);
            if self.mode == Mode::Fall {
                return;
            }
        }

        // 時間が来たら次の動きを決める
        if self.timer <= 0.0 {
            self.choose_next(world, t);
        }
    }

    /// ウィンドウの側面（左右の壁）との当たり判定。
    /// 横からぶつかったとき：
    /// - 落下/投げ中 (falling = true): 側面で跳ね返る
    /// - 歩行中 (falling = false): 乗れるウィンドウならマリオ風に飛び乗るか、引き返す
    fn collide_window_sides(&mut self, prev_x: f64, world: &World, t: &Tuning, falling: bool) -> bool {
        let current_id = match self.ground {
            Some(Ground::Window { id, .. }) => Some(id),
            _ => None,
        };
        let body_top = self.y + 12.0 * t.scale;
        let body_bottom = self.feet() - 18.0 * t.scale;
        if body_bottom <= body_top {
            return false;
        }
        let eps = 2.0 * t.scale;

        for (i, w) in world.windows.iter().enumerate() {
            if Some(w.id) == current_id {
                continue;
            }
            let w_top = w.rect.top as f64;
            let w_bottom = w.rect.bottom as f64;
            if body_bottom <= w_top || body_top >= w_bottom {
                continue;
            }
            let w_left = w.rect.left as f64;
            let w_right = w.rect.right as f64;

            // 右へ動いてウィンドウの左壁に当たった
            let hit_left = prev_x + self.w <= w_left + eps && self.x + self.w > w_left;
            // 左へ動いてウィンドウの右壁に当たった
            let hit_right = prev_x >= w_right - eps && self.x < w_right;

            if hit_left || hit_right {
                if hit_left {
                    self.x = w_left - self.w;
                } else {
                    self.x = w_right;
                }

                if falling {
                    let speed = self.vx.abs() * 0.55;
                    self.vx = if hit_left { -speed } else { speed };
                    self.facing = if hit_left { -1 } else { 1 };
                } else {
                    // 歩いて壁に当たった：上へ乗れるなら、届かない高さはよじ登り、届く高さはたまにジャンプorよじ登り
                    let rise = self.feet() - w_top;
                    if rise > 0.0
                        && rise <= MAX_CLIMB_TARGET_HEIGHT * t.scale
                        && self.landing_x(world, i).is_some()
                    {
                        let side = if hit_left { -1 } else { 1 };
                        if rise <= MAX_JUMP_HEIGHT * t.scale && self.rng.chance(0.20) {
                            if let Some(tx) = self.landing_x(world, i) {
                                self.jump_to(tx, w_top, t);
                                return true;
                            }
                        } else if self.rng.chance(if rise > MAX_JUMP_HEIGHT * t.scale { 0.65 } else { 0.45 }) {
                            self.start_climb_window(w, side, t);
                            return true;
                        }
                    }
                    self.facing = if hit_left { -1 } else { 1 };
                }
                return true;
            }
        }
        false
    }

    /// 歩いていて、足場のはしに来たときの処理
    fn check_edges(&mut self, world: &World, t: &Tuning) {
        match self.ground {
            Some(Ground::Floor) => {
                let min_x = world.floor.left as f64;
                let max_x = world.floor.right as f64 - self.w;
                if self.x <= min_x {
                    self.x = min_x;
                    if self.rng.chance(0.25) {
                        let target_y = (self.y - self.rng.range(180.0, 420.0) * t.scale).max(world.floor.top as f64 + 40.0);
                        self.start_climb_screen_edge(world, -1, target_y);
                        return;
                    }
                    self.facing = 1;
                } else if self.x >= max_x {
                    self.x = max_x;
                    if self.rng.chance(0.25) {
                        let target_y = (self.y - self.rng.range(180.0, 420.0) * t.scale).max(world.floor.top as f64 + 40.0);
                        self.start_climb_screen_edge(world, 1, target_y);
                        return;
                    }
                    self.facing = -1;
                }
            }
            Some(Ground::Window { id, .. }) => {
                let Some((_, w)) = world.find(id) else { return };
                let cx = self.center_x();
                let off_left = cx < w.rect.left as f64;
                let off_right = cx >= w.rect.right as f64;
                if off_left || off_right {
                    // マリオ風に、ウィンドウの端から隣のウィンドウへ飛び移れるならたまにジャンプ
                    if self.rng.chance(0.20) && self.try_jump(world, t) {
                        return;
                    }
                    if self.rng.chance(0.55) {
                        // 引き返す
                        self.facing = if off_left { 1 } else { -1 };
                        self.x = if off_left {
                            w.rect.left as f64 - self.w / 2.0
                        } else {
                            w.rect.right as f64 - 1.0 - self.w / 2.0
                        };
                    } else {
                        // そのまま歩いて落ちる
                        self.start_fall();
                        self.vx = self.facing as f64 * 80.0 * t.scale;
                    }
                }
            }
            None => {}
        }
    }

    /// 次に何をするかをランダムに決める
    fn choose_next(&mut self, world: &World, t: &Tuning) {
        let on_window = matches!(self.ground, Some(Ground::Window { .. }));
        // 床では高い確率で、床に飽きたら必ず、乗れるウィンドウを探して跳ぶ
        let chance = if on_window { JUMP_CHANCE_WINDOW } else { JUMP_CHANCE_FLOOR };
        let bored = !on_window && self.floor_time >= FLOOR_BORED_SEC;
        if (bored || self.rng.chance(chance)) && self.try_jump(world, t) {
            return;
        }
        let r = self.rng.next_f64();
        if on_window && r < 0.35 {
            self.mode = Mode::Sit;
            self.timer = self.rng.range(3.0, 8.0);
        } else if r < 0.55 {
            let secs = self.rng.range(1.5, 4.0);
            self.start_idle(secs);
        } else {
            self.mode = Mode::Walk;
            self.facing = if self.rng.chance(0.5) { 1 } else { -1 };
            self.timer = self.rng.range(2.0, 6.0);
        }
    }

    /// windows[i] のふちで、今いる画面の中に立てる横位置（キャラの中心）を探す。
    /// 今の位置の真上をいちばんに試し、だめなら真ん中・左はし・右はしを試す
    fn landing_x(&self, world: &World, i: usize) -> Option<f64> {
        let r = world.windows[i].rect;
        let half = self.w / 2.0;
        let lo = (r.left as f64 + half).max(world.floor.left as f64 + half);
        let hi = (r.right as f64 - half).min(world.floor.right as f64 - half);
        if hi < lo {
            return None; // 狭すぎる・今いる画面の外
        }
        let mid = (r.left + r.right) as f64 / 2.0;
        [self.center_x().clamp(lo, hi), mid.clamp(lo, hi), lo, hi]
            .into_iter()
            .find(|&x| self.can_stand_on(world, i, x))
    }

    /// 乗れる理由・乗れない理由（デバッグのログ用）
    pub fn explain(&self, world: &World, i: usize) -> &'static str {
        let w = &world.windows[i];
        if matches!(self.ground, Some(Ground::Window { id, .. }) if id == w.id) {
            return "いま乗っている";
        }
        let r = w.rect;
        if r.right as f64 <= world.floor.left as f64 || r.left as f64 >= world.floor.right as f64 {
            return "別の画面にある";
        }
        if (r.top as f64 - self.h) < world.floor.top as f64 {
            return "上すぎる（最大化など。乗ると頭が画面からはみ出す）";
        }
        if r.top >= world.floor.bottom {
            return "画面の下にはみ出している";
        }
        if self.landing_x(world, i).is_none() {
            return "ほかのウィンドウに隠れている・狭い";
        }
        "乗れる"
    }

    /// 近くの別のウィンドウのふちへ跳ぶ（控えめジャンプ MAX_JUMP_HEIGHT 以内）。跳べたら true
    fn try_jump_only(&mut self, world: &World, t: &Tuning) -> bool {
        let feet = self.feet();
        let cx = self.center_x();
        let current = match self.ground {
            Some(Ground::Window { id, .. }) => Some(id),
            _ => None,
        };
        let mut targets: Vec<(usize, f64)> = Vec::new();
        for (i, w) in world.windows.iter().enumerate() {
            if Some(w.id) == current {
                continue;
            }
            let rise = feet - w.rect.top as f64;
            if rise > MAX_JUMP_HEIGHT * t.scale || rise < -MAX_CLIMB_TARGET_HEIGHT * t.scale {
                continue; // 1回のジャンプでは高すぎる
            }
            // 床からは上にあるウィンドウのみ（床より下には跳べない）
            if current.is_none() && self.mode != Mode::Climb && rise <= 10.0 * t.scale {
                continue;
            }
            let Some(base) = self.landing_x(world, i) else { continue };
            let jitter = self.rng.range(-60.0, 60.0) * t.scale;
            let tx = if self.can_stand_on(world, i, base + jitter) { base + jitter } else { base };
            if (tx - cx).abs() > MAX_JUMP_REACH * t.scale {
                continue;
            }
            targets.push((i, tx));
        }
        if targets.is_empty() {
            return false;
        }
        let pick = (self.rng.next_f64() * targets.len() as f64) as usize;
        let (i, tx) = targets[pick.min(targets.len() - 1)];
        let top = world.windows[i].rect.top as f64;
        self.jump_to(tx, top, t);
        true
    }

    /// 近くのウィンドウへ跳ぶ。1回のジャンプで届かない高いウィンドウしか無ければ、
    /// そのウィンドウの側面（または画面端）をよじ登り始める！
    fn try_jump(&mut self, world: &World, t: &Tuning) -> bool {
        if self.try_jump_only(world, t) {
            return true;
        }
        // 届かない高さのウィンドウを探す → 側面か画面端をよじ登る！
        let feet = self.feet();
        let cx = self.center_x();
        let current = match self.ground {
            Some(Ground::Window { id, .. }) => Some(id),
            _ => None,
        };
        let mut high_targets: Vec<usize> = Vec::new();
        for (i, w) in world.windows.iter().enumerate() {
            if Some(w.id) == current {
                continue;
            }
            let rise = feet - w.rect.top as f64;
            if rise <= MAX_JUMP_HEIGHT * t.scale || rise > MAX_CLIMB_TARGET_HEIGHT * t.scale {
                continue;
            }
            if self.landing_x(world, i).is_none() {
                continue;
            }
            high_targets.push(i);
        }
        if high_targets.is_empty() {
            return false;
        }
        let pick = (self.rng.next_f64() * high_targets.len() as f64) as usize;
        let w = &world.windows[high_targets[pick.min(high_targets.len() - 1)]];
        let dist_l = (cx - w.rect.left as f64).abs();
        let dist_r = (cx - w.rect.right as f64).abs();
        let side = if dist_l <= dist_r { -1 } else { 1 };
        self.start_climb_window(w, side, t);
        true
    }

    /// (tx, top) のふちへマリオ風の放物線で跳ぶ。
    /// 出発点と着地点の高いほうより JUMP_CLEARANCE だけ高く頂点をとるため、上・横・下のどれにも綺麗に弧を描いて着地する。
    fn jump_to(&mut self, tx: f64, top: f64, t: &Tuning) {
        let g = GRAVITY * t.scale;
        let clearance = JUMP_CLEARANCE * t.scale;
        let apex_y = self.feet().min(top) - clearance;
        let up = (self.feet() - apex_y).max(24.0 * t.scale);
        let down = (top - apex_y).max(24.0 * t.scale);
        let vy0 = -(2.0 * g * up).sqrt(); // 頂点まで上がる初速
        let t_up = -vy0 / g; // 頂点までの時間
        let t_down = (2.0 * down / g).sqrt(); // 頂点からふちまで落ちる時間
        self.vx = (tx - self.center_x()) / (t_up + t_down);
        self.vy = vy0;
        self.facing = if self.vx >= 0.0 { 1 } else { -1 };
        self.mode = Mode::Fall;
        self.ground = None;
        self.climb = None;
        self.floor_time = 0.0;
    }

    /// デバッグの「近くのウィンドウに乗せる」ボタン用。
    /// 乗れるウィンドウのうちいちばん近いものへマリオ風の放物線で跳ぶ。
    /// 乗りにいったウィンドウの id を返す。乗れるものがなければ None
    pub fn jump_to_nearest(&mut self, world: &World, t: &Tuning) -> Option<isize> {
        if self.mode == Mode::Dragged {
            return None;
        }
        let current = match self.ground {
            Some(Ground::Window { id, .. }) => Some(id),
            _ => None,
        };
        let (cx, feet) = (self.center_x(), self.feet());
        let mut best: Option<(f64, usize, f64)> = None; // (距離, 番号, 着地する横位置)
        for (i, w) in world.windows.iter().enumerate() {
            if Some(w.id) == current {
                continue;
            }
            let Some(tx) = self.landing_x(world, i) else { continue };
            let d = ((tx - cx).powi(2) + (w.rect.top as f64 - feet).powi(2)).sqrt();
            if !matches!(best, Some((bd, _, _)) if bd <= d) {
                best = Some((d, i, tx));
            }
        }
        let (_, i, tx) = best?;
        let top = world.windows[i].rect.top as f64;
        self.jump_to(tx, top, t);
        Some(world.windows[i].id)
    }

    pub fn start_idle(&mut self, secs: f64) {
        self.mode = Mode::Idle;
        self.timer = secs;
    }

    fn start_fall(&mut self) {
        self.mode = Mode::Fall;
        self.ground = None;
        self.climb = None;
        self.vy = self.vy.max(0.0);
    }

    /// 画面（作業領域）の外に出ないようにする
    fn keep_inside(&mut self, world: &World) {
        if self.mode == Mode::Dragged {
            return; // つかんでいる間はユーザーの自由
        }
        let min_x = world.floor.left as f64;
        let max_x = (world.floor.right as f64 - self.w).max(min_x);
        self.x = self.x.clamp(min_x, max_x);
        let max_y = world.floor.bottom as f64 - self.h;
        if self.y > max_y {
            self.y = max_y;
        }
    }
}

/// 小さな乱数（外部クレートなしで、テストで同じ結果を再現できるように）
#[derive(Debug, Clone)]
struct XorShift(u64);

impl XorShift {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// 0.0 以上 1.0 未満
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
    fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }
}

// ───────── テスト（cargo test で動く。Windows でなくても OK） ─────────
#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    fn floor() -> Rect {
        // 1920x1080 の画面で、下 40px がタスクバー
        Rect { left: 0, top: 0, right: 1920, bottom: 1040 }
    }

    fn win(id: isize, left: i32, top: i32, right: i32, bottom: i32) -> Win {
        Win { id, rect: Rect { left, top, right, bottom } }
    }

    fn run(pet: &mut Pet, world: &World, t: &Tuning, frames: usize) {
        for _ in 0..frames {
            pet.step(DT, world, t);
        }
    }

    #[test]
    fn 空中から落ちると床に着地する() {
        let world = World { floor: floor(), windows: vec![] };
        let mut pet = Pet::new(100.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 120);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert_eq!(pet.y + pet.h, 1040.0);
    }

    #[test]
    fn 下にあるウィンドウのタイトルバーに着地する() {
        let world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 120);
        assert!(matches!(pet.ground, Some(Ground::Window { id: 7, .. })));
        assert_eq!(pet.y + pet.h, 500.0);
    }

    #[test]
    fn ほかのウィンドウに隠れたふちには着地しない() {
        // 手前のウィンドウ(1)が、奥のウィンドウ(2)のふちの一部をおおっている。
        // (1)の上端は画面の一番上なので(1)には乗れない
        let world = World {
            floor: floor(),
            windows: vec![win(1, 100, 30, 400, 800), win(2, 0, 500, 1000, 900)],
        };
        // (1)におおわれている場所の真上から落とす → (2)には乗らず床まで落ちる
        // （床に着いて少したつと(2)へ跳び乗りにいくので、着地した直後に調べる）
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 40);
        assert_eq!(pet.ground, Some(Ground::Floor));
        // おおわれていない場所から落とす → (2)に乗る
        let mut pet = Pet::new(600.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 120);
        assert!(matches!(pet.ground, Some(Ground::Window { id: 2, .. })));
    }

    #[test]
    fn 最大化ウィンドウのように上端が画面の一番上なら乗らない() {
        let world = World { floor: floor(), windows: vec![win(3, 0, 0, 1920, 1040)] };
        let mut pet = Pet::new(200.0, -80.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 120);
        assert_eq!(pet.ground, Some(Ground::Floor));
    }

    #[test]
    fn ウィンドウが少し動いたら一緒に動く() {
        let t = Tuning { can_move: false, ..Tuning::default() }; // 歩かないようにして位置だけ見る
        let mut world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        let before = pet.x;
        world.windows[0] = win(7, 30, 520, 830, 920); // 右に30・下に20動いた
        pet.step(DT, &world, &t);
        assert_eq!(pet.x, before + 30.0);
        assert_eq!(pet.y + pet.h, 520.0);
        assert!(matches!(pet.ground, Some(Ground::Window { id: 7, .. })));
    }

    #[test]
    fn ウィンドウをゆっくり引きずっても落ちない() {
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        // 1000px/秒で右へ。フレームの間隔はわざとばらつかせる（Windows のタイマーは粗い）
        let mut left = 0.0;
        for i in 0..20 {
            let dt = if i % 3 == 0 { 0.1 } else { 0.033 };
            left += 1000.0 * dt;
            world.windows[0] = win(7, left as i32, 500, left as i32 + 800, 900);
            pet.step(dt, &world, &t);
            assert!(matches!(pet.ground, Some(Ground::Window { id: 7, .. })), "frame {i}");
        }
    }

    #[test]
    fn ウィンドウの右端が縮んで足元がなくなったら落ちる() {
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(600.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        assert!(matches!(pet.ground, Some(Ground::Window { id: 7, .. })));
        world.windows[0] = win(7, 0, 500, 300, 900);
        run(&mut pet, &world, &t, 120);
        assert_eq!(pet.ground, Some(Ground::Floor));
    }

    #[test]
    fn 床が下がったら落ちて着地し直す() {
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut world = World { floor: floor(), windows: vec![] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        world.floor.bottom = 1080; // タスクバーが隠れた
        run(&mut pet, &world, &t, 60);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert_eq!(pet.y + pet.h, 1080.0);
    }

    #[test]
    fn フレームの間隔がばらついてもジャンプは届く() {
        // 高さ500上のウィンドウ。間隔 0.016〜0.1 秒のどれでも、跳んだら乗れること
        let world = World { floor: floor(), windows: vec![win(9, 100, 540, 1500, 1040)] };
        let t = Tuning::default();
        for &dt in &[0.016, 0.033, 0.047, 0.0625, 0.1] {
            let mut jumps = 0;
            let mut landed = 0;
            for seed in 1..200 {
                let mut pet = Pet::new(600.0, 968.0, 72.0, 72.0, seed);
                pet.ground = Some(Ground::Floor);
                pet.mode = Mode::Idle;
                if !pet.try_jump(&world, &t) {
                    continue;
                }
                jumps += 1;
                for _ in 0..200 {
                    pet.step(dt, &world, &t);
                    if pet.ground.is_some() {
                        break;
                    }
                }
                if matches!(pet.ground, Some(Ground::Window { id: 9, .. })) {
                    landed += 1;
                }
            }
            assert!(jumps > 0);
            assert_eq!(landed, jumps, "dt={dt}");
        }
    }

    #[test]
    fn ほかのモニターのウィンドウには跳ばない() {
        // 今の画面は 0〜1920。ウィンドウは左のモニター（マイナス座標）にある
        let world = World { floor: floor(), windows: vec![win(9, -1500, 800, -100, 1040)] };
        let t = Tuning::default();
        for seed in 1..100 {
            let mut pet = Pet::new(10.0, 968.0, 72.0, 72.0, seed);
            pet.ground = Some(Ground::Floor);
            pet.mode = Mode::Idle;
            assert!(!pet.try_jump(&world, &t));
        }
    }

    #[test]
    fn ウィンドウを勢いよく動かすと振り落とされる() {
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        world.windows[0] = win(7, 300, 500, 1100, 900); // 1フレームで300px
        pet.step(DT, &world, &t);
        assert_eq!(pet.mode, Mode::Fall);
        assert_eq!(pet.ground, None);
    }

    #[test]
    fn ウィンドウが閉じたら落ちて床に着く() {
        let mut world = World { floor: floor(), windows: vec![win(7, 0, 500, 800, 900)] };
        let mut pet = Pet::new(200.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &Tuning::default(), 120);
        world.windows.clear();
        run(&mut pet, &world, &Tuning::default(), 120);
        assert_eq!(pet.ground, Some(Ground::Floor));
    }

    #[test]
    fn 歩き回っても画面の外に出ない() {
        let world = World { floor: floor(), windows: vec![win(7, 300, 600, 900, 1000)] };
        let t = Tuning { speed_mult: 3.0, ..Tuning::default() };
        for seed in 1..20 {
            let mut pet = Pet::new(0.0, 0.0, 72.0, 72.0, seed);
            for _ in 0..3000 {
                pet.step(DT, &world, &t);
                assert!(pet.x >= 0.0 && pet.x + pet.w <= 1920.0, "x={} seed={seed}", pet.x);
                assert!(pet.y + pet.h <= 1040.0);
            }
        }
    }

    #[test]
    fn 床からしばらくすると近くのウィンドウに跳び乗ることがある() {
        let world = World { floor: floor(), windows: vec![win(9, 100, 800, 1500, 1040)] };
        let t = Tuning::default();
        let mut landed = false;
        for seed in 1..30 {
            let mut pet = Pet::new(600.0, 968.0, 72.0, 72.0, seed);
            pet.ground = Some(Ground::Floor);
            pet.mode = Mode::Idle;
            for _ in 0..30 * 60 {
                pet.step(DT, &world, &t);
                if matches!(pet.ground, Some(Ground::Window { id: 9, .. })) {
                    landed = true;
                    break;
                }
            }
            if landed {
                break;
            }
        }
        assert!(landed, "1分以内にウィンドウへ跳び乗らなかった");
    }

    #[test]
    fn つかんで投げると落ちて着地する() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        let mut pet = Pet::new(500.0, 900.0, 72.0, 72.0, 1);
        pet.grab();
        assert_eq!(pet.mode, Mode::Dragged);
        for i in 0..10 {
            pet.drag_to(500.0 + i as f64 * 20.0, 600.0, DT);
            pet.step(DT, &world, &t);
        }
        pet.release(&t);
        assert_eq!(pet.mode, Mode::Fall);
        assert!(pet.vx > 0.0, "右へ動かしていたので右へ飛ぶ");
        run(&mut pet, &world, &t, 300);
        assert_eq!(pet.ground, Some(Ground::Floor));
    }

    #[test]
    fn たまごや一時停止中は歩かない() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut pet = Pet::new(500.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 60);
        let x = pet.x;
        run(&mut pet, &world, &t, 600);
        assert_eq!(pet.x, x);
        assert_eq!(pet.mode, Mode::Idle);
    }

    #[test]
    fn 呼び出すと真ん中から落ちて床に着地する() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        let mut pet = Pet::new(100.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 120);
        pet.grab();
        pet.place(500.0, 300.0);
        assert_eq!(pet.mode, Mode::Fall);
        assert!(pet.ground.is_none());
        run(&mut pet, &world, &t, 120);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert!((pet.y + pet.h - world.floor.bottom as f64).abs() < 1.0);
    }

    #[test]
    fn 床にいると画面の上のほうのウィンドウにも乗りにいく() {
        // ふつうに置いたウィンドウ：タイトルバーは床から 900px 上
        let world = World { floor: floor(), windows: vec![win(3, 400, 140, 1400, 800)] };
        for seed in 1..=10 {
            let mut pet = Pet::new(100.0, 900.0, 72.0, 72.0, seed);
            // 20 秒以内には乗っているはず（床に 6 秒いたら必ず跳ぶ）
            let mut landed = false;
            for _ in 0..600 {
                pet.step(DT, &world, &Tuning::default());
                if matches!(pet.ground, Some(Ground::Window { id: 3, .. })) {
                    landed = true;
                    break;
                }
            }
            assert!(landed, "seed {seed} で乗らなかった");
        }
    }

    #[test]
    fn 近くのウィンドウに乗せるボタンで乗る() {
        let world = World {
            floor: floor(),
            windows: vec![win(4, 1200, 200, 1800, 700), win(5, 100, 600, 700, 900)],
        };
        let t = Tuning::default();
        let mut pet = Pet::new(300.0, 0.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 10); // まだ空中（ウィンドウ5より上）
        // 近いのはウィンドウ5。自分より低いので、ふちの上に置かれて落ちる
        assert_eq!(pet.jump_to_nearest(&world, &t), Some(5));
        assert!(run_until(&mut pet, &world, &t, 60, 5), "ウィンドウ5に乗らなかった");
        // 次はウィンドウ4へ跳ぶ
        assert_eq!(pet.jump_to_nearest(&world, &t), Some(4));
        assert!(run_until(&mut pet, &world, &t, 90, 4), "ウィンドウ4に乗らなかった");
    }

    /// id のウィンドウに乗るまで進める。frames 以内に乗れば true
    fn run_until(pet: &mut Pet, world: &World, t: &Tuning, frames: usize, id: isize) -> bool {
        for _ in 0..frames {
            pet.step(DT, world, t);
            if matches!(pet.ground, Some(Ground::Window { id: g, .. }) if g == id) {
                return true;
            }
        }
        false
    }

    #[test]
    fn 最大化ウィンドウしかないときはボタンを押しても乗らない() {
        let world = World { floor: floor(), windows: vec![win(6, 0, 0, 1920, 1040)] };
        let t = Tuning::default();
        let mut pet = Pet::new(300.0, 900.0, 72.0, 72.0, 1);
        run(&mut pet, &world, &t, 30);
        assert_eq!(pet.jump_to_nearest(&world, &t), None);
        assert_eq!(pet.explain(&world, 0), "上すぎる（最大化など。乗ると頭が画面からはみ出す）");
    }

    // ───────── ドパる・セロるの動き ─────────

    /// 床に立たせたペット
    fn on_floor(x: f64, seed: u64) -> Pet {
        let mut pet = Pet::new(x, 968.0, 72.0, 72.0, seed);
        pet.ground = Some(Ground::Floor);
        pet.mode = Mode::Idle;
        pet
    }

    #[test]
    fn はしでじたばた_近いほうのはしまで歩いて止まる() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        // 左寄りにいる → 左はし
        let mut pet = on_floor(600.0, 1);
        pet.set_act(Act::EdgeFlail, &world, &t);
        assert_eq!(pet.act_view(), None, "着くまでは じたばた しない");
        run(&mut pet, &world, &t, 30 * 10);
        assert_eq!(pet.x, 24.0);
        assert_eq!(pet.act_view(), Some("flail"));
        // 着いたら動かない
        run(&mut pet, &world, &t, 60);
        assert_eq!(pet.x, 24.0);
        // 右寄りにいる → 右はし
        let mut pet = on_floor(1500.0, 2);
        pet.set_act(Act::EdgeFlail, &world, &t);
        run(&mut pet, &world, &t, 30 * 10);
        assert_eq!(pet.x, 1920.0 - 72.0 - 24.0);
        assert_eq!(pet.facing, 1);
    }

    #[test]
    fn はしでじたばた_ウィンドウの上からでも床のはしへ行く() {
        let world = World { floor: floor(), windows: vec![win(7, 200, 500, 900, 900)] };
        let t = Tuning::default();
        let mut pet = Pet::new(500.0, 0.0, 72.0, 72.0, 3);
        assert!(run_until(&mut pet, &world, &t, 120, 7));
        pet.set_act(Act::EdgeFlail, &world, &t);
        run(&mut pet, &world, &t, 30 * 15);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert_eq!(pet.x, 24.0);
    }

    #[test]
    fn ぴょんぴょん_近くのウィンドウに乗って跳ね続ける() {
        let world = World { floor: floor(), windows: vec![win(5, 100, 600, 900, 900)] };
        let t = Tuning::default();
        let mut pet = on_floor(400.0, 4);
        pet.set_act(Act::Bounce, &world, &t);
        assert!(run_until(&mut pet, &world, &t, 90, 5), "ウィンドウに乗らなかった");
        let x = pet.x;
        // 3秒のあいだに、跳ねて（空中に出て）同じウィンドウに戻る
        let mut hopped = false;
        for _ in 0..90 {
            pet.step(DT, &world, &t);
            if pet.mode == Mode::Fall {
                hopped = true;
            }
        }
        assert!(hopped, "跳ねなかった");
        assert!(run_until(&mut pet, &world, &t, 60, 5), "同じウィンドウに戻らなかった");
        assert_eq!(pet.x, x, "横には動かない");
        assert_eq!(pet.act_view(), Some("bounce"));
    }

    #[test]
    fn ぴょんぴょん_乗れるウィンドウが無ければその場で跳ねる() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        let mut pet = on_floor(400.0, 5);
        pet.set_act(Act::Bounce, &world, &t);
        assert_eq!(pet.mode, Mode::Fall, "すぐ跳ねる");
        let mut lowest_head = f64::MAX;
        for _ in 0..90 {
            pet.step(DT, &world, &t);
            lowest_head = lowest_head.min(pet.y);
            assert_eq!(pet.x, 400.0);
        }
        assert!(lowest_head < 968.0 - 10.0, "跳ねていない");
    }

    #[test]
    fn 寝そべる_ウィンドウに乗って動かない() {
        let world = World { floor: floor(), windows: vec![win(6, 100, 600, 900, 900)] };
        let t = Tuning { speed_mult: 3.0, ..Tuning::default() };
        let mut pet = on_floor(400.0, 6);
        pet.set_act(Act::LieDown, &world, &t);
        assert!(run_until(&mut pet, &world, &t, 90, 6), "ウィンドウに乗らなかった");
        let x = pet.x;
        for _ in 0..30 * 20 {
            pet.step(DT, &world, &t);
            assert_eq!(pet.x, x);
            assert!(matches!(pet.ground, Some(Ground::Window { id: 6, .. })));
        }
        assert_eq!(pet.act_view(), Some("lie"));
    }

    #[test]
    fn 寝そべる_乗れるウィンドウが無ければ床で寝そべる() {
        let world = World { floor: floor(), windows: vec![win(3, 0, 0, 1920, 1040)] }; // 最大化だけ
        let t = Tuning::default();
        let mut pet = on_floor(400.0, 7);
        pet.set_act(Act::LieDown, &world, &t);
        run(&mut pet, &world, &t, 30 * 20);
        assert_eq!(pet.x, 400.0);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert_eq!(pet.act_view(), Some("lie"));
    }

    #[test]
    fn その場で止まる_そして元に戻ると歩き出す() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning { speed_mult: 2.0, ..Tuning::default() };
        let mut pet = on_floor(800.0, 8);
        pet.set_act(Act::Stay, &world, &t);
        run(&mut pet, &world, &t, 30 * 20);
        assert_eq!(pet.x, 800.0);
        assert_eq!(pet.act_view(), None);
        // 元に戻す → そのうち歩く（床に飽きたら跳び乗りもするが、ウィンドウが無いので歩くだけ）
        pet.set_act(Act::None, &world, &t);
        run(&mut pet, &world, &t, 30 * 20);
        assert_ne!(pet.x, 800.0, "元に戻ったのに動かない");
    }

    #[test]
    fn 同じ動きを何度設定しても準備はやり直さない() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        let mut pet = on_floor(600.0, 9);
        pet.set_act(Act::EdgeFlail, &world, &t);
        run(&mut pet, &world, &t, 30);
        let x = pet.x;
        // desktop_pet.rs は毎フレーム呼ぶ。そのたびに目標を置き直さないこと
        pet.set_act(Act::EdgeFlail, &world, &t);
        pet.step(DT, &world, &t);
        assert!(pet.x < x, "左へ進み続ける");
    }

    #[test]
    fn 一時停止中は特別な動きもしない() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning { can_move: false, ..Tuning::default() };
        let mut pet = on_floor(600.0, 10);
        pet.set_act(Act::EdgeFlail, &world, &t);
        run(&mut pet, &world, &t, 30 * 5);
        assert_eq!(pet.x, 600.0);
    }

    #[test]
    fn つかまれている間に動きが変わっても準備は離してから() {
        let world = World { floor: floor(), windows: vec![] };
        let t = Tuning::default();
        // 左寄りでつかむ → つかんだまま はしでじたばた が始まる
        let mut pet = on_floor(600.0, 11);
        pet.grab();
        pet.set_act(Act::EdgeFlail, &world, &t);
        assert_eq!(pet.mode, Mode::Dragged, "つかまれたまま");
        assert_eq!(pet.act, Act::EdgeFlail, "act は変わる");
        assert_eq!(pet.target_x, None, "目標はまだ決めない");
        // 右寄りまで運んでから離す → 目標は離した場所から決まるので、右はしへ行く
        for i in 0..10 {
            pet.drag_to(600.0 + i as f64 * 100.0, 900.0, DT);
            pet.step(DT, &world, &t);
        }
        assert_eq!(pet.mode, Mode::Dragged);
        pet.drag_to(1500.0, 900.0, DT);
        pet.drag_to(1500.0, 900.0, DT); // 勢いを消してから離す
        pet.release(&t);
        run(&mut pet, &world, &t, 30 * 15);
        assert_eq!(pet.ground, Some(Ground::Floor));
        assert_eq!(pet.x, 1920.0 - 72.0 - 24.0, "離した場所に近い右はしへ行く");
        assert_eq!(pet.act_view(), Some("flail"));
    }

    #[test]
    fn つかまれている間にぴょんぴょんになっても跳ばない() {
        let world = World { floor: floor(), windows: vec![win(5, 100, 600, 900, 900)] };
        let t = Tuning::default();
        let mut pet = on_floor(400.0, 12);
        pet.grab();
        pet.set_act(Act::Bounce, &world, &t);
        assert_eq!(pet.mode, Mode::Dragged, "つかまれたまま跳ばない");
        for _ in 0..5 {
            pet.drag_to(400.0, 968.0, DT);
            pet.step(DT, &world, &t);
        }
        assert_eq!(pet.mode, Mode::Dragged);
        pet.release(&t);
        // 離したあと床に降りてから、近くのウィンドウへ乗りにいく
        assert!(run_until(&mut pet, &world, &t, 120, 5), "離したあとにウィンドウへ乗らなかった");
    }
}
