const POLL_MS = 1000;

// 速くする・次の動画へ・数秒とばす・ゆっくり＋モノクロ（YouTube でのドパる・セロる）。
// いつ予告するかは yt-pranks.js（DopaYtPranks）が決める。ここはページの中で予告を出して、
// 3秒たったら実行し、設定の秒数がたったら元にもどすところを受けもつ。
// やる前に必ずページの中で予告して、「やめて」で止められるようにする（予告なしでは動かさない）。
// 設定ウィンドウの「今すぐ試す」（yt_command の "yt_try:種類"）は、間隔や見た目に関係なく、予告から1回やる。
// 古い Debug 画面のボタン（speed_2x など）から送られたときだけは、予告なしですぐ実行する。
const P = globalThis.DopaYtPranks;
const DOPA_PINK = "#EC4899";
const SERO_GREEN = "#10B981";

let lastHandledCmdId = null;
let toastTimer = null;
/** 最後に読んだ status の中身（つながっていなければ null）。予告の途中で様子を見直すのに使う */
let lastData = null;
/** 視聴秒数などの入れもの（ページを開いているあいだ続く。YouTube はページを移ってもここは消えない） */
const pranks = P.createState(Math.random);
/** いま出している予告 { kind, forced, el, countEl, left, timer }（無ければ null） */
let notice = null;
/**
 * 「今すぐ試す」の待ち { kind, until }。押したときに YouTube のタブが見えていなければ、
 * 10秒のあいだに見えるようになったら始める（アプリの設定ウィンドウから Chrome に切りかえる時間）
 */
let pendingTry = null;
const TRY_WAIT_SEC = 10;
/**
 * 元にもどす予約。speed / calm それぞれ
 * { video, setRate, prevRate, mono, timer }（無ければ null）
 */
const applied = { speed: null, calm: null };

function nowSec() {
  return Date.now() / 1000;
}

function notifyTaskbarPet(message, accent = DOPA_PINK) {
  try {
    chrome.runtime.sendMessage({
      type: "NOTIFY_PET_EVENT",
      message,
      accent,
    });
  } catch (_err) {
    // Ignore when extension reloads
  }
}

/**
 * トーストや予告を入れる場所。YouTube を全画面で見ているときは、body に入れても見えないので、
 * 全画面になっている要素（プレーヤー）の中に入れる
 */
function overlayParent() {
  return document.fullscreenElement || document.body;
}

function showMiniToast(text, accent = DOPA_PINK) {
  // Speak from the taskbar Dopagaki bubble!
  notifyTaskbarPet(text, accent);

  const parent = overlayParent();
  if (!parent) return;
  let el = document.getElementById("dopa-gaki-mini-toast");
  if (!el) {
    el = document.createElement("div");
    el.id = "dopa-gaki-mini-toast";
  }
  if (el.parentNode !== parent) parent.appendChild(el);
  el.textContent = text;
  // セロガキのときは、ふちをみどりにする
  el.classList.toggle("sero", accent === SERO_GREEN);
  el.classList.add("show");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    el.classList.remove("show");
  }, 2800);
}

function getActiveVideo() {
  const videos = Array.from(document.querySelectorAll("video"));
  const playing = videos.find((v) => !v.paused && v.readyState > 0 && v.offsetWidth > 0);
  if (playing) return playing;
  return videos.find((v) => v.readyState > 0) || videos[0] || null;
}

/** yt-pranks.js にわたす「ページの様子」 */
function pageEnv() {
  const video = getActiveVideo();
  const path = location.pathname;
  return {
    visible: document.visibilityState === "visible",
    playing: Boolean(video && !video.paused && !video.ended && video.readyState >= 2),
    currentRate: video ? video.playbackRate : 1,
    // 動画の残りの秒数（長さが分からない・ライブなどは 0 にして、「とばす」を出さない）
    remainingSec: video && Number.isFinite(video.duration) ? Math.max(0, video.duration - video.currentTime) : 0,
    isShorts: path.startsWith("/shorts"),
    isWatch: path.startsWith("/watch"),
    isHome: path === "/",
    mono: document.documentElement.classList.contains("sero-calm-mono"),
  };
}

