const BASE_URL = "http://127.0.0.1:18429";
const CACHE_TTL_MS = 900;

let cachedResp = null;
let cachedAt = 0;
let inflight = null;

async function fetchPetStatus() {
  const now = Date.now();
  if (cachedResp && now - cachedAt < CACHE_TTL_MS) {
    return cachedResp;
  }
  if (inflight) {
    return inflight;
  }
  inflight = (async () => {
    try {
      const res = await fetch(`${BASE_URL}/status`, { cache: "no-store" });
      if (!res.ok) {
        return { connected: false };
      }
      const data = await res.json();
      return { connected: true, data };
    } catch (_err) {
      return { connected: false };
    }
  })()
    .then((result) => {
      cachedResp = result;
      cachedAt = Date.now();
      return result;
    })
    .finally(() => {
      inflight = null;
    });
  return inflight;
}

async function postPetEvent(message, accent = "#EC4899") {
  try {
    await fetch(`${BASE_URL}/event`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ message, accent }),
    });
    return { ok: true };
  } catch (_err) {
    return { ok: false };
  }
}

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg && msg.type === "GET_PET_STATUS") {
    fetchPetStatus().then(sendResponse);
    return true;
  }
  if (msg && msg.type === "NOTIFY_PET_EVENT") {
    postPetEvent(msg.message, msg.accent).then(sendResponse);
    return true;
  }
  return false;
});
