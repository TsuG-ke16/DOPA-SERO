// YouTube でのドパる・セロる（速くする / 次の動画へ / 数秒とばす / ゆっくり＋モノクロ）の「いつ予告するか」だけを決めるファイル。
//
// ここでは DOM もタイマーも chrome.* も触らない。毎秒 content.js から
//   - state  : このファイルの createState() で作った入れもの（視聴秒数など。tick などが書きかえる）
//   - data   : アプリの /status の中身（つながっていなければ null）
//   - env    : ページの様子 { visible, playing, currentRate, remainingSec, isShorts, isWatch, isHome, mono }
//   - now    : 秒（Date.now() / 1000 など。ふえていけば何でもよい）
// を受け取って、「予告を始める種類」か null を返す。
// 乱数も引数で受け取るので、Node の `node --test youtube-extension/test/` で同じ結果をくり返し確かめられる。
//
// 決まりごと（アプリの mischief.rs と同じ考え方）：
//   - 種類ごとに「YouTube を見ている秒数」を数える。タブが見えていて動画が再生中の間だけふえる
//   - 目標の秒数 = 設定の間隔（every_sec 秒）。2分以上の間隔だけ × 0.7〜1.3 の乱数でばらつかせる
//     （短い間隔は撮影などで「ちょうど N 秒ごと」にしたいので、ばらつかせない）。届いたら予告の候補
//   - 出してはいけない間は、届いていても待つ（届いた状態はそのまま持っておく）
//   - 予告のあと、やった・「やめて」で止めた、どちらでもその種類の秒数を 0 にもどして目標を引き直す
(function () {
  "use strict";

  const KINDS = ["speed", "skip", "seek", "calm"];

  /** 間隔の下限・上限（秒）。アプリの mischief.rs の YT_EVERY_MIN / YT_EVERY_MAX と同じ */
  const EVERY_MIN = 10;
  const EVERY_MAX = 3600;

  /** この秒数以上の間隔のときだけ、目標をばらつかせる */
  const JITTER_FROM_SEC = 120;

  /**
   * 前のちょっかいが終わってから、次を始めてよいまでの秒数（いちばん長くて）。
   * 種類ごとの間隔のほうが短いときは、その間隔まで（撮影用に10秒ごとにしたときに止まらないように）
   */
  const COOLDOWN_SEC = 60;

  /** 予告してから実行するまでの秒数 */
  const NOTICE_SEC = 3;

  /** 何も保存されていないときの値。アプリの mischief.rs の YoutubeSettings::default と同じ */
  const DEFAULTS = {
    enabled: true,
    any_look: false,
    speed: { on: true, every_sec: 600, rate: 2, revert_sec: 60 },
    skip: { on: true, every_sec: 600, scope: "shorts" },
    seek: { on: true, every_sec: 600, seconds: 5 },
    calm: { on: true, every_sec: 600, rate: 0.75, mono: true, revert_sec: 60 },
  };

  /** 速さ（倍率）の範囲。アプリの mischief.rs の YT_SPEED_MIN〜MAX / YT_CALM_MIN〜MAX と同じ */
  const SPEED_MIN = 1.05;
  const SPEED_MAX = 4;
  const CALM_MIN = 0.25;
  const CALM_MAX = 1;

  /** 小数第2位までに丸めて min〜max の間なら、その値。違えば既定値 */
  function pickRate(v, min, max, fallback) {
    if (typeof v !== "number" || !Number.isFinite(v)) return fallback;
    const r = Math.round(v * 100) / 100;
    return r >= min - 1e-9 && r <= max + 1e-9 ? r : fallback;
  }

  /** min〜max の整数（zeroOk なら 0 も）。違えば既定値 */
  function pickInt(v, min, max, fallback, zeroOk = false) {
    if (typeof v !== "number" || !Number.isInteger(v)) return fallback;
    if (zeroOk && v === 0) return 0;
    return v >= min && v <= max ? v : fallback;
  }

  function pickStr(v, choices, fallback) {
    return choices.includes(v) ? v : fallback;
  }

  function pickBool(v, fallback) {
    return typeof v === "boolean" ? v : fallback;
  }

  /**
   * status の mischief.youtube を、値がそろった形にして返す。
   * 変な値は既定値にする（アプリ側でもはじいているが、念のため）。
   * youtube が入っていない（この機能より前のアプリ）ときは null。勝手には動かさない
   */
  function readSettings(data) {
    const y = data && data.mischief && data.mischief.youtube;
    if (!y || typeof y !== "object") return null;
    const s = y.speed || {};
    const k = y.skip || {};
    const j = y.seek || {};
    const c = y.calm || {};
    const D = DEFAULTS;
    const every = (o, d) => pickInt(o.every_sec, EVERY_MIN, EVERY_MAX, d.every_sec);
    const revert = (o, d) => pickInt(o.revert_sec, 5, 3600, d.revert_sec, true);
    return {
      enabled: pickBool(y.enabled, D.enabled),
      any_look: pickBool(y.any_look, D.any_look),
      speed: {
        on: pickBool(s.on, D.speed.on),
        every_sec: every(s, D.speed),
        rate: pickRate(s.rate, SPEED_MIN, SPEED_MAX, D.speed.rate),
        revert_sec: revert(s, D.speed),
      },
      skip: {
        on: pickBool(k.on, D.skip.on),
        every_sec: every(k, D.skip),
        scope: pickStr(k.scope, ["shorts", "all"], D.skip.scope),
      },
      seek: {
        on: pickBool(j.on, D.seek.on),
        every_sec: every(j, D.seek),
        seconds: pickInt(j.seconds, 1, 120, D.seek.seconds),
      },
      calm: {
        on: pickBool(c.on, D.calm.on),
        every_sec: every(c, D.calm),
        rate: pickRate(c.rate, CALM_MIN, CALM_MAX, D.calm.rate),
        mono: pickBool(c.mono, D.calm.mono),
        revert_sec: revert(c, D.calm),
      },
    };
  }

  /** 0〜1 の乱数から、目標の倍率 0.7〜1.3 を作る */
  function drawFactor(r) {
    const x = Math.min(1, Math.max(0, Number(r) || 0));
    return 0.7 + 0.6 * x;
  }

  /**
   * 目標の秒数。倍率だけを持っておき、間隔はそのときの設定から読む
   * （設定で間隔を変えたら、引き直さなくてもすぐ効くように）。短い間隔はばらつかせない
   */
  function targetSec(state, kind, everySec) {
    return everySec >= JITTER_FROM_SEC ? everySec * state.factor[kind] : everySec;
  }

  /** その種類を始める前に、前のちょっかいから空ける秒数 */
  function gapSec(everySec) {
    return Math.min(COOLDOWN_SEC, everySec);
  }

  /** rnd は 0〜1 を返す関数（ふだんは Math.random） */
  function createState(rnd) {
    const factor = {};
    const watched = {};
    for (const k of KINDS) {
      factor[k] = drawFactor(rnd());
      watched[k] = 0;
    }
    return {
      watched,
      factor,
      /** 予告中・実行中の種類（無ければ null） */
      busy: null,
      /** 前のちょっかいが終わった時刻（まだ無ければ null） */
      lastEndAt: null,
      /** 前に tick した時刻（1回目は null） */
      lastTickAt: null,
    };
  }

  /** ドパ寄り・セロ寄りのどちらのときに出す種類か */
  function sideOf(kind) {
    return kind === "calm" ? "sero" : "dopa";
  }

  /**
   * 設定の上でその種類がオンか（アプリとつながっていて、飼っていて、全体・YouTube・その種類がオン）。
   * オフの間は視聴秒数も数えない。オフの間にたまって、オンにした直後にいきなり出るのを防ぐため
   * （アプリのゲージが「飼う前・全体オフの間は減らさない」のと同じ）
   */
  function kindEnabled(kind, data) {
    if (!data || !data.adopted) return false;
    if (!data.mischief || !data.mischief.enabled) return false;
    const yt = readSettings(data);
    return Boolean(yt && yt.enabled && yt[kind].on);
  }

  /**
   * いまその種類を出してよい様子か（視聴秒数・クールダウン・ほかの予告中かは見ない）。
   * 予告の途中でもこれを見て、だめになったら静かにやめる
   */
  function allowed(kind, data, env) {
    if (!kindEnabled(kind, data)) return false;
    const focus = data.focus;
    if (focus && focus.active && !focus.paused) return false;
    if (!env || !env.visible) return false;
    const yt = readSettings(data);
    // 見た目に関係なく出す設定でなければ、ドパの種類はドパ寄り・セロの種類はセロ寄りのときだけ
    if (!yt.any_look && data.alignment !== sideOf(kind)) return false;
    const rate = typeof env.currentRate === "number" ? env.currentRate : 1;
    if (kind === "speed") {
      // もう設定の倍率以上で見ているなら、速くしても意味がない
      return Boolean(env.playing) && rate < yt.speed.rate - 1e-6;
    }
    if (kind === "calm") {
      if (!env.playing) return false;
      const slows = yt.calm.rate < 1 && rate > yt.calm.rate + 1e-6;
      const grays = yt.calm.mono && !env.mono;
      // 「変えない」＋白黒オフ、またはもう遅くて白黒になっているなら、やることがない
      return slows || grays;
    }
    if (kind === "seek") {
      // 残りが飛ばす秒数より短い（終わりかけ・長さが分からない）なら出さない
      const left = typeof env.remainingSec === "number" ? env.remainingSec : 0;
      return Boolean(env.playing) && left > yt.seek.seconds + 1;
    }
    // skip：Shorts だけ、または Shorts・ふつうの動画・ホーム
    if (yt.skip.scope === "shorts") return Boolean(env.isShorts);
    return Boolean(env.isShorts || env.isWatch || env.isHome);
  }

  /**
   * 毎秒呼ぶ。視聴秒数をふやし、予告を始める種類（"speed" | "skip" | "seek" | "calm"）か null を返す。
   * 返した種類は、content.js が予告を始めるときに begin() で「予告中」にする
   */
  function tick(state, data, env, now) {
    // 呼ぶ間隔がばらついても、1回で数えるのは2秒まで（スリープ明けなどで一気にふえないように）
    const dt = state.lastTickAt === null ? 0 : Math.min(2, Math.max(0, now - state.lastTickAt));
    state.lastTickAt = now;

    const watching = Boolean(env && env.visible && env.playing);
    for (const k of KINDS) {
      if (watching && kindEnabled(k, data)) state.watched[k] += dt;
    }

    if (state.busy) return null;
    const yt = readSettings(data);
    if (!yt) return null;
    for (const k of KINDS) {
      const every = yt[k].every_sec;
      if (state.watched[k] < targetSec(state, k, every)) continue;
      if (state.lastEndAt !== null && now - state.lastEndAt < gapSec(every)) continue;
      if (allowed(k, data, env)) return k;
    }
    return null;
  }

  /** 予告を始めた */
  function begin(state, kind) {
    state.busy = kind;
  }

  /**
   * やり終えた（元にもどすのは待たない）・「やめて」で止めた。
   * その種類の視聴秒数を 0 にして目標を引き直し、ここからクールダウン
   */
  function finish(state, kind, now, rnd) {
    state.busy = null;
    state.lastEndAt = now;
    if (KINDS.includes(kind)) {
      state.watched[kind] = 0;
      state.factor[kind] = drawFactor(rnd());
    }
  }

  /**
   * 予告の途中で出してはいけない様子になった（集中モードが始まった・タブを切りかえた など）。
   * ユーザーは断っていないので、視聴秒数はそのまま。迷惑をかけかけたので、クールダウンは入れる
   */
  function abort(state, now) {
    state.busy = null;
    state.lastEndAt = now;
  }

  /** 「2倍速」「1.25倍速」のような言い方 */
  function rateText(rate) {
    return `${Number(rate)}倍速`;
  }

  /** 予告の文（カウントダウンの数字は content.js が後ろにつける） */
  function noticeText(kind, yt, env) {
    if (kind === "speed") return `⚡ ドパガキが動画を${rateText(yt.speed.rate)}にしたがってる…`;
    if (kind === "seek") return `⚡ ドパガキが${yt.seek.seconds}秒とばしたがってる…`;
    if (kind === "skip") {
      return env && env.isShorts
        ? "⚡ ドパガキが次のショートに行きたがってる…"
        : "⚡ ドパガキがおすすめ動画を開きたがってる…";
    }
    const slows = yt.calm.rate < 1;
    if (slows && yt.calm.mono) return `🌿 セロガキが動画を${rateText(yt.calm.rate)}＆白黒にしたがってる…`;
    if (slows) return `🌿 セロガキが動画を${rateText(yt.calm.rate)}にしたがってる…`;
    return "🌿 セロガキが画面を白黒にしたがってる…";
  }

  /** 「やめて」を押したときの返事 */
  function declineText(kind) {
    return sideOf(kind) === "sero" ? "🌿 セロガキ「そっか…じゃあ、またあとでね」" : "⚡ ドパガキ「ちぇー」";
  }

  const api = {
    KINDS,
    EVERY_MIN,
    EVERY_MAX,
    JITTER_FROM_SEC,
    COOLDOWN_SEC,
    NOTICE_SEC,
    DEFAULTS,
    readSettings,
    drawFactor,
    targetSec,
    gapSec,
    createState,
    sideOf,
    kindEnabled,
    allowed,
    tick,
    begin,
    finish,
    abort,
    rateText,
    noticeText,
    declineText,
  };

  globalThis.DopaYtPranks = api;
  if (typeof module !== "undefined") module.exports = api;
})();
