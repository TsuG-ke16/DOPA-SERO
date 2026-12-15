const POLL_MS = 1000;

let lastHandledCmdId = null;
let lastUrl = location.href;
let pageStaySec = 0;
let nextAutoSpeedAt = 8;
let nextAutoJumpAt = 16;
let nextAutoShortScrollAt = 6;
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
  showMiniToast("⚡ ドパガキが勝手に 2.0x 倍速 にしたよ！！");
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
    ? `⚡ ドパガキがおすすめ動画を勝手に再生！「${rawTitle}…」`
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
  showMiniToast("⚡ ドパガキが勝手に次のショートへスクロールしたよ！！");
  return true;
}

function resetTimersForPage(isHyper) {
  pageStaySec = 0;
  nextAutoSpeedAt = isHyper ? 5 + Math.random() * 4 : 9 + Math.random() * 6;
  nextAutoJumpAt = isHyper ? 12 + Math.random() * 8 : 20 + Math.random() * 12;
  nextAutoShortScrollAt = isHyper ? 4 + Math.random() * 3 : 6 + Math.random() * 4;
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
    let frenemyOn = false;

    if (resp && resp.connected && resp.data) {
      const d = resp.data;
      isDopa = d.alignment === "dopa";
      isHyper = d.form_id === "final_dopa";
      frenemyOn = Boolean(d.frenemy_enabled) && !d.paused;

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

    // Detect SPA navigation on YouTube (new video / new short)
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      resetTimersForPage(isHyper);
    }

    // Automatic Dopagaki pranks while on YouTube (only when tab is visible)
    if (isDopa && frenemyOn && document.visibilityState === "visible") {
      pageStaySec += POLL_MS / 1000;

      if (isShortsPage()) {
        if (pageStaySec >= nextAutoShortScrollAt) {
          triggerScrollOrRecommend(false);
          resetTimersForPage(isHyper);
        }
      } else if (location.pathname.startsWith("/watch")) {
        const video = getActiveVideo();
        if (video && !video.paused && video.playbackRate < 2.0 && pageStaySec >= nextAutoSpeedAt) {
          triggerSpeed2x(false);
          nextAutoSpeedAt = pageStaySec + (isHyper ? 10 : 18);
        }
        if (pageStaySec >= nextAutoJumpAt) {
          triggerPlayRecommended(false);
          resetTimersForPage(isHyper);
        }
      } else {
        // Home / feed / search page: automatically click a recommended video!
        if (pageStaySec >= nextAutoJumpAt * 0.5) {
          triggerPlayRecommended(false);
          resetTimersForPage(isHyper);
        }
      }
    }
  } catch (_err) {
    // Ignore when extension reloads
  }
}

chrome.storage.onChanged.addListener(() => {
  poll();
});

poll();
setInterval(poll, POLL_MS);
