const statusBox = document.getElementById("statusBox");
const forceToggle = document.getElementById("forceToggle");

function appendLine(parent, label, value, valueClass = "") {
  const row = document.createElement("div");
  const prefix = document.createTextNode(`${label}: `);
  const span = document.createElement("span");
  span.textContent = value;
  if (valueClass) span.className = valueClass;
  row.appendChild(prefix);
  row.appendChild(span);
  parent.appendChild(row);
}

async function refresh() {
  const stored = await chrome.storage.local.get({ forceRainbow: false });
  forceToggle.checked = Boolean(stored.forceRainbow);

  statusBox.textContent = "";
  try {
    const resp = await chrome.runtime.sendMessage({ type: "GET_PET_STATUS" });
    if (resp && resp.connected && resp.data) {
      const d = resp.data;
      const cls = d.alignment === "dopa" ? "status-dopa" : "status-ok";
      const modeText = d.alignment === "dopa" ? "🌈 虹色ON（ドパガキ中）" : "通常背景（ドパガキ以外）";
      appendLine(statusBox, "接続", "● アプリ連携中", "status-ok");
      appendLine(statusBox, "キャラ", String(d.name || "-"), cls);
      appendLine(statusBox, "演出", modeText);
    } else {
      appendLine(statusBox, "接続", "○ アプリ未起動", "status-off");
      const note = document.createElement("div");
      note.textContent = "「起動.bat」を起動すると自動連携します。";
      statusBox.appendChild(note);
    }
  } catch (_e) {
    statusBox.textContent = "ステータス取得エラー";
  }
}

forceToggle.addEventListener("change", async () => {
  await chrome.storage.local.set({ forceRainbow: forceToggle.checked });
  refresh();
});

refresh();