// ───────── 実行と、元にもどす ─────────

/**
 * 元にもどす。動画の要素がページから外れていたら（ページを移って入れかわった）、速さはさわらない。
 * ユーザーが自分で速さを変えていたら（こちらが設定した速さのままでなければ）、それも残す
 */
function revert(slot, quiet = false) {
  const a = applied[slot];
  if (!a) return;
  applied[slot] = null;
  if (a.timer) clearTimeout(a.timer);
  let changed = false;
  if (a.video && a.setRate !== null && a.video.isConnected && Math.abs(a.video.playbackRate - a.setRate) < 1e-3) {
    a.video.playbackRate = a.prevRate;
    changed = true;
  }
  // 白黒は、こちらが付けたときだけ外す
  const root = document.documentElement;
  if (a.mono && root.classList.contains("sero-calm-mono")) {
    root.classList.remove("sero-calm-mono");
    changed = true;
  }
  if (changed && !quiet) {
    if (slot === "calm") showMiniToast("🌿 セロガキ「もとにもどしといたよ〜」", SERO_GREEN);
    else showMiniToast("⚡ ドパガキ「しょうがないから、速さもどしてやるよ」");
  }
}

/**
 * revert_sec 秒あとに元にもどす予約をする（0 なら戻さない）。
 * 「やり終えた」（onEnd）は元にもどすのを待たずにすぐ知らせる。
 * 待つと、元にもどすまでのあいだ、ほかの種類（次の動画へ など）まで出せなくなるため
 */
function keepForRevert(slot, rec, revertSec, onEnd) {
  if (revertSec > 0) {
    rec.timer = setTimeout(() => revert(slot), revertSec * 1000);
    applied[slot] = rec;
  }
  if (onEnd) onEnd();
}

/** 速くする。前の予約が残っていたら先にだまって元にもどしてから（元の速さを覚えなおすため） */
function runSpeed(yt, onEnd, fromDebug) {
  revert("speed", true);
  const video = getActiveVideo();
  if (!video) {
    if (fromDebug) showMiniToast("⚡ 再生中の動画が見つからないよ！");
    return false;
  }
  const rate = yt.speed.rate;
  const rec = { video, setRate: rate, prevRate: video.playbackRate, mono: false, timer: null };
  video.playbackRate = rate;
  showMiniToast(`⚡ ドパガキが ${P.rateText(rate)} にしたよ！！`);
  keepForRevert("speed", rec, yt.speed.revert_sec, onEnd);
  return true;
}

/** ゆっくり＋モノクロ。速さを「変えない」なら白黒だけ、白黒オフなら速さだけ */
function runCalm(yt, onEnd, fromDebug) {
  revert("calm", true);
  const root = document.documentElement;
  const video = getActiveVideo();
  const rec = { video: null, setRate: null, prevRate: null, mono: false, timer: null };
  if (yt.calm.rate < 1 && video) {
    rec.video = video;
    rec.prevRate = video.playbackRate;
    rec.setRate = yt.calm.rate;
    video.playbackRate = yt.calm.rate;
  }
  if (yt.calm.mono && !root.classList.contains("sero-calm-mono")) {
    root.classList.add("sero-calm-mono");
    rec.mono = true;
  }
  if (rec.setRate === null && !rec.mono) {
    if (fromDebug) showMiniToast("🌿 いまは変えるところがないみたい", SERO_GREEN);
    return false;
  }
  const msg =
    rec.setRate !== null && rec.mono
      ? `🌿 刺激が強いから ${P.rateText(rec.setRate)}＆モノクロ にしといたよ〜`
      : rec.setRate !== null
        ? `🌿 刺激が強いから ${P.rateText(rec.setRate)} にしといたよ〜`
        : "🌿 落ち着くように YouTube をモノクロにしといたよ〜";
  showMiniToast(msg, SERO_GREEN);
  keepForRevert("calm", rec, yt.calm.revert_sec, onEnd);
  return true;
}

