// yt-pranks.js（YouTube のドパる・セロるの「いつ予告するか」）のテスト。
// 依存パッケージなし。リポジトリのいちばん上で `node --test youtube-extension/test/` で動く。
const test = require("node:test");
const assert = require("node:assert/strict");
const P = require("../yt-pranks.js");

/** いつも同じ値を返す乱数（0.5 なら倍率 1.0 で、目標はちょうど間隔の秒数になる） */
const fixed = (v) => () => v;

/** 「出してよい」条件を全部満たした status。テストではここから1つずつ変える */
function makeData(over = {}) {
  const youtube = {
    enabled: true,
    any_look: false,
    speed: { on: true, every_sec: 120, rate: 2, revert_sec: 60 },
    skip: { on: true, every_sec: 120, scope: "shorts" },
    seek: { on: true, every_sec: 120, seconds: 5 },
    calm: { on: true, every_sec: 120, rate: 0.75, mono: true, revert_sec: 60 },
  };
  const d = {
    adopted: true,
    alignment: "dopa",
    focus: { active: false, paused: false },
    mischief: { enabled: true, youtube },
  };
  return Object.assign(d, over);
}

/** タブが見えていて、ふつうの速さで /watch の動画が再生中 */
function makeEnv(over = {}) {
  return Object.assign(
    { visible: true, playing: true, currentRate: 1, remainingSec: 300, isShorts: false, isWatch: true, isHome: false, mono: false },
    over
  );
}

/** 1秒ずつ n 回 tick して、最後に返ってきたもの（null でないものがあれば最初のそれ）を返す */
function run(state, data, env, n, start = 0) {
  let got = null;
  for (let i = 0; i <= n; i++) {
    const r = P.tick(state, data, env, start + i);
    if (r && got === null) got = r;
  }
  return got;
}

test("視聴秒数は、タブが見えていて再生中のときだけふえる", () => {
  const s = P.createState(fixed(0.5));
  const data = makeData();
  P.tick(s, data, makeEnv(), 0);
  P.tick(s, data, makeEnv(), 1);
  assert.equal(s.watched.speed, 1);
  P.tick(s, data, makeEnv({ playing: false }), 2);
  assert.equal(s.watched.speed, 1, "止めているあいだはふえない");
  P.tick(s, data, makeEnv({ visible: false }), 3);
  assert.equal(s.watched.speed, 1, "タブが見えないあいだはふえない");
  P.tick(s, data, makeEnv({ isShorts: true, isWatch: false }), 4);
  assert.equal(s.watched.speed, 2, "Shorts も再生中ならふえる");
  // スリープ明けなどで間があいても、1回で数えるのは2秒まで
  P.tick(s, data, makeEnv(), 100);
  assert.equal(s.watched.speed, 4);
});

test("目標に届くと予告する（届くまでは出さない）", () => {
  const s = P.createState(fixed(0.5)); // 倍率 1.0 → often は 120 秒
  const data = makeData();
  assert.equal(run(s, data, makeEnv(), 119), null);
  assert.equal(P.tick(s, data, makeEnv(), 120), "speed");
});

test("全体オフ・YouTube オフ・種類オフ・飼っていない・つながっていないなら出さない（秒数も数えない）", () => {
  const cases = [
    makeData({ mischief: { enabled: false, youtube: makeData().mischief.youtube } }),
    (() => {
      const d = makeData();
      d.mischief.youtube.enabled = false;
      return d;
    })(),
    (() => {
      const d = makeData();
      d.mischief.youtube.speed.on = false;
      d.mischief.youtube.skip.on = false;
      d.mischief.youtube.seek.on = false;
      return d;
    })(),
    makeData({ adopted: false }),
    null,
    // この機能より前のアプリ（status に youtube が無い）では勝手に動かさない
    makeData({ mischief: { enabled: true } }),
  ];
  for (const data of cases) {
    const s = P.createState(fixed(0.5));
    assert.equal(run(s, data, makeEnv({ isShorts: true }), 300), null, JSON.stringify(data));
    assert.equal(s.watched.speed, 0);
  }
});

