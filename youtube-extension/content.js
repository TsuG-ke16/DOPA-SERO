const POLL_MS = 1000;

// 動画の速さを変える・次の動画へ進む、はアプリの Debug タブのボタン（yt_command）で
// 手動で送ったときだけ動かす。前は「ドパ寄りなら予告なしで自動で」やっていたが、
// 「勝手に開かない・予告なしで操作しない」という方針に反するので、自動の部分は消した。
let lastHandledCmdId = null;
let toastTimer = null;

function notifyTaskbarPet(message, accent = "#EC4899") {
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

function showMiniToast(text) {
  // Speak from the taskbar Dopagaki bubble!
  notifyTaskbarPet(text);

  if (!document.body) return;
  let el = document.getElementById("dopa-gaki-mini-toast");
  if (!el) {
    el = document.createElement("div");
    el.id = "dopa-gaki-mini-toast";
    document.body.appendChild(el);
  }
  el.textContent = text;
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

function triggerSeroCalm(fromDebug = false) {
  document.documentElement.classList.add("sero-calm-mono");
  const video = getActiveVideo();
  if (video) {
    video.playbackRate = 0.75;
    notifyTaskbarPet("🌿 刺激が強いから 0.75倍速＆モノクロ にしといたよ〜", "#10B981");
  } else if (fromDebug) {
    notifyTaskbarPet("🌿 落ち着くように YouTube をモノクロにしといたよ〜", "#10B981");
  }
  return true;
}

function triggerSpeed2x(fromDebug = false) {
  const video = getActiveVideo();
  if (!video) {
    if (fromDebug) showMiniToast("⚡ 再生中の動画が見つからないよ！");
    return false;
  }
  if (!fromDebug && video.playbackRate >= 2.0) {
    return false;
  }
  video.playbackRate = 2.0;
  showMiniToast("⚡ ドパガキが 2.0x 倍速 にしたよ！！");
  return true;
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
    root.classList.remove("sero-calm-mono");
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

    if (resp && resp.connected && resp.data) {
      const d = resp.data;
      isDopa = d.alignment === "dopa";
      isHyper = d.look_id === "dopa_max" || d.form_id === "final_dopa";
      updateFocusBlock(d.focus);

      // Handle explicit debug command from desktop app
      if (d.yt_command && typeof d.yt_command.id === "number") {
        if (lastHandledCmdId === null) {
          lastHandledCmdId = d.yt_command.id;
        } else if (d.yt_command.id > lastHandledCmdId) {
          lastHandledCmdId = d.yt_command.id;
          if (d.yt_command.action === "speed_2x") {
            triggerSpeed2x(true);
          } else if (d.yt_command.action === "scroll_shorts") {
            triggerScrollOrRecommend(true);
          } else if (d.yt_command.action === "sero_calm") {
            triggerSeroCalm(true);
          }
        }
      }
    }

    applyState({
      rainbow: Boolean(stored.forceRainbow) || isDopa,
      hyper: Boolean(stored.forceRainbow) || isHyper,
    });
  } catch (_err) {
    // Ignore when extension reloads
  }
}

chrome.storage.onChanged.addListener(() => {
  poll();
});

poll();
setInterval(poll, POLL_MS);