/** 数秒先へとばす。終わりの0.5秒手前より先には行かない */
function runSeek(yt, onEnd, fromDebug) {
  const video = getActiveVideo();
  if (!video || !Number.isFinite(video.duration)) {
    if (fromDebug) showMiniToast("⚡ とばせる動画が見つからないよ！");
    return false;
  }
  const sec = yt.seek.seconds;
  video.currentTime = Math.min(Math.max(0, video.duration - 0.5), video.currentTime + sec);
  showMiniToast(`⚡ ドパガキが ${sec}秒 とばしたよ！！`);
  if (onEnd) onEnd();
  return true;
}

/**
 * 次の動画へ。「Shortsだけ」の設定なら、Shorts 以外ではおすすめを開かない。
 * 「今すぐ試す」（tryRun）でも場所の設定は守り、Shorts を開いてね、と知らせる（古い Debug のボタンは別）
 */
function runSkip(yt, onEnd, fromDebug, tryRun = false) {
  if (yt.skip.scope === "shorts" && !isShortsPage()) {
    if (tryRun) {
      showMiniToast("⚡ 「Shortsだけ」の設定だから、Shorts を開いて試してね");
      return false;
    }
    if (!fromDebug) return false;
  }
  const ok = triggerScrollOrRecommend(fromDebug);
  if (ok && onEnd) onEnd();
  return ok;
}

/**
 * kind を実行する。onEnd はやり終えたときに1回だけ呼ばれる（元にもどすのは待たない。Debug からは null）。
 * fromDebug（古い Debug のボタン・「今すぐ試す」）なら、できなかったわけを吹き出しで知らせる
 */
function runPrank(kind, yt, onEnd, fromDebug = false, tryRun = false) {
  if (kind === "speed") return runSpeed(yt, onEnd, fromDebug);
  if (kind === "calm") return runCalm(yt, onEnd, fromDebug);
  if (kind === "seek") return runSeek(yt, onEnd, fromDebug);
  return runSkip(yt, onEnd, fromDebug, tryRun);
}

// ───────── 予告 ─────────

function closeNotice() {
  if (!notice) return;
  clearInterval(notice.timer);
  notice.el.remove();
  notice = null;
}

function renderNoticeCount() {
  if (notice) notice.countEl.textContent = `（${notice.left}）`;
}

/** ページの中に予告を出して、カウントダウンを始める。forced は「今すぐ試す」 */
function startNotice(kind, data, env, forced = false) {
  const yt = P.readSettings(data) || (forced ? P.DEFAULTS : null);
  if (!yt || !document.body) return;
  P.begin(pranks, kind);
  const side = P.sideOf(kind);
  const accent = side === "sero" ? SERO_GREEN : DOPA_PINK;
  const text = P.noticeText(kind, yt, env);
  // デスクトップのキャラの吹き出しにも同じ予告を出す
  notifyTaskbarPet(text, accent);

  const el = document.createElement("div");
  el.id = "dopa-gaki-notice";
  if (side === "sero") el.classList.add("sero");
  const msg = document.createElement("span");
  msg.textContent = text;
  const countEl = document.createElement("span");
  countEl.className = "dopa-gaki-notice-count";
  const btn = document.createElement("button");
  btn.type = "button";
  btn.textContent = "やめて";
  btn.addEventListener("click", declineNotice);
  el.append(msg, countEl, btn);
  overlayParent().appendChild(el);
  requestAnimationFrame(() => el.classList.add("show"));

  notice = { kind, forced, el, countEl, left: P.NOTICE_SEC, timer: setInterval(countDown, 1000) };
  renderNoticeCount();
}