test("種類がオフなら、その種類だけ出さない", () => {
  const s = P.createState(fixed(0.5));
  const data = makeData();
  data.mischief.youtube.speed.on = false;
  // skip は Shorts のときだけ。speed がオフなので skip が出る
  assert.equal(run(s, data, makeEnv({ isShorts: true, isWatch: false }), 130), "skip");
  assert.equal(s.watched.speed, 0);
});

test("集中モード中・タブが見えないときは、届いていても待つ（届いた状態は持っておく）", () => {
  const s = P.createState(fixed(0.5));
  const focusing = makeData({ focus: { active: true, paused: false } });
  assert.equal(run(s, focusing, makeEnv(), 200), null);
  assert.ok(s.watched.speed >= 120, "集中中でも、見ている秒数は数える");
  // 集中を一時停止したら出せる
  assert.equal(P.tick(s, makeData({ focus: { active: true, paused: true } }), makeEnv(), 201), "speed");

  const s2 = P.createState(fixed(0.5));
  run(s2, makeData(), makeEnv(), 119);
  // 届いたところでタブを切りかえた
  assert.equal(P.tick(s2, makeData(), makeEnv({ visible: false }), 120), null);
  s2.watched.speed = 500;
  assert.equal(P.tick(s2, makeData(), makeEnv({ visible: false }), 121), null);
  assert.equal(P.tick(s2, makeData(), makeEnv(), 122), "speed", "見えたらすぐ出す");
});

test("ドパ寄りなら speed・skip・seek、セロ寄りなら calm、どちらでもないなら出さない", () => {
  const env = makeEnv({ isShorts: true, isWatch: false });
  const dopa = P.createState(fixed(0.5));
  assert.equal(run(dopa, makeData({ alignment: "dopa" }), env, 130), "speed");

  const sero = P.createState(fixed(0.5));
  assert.equal(run(sero, makeData({ alignment: "sero" }), env, 130), "calm");

  const neutral = P.createState(fixed(0.5));
  assert.equal(run(neutral, makeData({ alignment: "neutral" }), env, 300), null);
  for (const k of ["speed", "skip", "seek"]) assert.equal(P.sideOf(k), "dopa");
});

test("「見た目に関係なく出す」なら、どの見た目でも全部の種類が出せる", () => {
  const env = makeEnv({ isShorts: true, isWatch: false });
  for (const alignment of ["dopa", "sero", "neutral"]) {
    const data = makeData({ alignment });
    data.mischief.youtube.any_look = true;
    for (const k of P.KINDS) assert.equal(P.allowed(k, data, env), true, `${alignment} ${k}`);
  }
});

test("seek は、残りが飛ばす秒数より長く、再生中のときだけ", () => {
  const data = makeData();
  assert.equal(P.allowed("seek", data, makeEnv()), true);
  assert.equal(P.allowed("seek", data, makeEnv({ remainingSec: 6 })), false, "残り6秒で5秒とばすのはぎりぎりなのでやめる");
  assert.equal(P.allowed("seek", data, makeEnv({ remainingSec: 6.5 })), true);
  assert.equal(P.allowed("seek", data, makeEnv({ remainingSec: 0 })), false, "長さが分からない");
  assert.equal(P.allowed("seek", data, makeEnv({ playing: false })), false);
  data.mischief.youtube.seek.seconds = 30;
  assert.equal(P.allowed("seek", data, makeEnv({ remainingSec: 20 })), false);
});

test("撮影用の短い間隔：10秒ならばらつかせず、ちょうど10秒ごとに出せる（前のちょっかいから空けるのも10秒まで）", () => {
  const data = makeData();
  const y = data.mischief.youtube;
  y.speed.on = false;
  y.seek.on = false;
  y.skip.every_sec = 10;
  const env = makeEnv({ isShorts: true, isWatch: false });
  for (const r of [0, 1]) {
    assert.equal(P.targetSec(P.createState(fixed(r)), "skip", 10), 10, "乱数に関係なく10秒");
  }
  const s = P.createState(fixed(0));
  assert.equal(run(s, data, env, 9), null);
  assert.equal(P.tick(s, data, env, 10), "skip");
  P.begin(s, "skip");
  // 予告の3秒（そのあいだは出さない）
  for (const t of [11, 12, 13]) assert.equal(P.tick(s, data, env, t), null);
  P.finish(s, "skip", 13, fixed(0));
  // 終わってから 10 秒見たら、また出る（60秒は待たない）
  assert.equal(run(s, data, env, 8, 14), null);
  assert.equal(P.tick(s, data, env, 23), "skip");
});

test("前のちょっかいが終わってから60秒は出さない", () => {
  const s = P.createState(fixed(0.5));
  const data = makeData();
  const kind = run(s, data, makeEnv(), 120);
  assert.equal(kind, "speed");
  P.begin(s, kind);
  assert.equal(P.tick(s, data, makeEnv(), 121), null, "予告中・実行中はほかを出さない");
  P.finish(s, kind, 121, fixed(0.5));
  // skip は Shorts で、目標に届いている状態にしておく
  s.watched.skip = 1000;
  const shorts = makeEnv({ isShorts: true, isWatch: false });
  assert.equal(P.tick(s, data, shorts, 150), null);
  assert.equal(P.tick(s, data, shorts, 180.9), null);
  assert.equal(P.tick(s, data, shorts, 181), "skip");

  // 静かにやめた（abort）ときもクールダウンは入る。視聴秒数はそのまま
  const s2 = P.createState(fixed(0.5));
  s2.watched.speed = 1000;
  P.begin(s2, "speed");
  P.abort(s2, 10);
  assert.equal(s2.watched.speed, 1000);
  assert.equal(P.tick(s2, data, makeEnv(), 69), null);
  assert.equal(P.tick(s2, data, makeEnv(), 70), "speed");
});

test("speed は、今の速さが設定の倍率以上なら出さない", () => {
  const data = makeData();
  data.mischief.youtube.speed.rate = 1.5;
  const s = P.createState(fixed(0.5));
  s.watched.speed = 1000;
  assert.equal(P.tick(s, data, makeEnv({ currentRate: 1.5 }), 0), null);
  assert.equal(P.tick(s, data, makeEnv({ currentRate: 2 }), 1), null);
  assert.equal(P.tick(s, data, makeEnv({ currentRate: 1.25 }), 2), "speed");
  // 止まっている動画も速くしない
  assert.equal(P.allowed("speed", data, makeEnv({ playing: false })), false);
});

test("calm は、もう遅くて白黒なら出さない。「変えない」＋白黒オフでも出さない", () => {
  const data = makeData({ alignment: "sero" });
  assert.equal(P.allowed("calm", data, makeEnv()), true);
  assert.equal(P.allowed("calm", data, makeEnv({ currentRate: 0.75, mono: true })), false);
  assert.equal(P.allowed("calm", data, makeEnv({ currentRate: 0.75 })), true, "白黒だけならできる");
  data.mischief.youtube.calm.rate = 1;
  data.mischief.youtube.calm.mono = false;
  assert.equal(P.allowed("calm", data, makeEnv()), false);
});

test("skip の場所：Shortsだけ / ふつうの動画も", () => {
  const data = makeData();
  data.mischief.youtube.speed.on = false;
  const shorts = makeEnv({ isShorts: true, isWatch: false });
  const watch = makeEnv({ isWatch: true });
  const home = makeEnv({ isWatch: false, isHome: true, playing: false });
  const search = makeEnv({ isWatch: false });
  assert.equal(P.allowed("skip", data, shorts), true);
  assert.equal(P.allowed("skip", data, watch), false);
  assert.equal(P.allowed("skip", data, home), false);
  data.mischief.youtube.skip.scope = "all";
  assert.equal(P.allowed("skip", data, shorts), true);
  assert.equal(P.allowed("skip", data, watch), true);
  assert.equal(P.allowed("skip", data, home), true, "ホームは再生中でなくてよい");
  assert.equal(P.allowed("skip", data, search), false, "検索結果などでは出さない");
});