function countDown() {
  if (!notice) return;
  notice.left -= 1;
  if (notice.left > 0) {
    renderNoticeCount();
    return;
  }
  const kind = notice.kind;
  const forced = notice.forced;
  closeNotice();
  // 予告のあいだに様子が変わっていたら（集中モード・ページを移った など）、やらずにやめる。
  // 「今すぐ試す」はこの確かめをしない（できなければ runPrank がわけを知らせる）
  if (!forced && !P.allowed(kind, lastData, pageEnv())) {
    P.abort(pranks, nowSec());
    return;
  }
  const yt = P.readSettings(lastData) || P.DEFAULTS;
  const ok = runPrank(kind, yt, () => P.finish(pranks, kind, nowSec(), Math.random), forced, forced);
  if (!ok) P.abort(pranks, nowSec());
}

/** 「やめて」を押した。取り消して、ひとこと返事をする */
function declineNotice() {
  if (!notice) return;
  const kind = notice.kind;
  closeNotice();
  P.finish(pranks, kind, nowSec(), Math.random);
  showMiniToast(P.declineText(kind), P.sideOf(kind) === "sero" ? SERO_GREEN : DOPA_PINK);
}

/** 毎秒：視聴秒数を数えて、予告を始めるか決める。予告中にだめな様子になったら静かにやめる */
function updatePranks(data) {
  const env = pageEnv();
  if (notice && !notice.forced && !P.allowed(notice.kind, data, env)) {
    closeNotice();
    P.abort(pranks, nowSec());
  }
  // 「今すぐ試す」：タブが見えたら、いま出ている予告・元にもどす待ちより先に始める
  if (pendingTry) {
    if (nowSec() > pendingTry.until) {
      pendingTry = null;
    } else if (env.visible) {
      const kind = pendingTry.kind;
      pendingTry = null;
      if (notice) {
        closeNotice();
        P.abort(pranks, nowSec());
      }
      startNotice(kind, data, env, true);
      return;
    }
  }
  const kind = P.tick(pranks, data, env, nowSec());
  if (kind) startNotice(kind, data, env);
}

function isShortsPage() {
  return location.pathname.startsWith("/shorts");
}

function getCurrentVideoId() {
  try {
    return new URL(location.href).searchParams.get("v") || "";
  } catch (_e) {
    return "";
  }
}

function triggerPlayRecommended(fromDebug = false) {
  const currentId = getCurrentVideoId();
  const selectors = location.pathname.startsWith("/watch")
    ? [
        "ytd-watch-next-secondary-results-renderer a#thumbnail[href*='/watch?v=']",
        "ytd-watch-next-secondary-results-renderer yt-lockup-view-model a[href*='/watch?v=']",
        "ytd-compact-video-renderer a#thumbnail[href*='/watch?v=']",
        "#secondary a[href*='/watch?v=']",
      ]
    : [
        "ytd-rich-item-renderer a#thumbnail[href*='/watch?v=']",
        "ytd-rich-item-renderer yt-lockup-view-model a[href*='/watch?v=']",
        "ytd-video-renderer a#thumbnail[href*='/watch?v=']",
        "#contents a[href*='/watch?v=']",
      ];

  const seen = new Set();
  const candidates = [];

  for (const sel of selectors) {
    for (const a of document.querySelectorAll(sel)) {
      const href = a.getAttribute("href") || "";
      if (!href.includes("/watch?v=")) continue;
      let vid = "";
      try {
        vid = new URL(a.href).searchParams.get("v") || "";
      } catch (_e) {
        continue;
      }
      if (!vid || vid === currentId || seen.has(vid)) continue;
      const rect = a.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) continue;
      seen.add(vid);
      candidates.push(a);
      if (candidates.length >= 12) break;
    }
    if (candidates.length >= 6) break;
  }

  if (candidates.length === 0) {
    if (fromDebug) showMiniToast("⚡ おすすめ動画が見つからなかったよ！");
    return false;
  }

  // Pick one of the top recommended videos randomly
  const picked = candidates[Math.floor(Math.random() * Math.min(candidates.length, 8))];
  const card = picked.closest(
    "ytd-compact-video-renderer, ytd-rich-item-renderer, ytd-video-renderer, yt-lockup-view-model"
  );
  const titleEl = card
    ? card.querySelector("#video-title, h3, .yt-lockup-metadata-view-model__title")
    : null;
  const rawTitle = (titleEl && titleEl.textContent ? titleEl.textContent.trim() : "").slice(0, 26);
  const msg = rawTitle
    ? `⚡ ドパガキがおすすめ動画を再生！「${rawTitle}…」`
    : "⚡ ドパガキ「飽きた！おすすめ動画いくぜ！！」";

  showMiniToast(msg);
  picked.click();
  return true;
}

function triggerScrollOrRecommend(fromDebug = false) {
  if (!isShortsPage()) {
    return triggerPlayRecommended(fromDebug);
  }

  // Shorts: click YouTube Shorts' built-in "Next video" button if present
  const nextBtn =
    document.querySelector("#navigation-button-down button") ||
    document.querySelector('button[aria-label*="次の動画"]') ||
    document.querySelector('button[aria-label*="Next video"]');

  if (nextBtn) {
    nextBtn.click();
    showMiniToast("⚡ ドパガキ「遅い！次のショートいくぜ！！」");
    return true;
  }

  // Fallback: scroll shorts container & dispatch ArrowDown
  const container =
    document.querySelector("#shorts-inner-container") ||
    document.querySelector("#shorts-container") ||
    document.scrollingElement;
  if (container) {
    container.scrollBy({ top: window.innerHeight, behavior: "smooth" });
  }
  document.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "ArrowDown",
      code: "ArrowDown",
      keyCode: 40,
      which: 40,
      bubbles: true,
    })
  );
  showMiniToast("⚡ ドパガキが次のショートへスクロールしたよ！！");
  return true;
}

let focusOverlayEl = null;
let focusTimerTextEl = null;

function formatMmSs(sec) {
  const s = Math.max(0, Math.floor(sec || 0));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
}

function updateFocusBlock(focus) {
  const shouldBlock = Boolean(focus && focus.active && !focus.paused);
  if (!shouldBlock) {
    if (focusOverlayEl) {
      focusOverlayEl.remove();
      focusOverlayEl = null;
      focusTimerTextEl = null;
    }
    return;
  }

  // 再生中の YouTube 動画を一時停止する
  document.querySelectorAll("video").forEach((v) => {
    try {
      if (!v.paused) v.pause();
    } catch (_e) {}
  });

  const rem = formatMmSs(focus.remaining_sec);
  if (!focusOverlayEl && document.body) {
    const ov = document.createElement("div");
    ov.id = "sero-focus-block-overlay";
    ov.style.cssText =
      "position:fixed;inset:0;z-index:2147483646;display:flex;align-items:center;justify-content:center;" +
      "background:rgba(15, 38, 34, 0.88);backdrop-filter:blur(14px);font-family:system-ui,-apple-system,sans-serif;";

    const card = document.createElement("div");
    card.style.cssText =
      "background:#f0fdf7;color:#134e4a;border:2px solid #34d399;border-radius:24px;padding:28px 34px;" +
      "max-width:420px;text-align:center;box-shadow:0 20px 60px rgba(0,0,0,0.45);";

    const img = document.createElement("img");
    img.src = chrome.runtime.getURL("art/kid/sero.png");
    img.alt = "";
    img.style.cssText = "width:88px;height:88px;image-rendering:pixelated;margin:0 auto 10px;display:block;";

    const title = document.createElement("div");
    title.textContent = "いまは「いっしょに集中」タイム！";
    title.style.cssText = "font-size:19px;font-weight:800;margin-bottom:6px;color:#065f46;";

    const desc = document.createElement("div");
    desc.textContent = "セロガキが YouTube をブロックして見守っているよ。終わったらセロポイントがもらえます！";
    desc.style.cssText = "font-size:13px;line-height:1.6;color:#0f766e;margin-bottom:14px;";

    const timer = document.createElement("div");
    timer.textContent = `のこり ${rem}`;
    timer.style.cssText =
      "font-size:32px;font-weight:900;letter-spacing:0.05em;color:#047857;margin-bottom:18px;";

    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = "作業にもどる（前のページへ）";
    btn.style.cssText =
      "background:#0f766e;color:#fff;border:none;border-radius:999px;padding:10px 22px;" +
      "font-size:13px;font-weight:700;cursor:pointer;";
    btn.addEventListener("click", () => {
      if (window.history.length > 1) window.history.back();
      else window.location.href = "about:blank";
    });

    card.append(img, title, desc, timer, btn);
    ov.appendChild(card);
    document.body.appendChild(ov);
    focusOverlayEl = ov;
    focusTimerTextEl = timer;
  } else if (focusTimerTextEl) {
    focusTimerTextEl.textContent = `のこり ${rem}`;
  }
}