test("目標の秒数は 間隔 × 0.7〜1.3（2分以上の間隔のとき）", () => {
  assert.equal(P.drawFactor(0), 0.7);
  assert.ok(Math.abs(P.drawFactor(1) - 1.3) < 1e-9);
  assert.equal(P.drawFactor(0.5), 1);
  // 範囲の外が来ても 0.7〜1.3 におさめる
  assert.equal(P.drawFactor(-3), 0.7);
  assert.ok(Math.abs(P.drawFactor(9) - 1.3) < 1e-9);
  for (let i = 0; i <= 100; i++) {
    const s = P.createState(fixed(i / 100));
    for (const sec of [600, 300, 120]) {
      const t = P.targetSec(s, "speed", sec);
      assert.ok(t >= sec * 0.7 - 1e-9 && t <= sec * 1.3 + 1e-9, `${sec} ${t}`);
    }
    // 2分より短い間隔はばらつかせない
    assert.equal(P.targetSec(s, "speed", 119), 119);
  }
  // 乱数 0 なら 120 秒の間隔は 84 秒で届く
  const s = P.createState(fixed(0));
  assert.equal(run(s, makeData(), makeEnv(), 83), null);
  assert.equal(P.tick(s, makeData(), makeEnv(), 84), "speed");
});

test("やった・「やめて」どちらでも、その種類の秒数を0にして目標を引き直す", () => {
  const s = P.createState(fixed(0.5));
  s.watched.speed = 500;
  s.watched.skip = 300;
  P.begin(s, "speed");
  assert.equal(s.busy, "speed");
  P.finish(s, "speed", 10, fixed(0));
  assert.equal(s.busy, null);
  assert.equal(s.watched.speed, 0);
  assert.equal(s.factor.speed, 0.7, "引き直した");
  assert.equal(s.watched.skip, 300, "ほかの種類はそのまま");
  assert.equal(s.factor.skip, 1);
  assert.equal(s.lastEndAt, 10);
});

test("設定の読みとり：変な値は既定値にする", () => {
  const data = makeData();
  data.mischief.youtube.speed = { on: true, every_sec: 9, rate: 4.5, revert_sec: 4 };
  data.mischief.youtube.skip = { scope: "x", every_sec: 12.5 };
  data.mischief.youtube.seek = { seconds: 121 };
  const y = P.readSettings(data);
  assert.deepEqual(y.speed, { on: true, every_sec: 600, rate: 2, revert_sec: 60 });
  assert.deepEqual(y.skip, { on: true, every_sec: 600, scope: "shorts" });
  assert.deepEqual(y.seek, { on: true, every_sec: 600, seconds: 5 });
  assert.equal(y.any_look, false);
  // 範囲の中なら、そのまま。0 は「戻さない」。数字で入れた中途半端な値も使える（倍率は小数第2位まで）
  data.mischief.youtube.speed = { on: false, every_sec: 45, rate: 2.345, revert_sec: 0 };
  assert.deepEqual(P.readSettings(data).speed, { on: false, every_sec: 45, rate: 2.35, revert_sec: 0 });
  data.mischief.youtube.calm.rate = 0.2;
  assert.equal(P.readSettings(data).calm.rate, 0.75, "0.25 より遅いのは既定値にもどす");
  data.mischief.youtube.calm.rate = 0.3;
  assert.equal(P.readSettings(data).calm.rate, 0.3);
  data.mischief.youtube.calm.rate = 0.75;
  // 少しずれた小数は選択肢に合わせる
  data.mischief.youtube.calm.rate = 0.7500000001;
  assert.equal(P.readSettings(data).calm.rate, 0.75);
  assert.equal(P.readSettings(null), null);
});

test("予告と返事の文", () => {
  const y = P.readSettings(makeData());
  assert.equal(P.noticeText("speed", y, makeEnv()), "⚡ ドパガキが動画を2倍速にしたがってる…");
  assert.equal(P.noticeText("seek", y, makeEnv()), "⚡ ドパガキが5秒とばしたがってる…");
  assert.match(P.noticeText("skip", y, makeEnv({ isShorts: true })), /ショート/);
  assert.match(P.noticeText("skip", y, makeEnv()), /おすすめ/);
  assert.match(P.noticeText("calm", y, makeEnv()), /0\.75倍速＆白黒/);
  y.calm.rate = 1;
  assert.match(P.noticeText("calm", y, makeEnv()), /白黒/);
  assert.match(P.declineText("speed"), /ちぇー/);
  assert.equal(P.sideOf("calm"), "sero");
});