function applyState({ rainbow, hyper }) {
  const root = document.documentElement;
  if (rainbow) {
    // 虹色と白黒はいっしょに出さない。セロるの白黒はセロ寄りのときしか始まらないので、
    // ここで外れるのは、白黒のあいだにドパ寄りに変わったときか、テスト用の「強制レインボー」のときだけ。
    // 外したら、元にもどす予約のほうでは白黒をさわらないようにする
    if (root.classList.contains("sero-calm-mono")) {
      root.classList.remove("sero-calm-mono");
      if (applied.calm) applied.calm.mono = false;
    }
    root.classList.add("dopa-rainbow-active");
    root.classList.toggle("dopa-rainbow-hyper", Boolean(hyper));
  } else {
    root.classList.remove("dopa-rainbow-active", "dopa-rainbow-hyper");
  }
}

async function poll() {
  try {
    const stored = await chrome.storage.local.get({ forceRainbow: false });
    const resp = await chrome.runtime.sendMessage({ type: "GET_PET_STATUS" });

    let isDopa = false;
    let isHyper = false;
    let data = null;

    if (resp && resp.connected && resp.data) {
      const d = resp.data;
      data = d;
      isDopa = d.alignment === "dopa";
      isHyper = d.look_id === "dopa_max" || d.form_id === "final_dopa";
      updateFocusBlock(d.focus);

      // アプリから送られた指令。
      // "yt_try:種類" は設定ウィンドウの「今すぐ試す」で、予告から1回やる（updatePranks が始める）。
      // speed_2x などは古い Debug 画面のボタンで、予告なしでその場ですぐ実行する。速さなどは設定の値を使う
      if (d.yt_command && typeof d.yt_command.id === "number") {
        if (lastHandledCmdId === null) {
          lastHandledCmdId = d.yt_command.id;
        } else if (d.yt_command.id > lastHandledCmdId) {
          lastHandledCmdId = d.yt_command.id;
          const yt = P.readSettings(d) || P.DEFAULTS;
          const action = String(d.yt_command.action || "");
          const tryKind = action.startsWith("yt_try:") ? action.slice(7) : "";
          if (P.KINDS.includes(tryKind)) {
            pendingTry = { kind: tryKind, until: nowSec() + TRY_WAIT_SEC };
          } else if (d.yt_command.action === "speed_2x") {
            runPrank("speed", yt, null, true);
          } else if (d.yt_command.action === "scroll_shorts") {
            runPrank("skip", yt, null, true);
          } else if (d.yt_command.action === "sero_calm") {
            runPrank("calm", yt, null, true);
          }
        }
      }
    }

    lastData = data;
    applyState({
      rainbow: Boolean(stored.forceRainbow) || isDopa,
      hyper: Boolean(stored.forceRainbow) || isHyper,
    });
    updatePranks(data);
  } catch (_err) {
    // Ignore when extension reloads
  }
}

chrome.storage.onChanged.addListener(() => {
  poll();
});

poll();
setInterval(poll, POLL_MS);
