// ブラウザのページにキャラを出す（デスクトップペットの試作）
//
// しくみ：
//   デスクトップアプリの Debug タブで「ブラウザに呼ぶ」を押すと、
//   アプリの /status に yt_command { id, action: "browser_pet" } が出る。
//   このスクリプトは見えているタブでだけ /status を1秒ごとに見て（background.js 経由）、
//   新しい browser_pet の合図が来たらページの上からキャラを落とす。
//
// キャラはページの一番下を歩き回り、クリックで跳ね、つかんで投げられる。
// ダブルクリックするか、90秒たつと画面の端から帰っていく。
// ページ側のCSSに影響しないよう、Shadow DOM の中に作っている。

(() => {
  const POLL_MS = 1000;
  const SIZE = 72; // キャラの大きさ（px）。デスクトップ側と同じ
  const GRAVITY = 2200; // 重力（px/秒²）
  const WALK_SPEED = 60; // 歩く速さ（px/秒）
  const STAY_SEC = 90; // この秒数がたったら帰る

  // 拡張に入っている見た目（desktop-tauri/public/art/kid と同じ5段階）
  const LOOKS = new Set(["dopa_max", "dopa", "neutral", "sero", "sero_max"]);
  const BOB_LIFT = {
    dopa_max: -5,
    dopa: -4,
    neutral: -2,
    sero: -1.5,
    sero_max: -1,
  };
  const ITEMS = new Set([
    "face_band", "face_glasses", "face_heart", "face_mask", "face_star", "face_sun",
    "hat_cap", "hat_cat", "hat_crown", "hat_knit", "hat_ribbon", "hat_sprout",
  ]);

  const LINES = {
    dopa: ["おじゃましまーす！", "このページおもしろい？", "次いこ次！", "もっと速く！"],
    sero: ["ちょっとおじゃまするね", "目、疲れてない？", "ゆっくりでいいよ", "深呼吸しよ〜"],
    neutral: ["ここどこ？", "おじゃまします！", "ブラウザの中ってひろいね"],
  };

  const HIDDEN_POLL_MS = 3000; // 裏のタブは合図の番号だけをゆっくり見ておく
  const PENDING_SEC = 10; // 裏にいる間に来た合図は、この秒数以内に表に出たら受け取る

  let lastCmdId = null; // 最後に見た合図の番号（最初の1回は「いまの番号」を覚えるだけ）
  let pendingAt = null; // 裏にいる間に届いた「呼んで」の時刻
  let lastHiddenPoll = 0;
  let status = { look_id: "neutral", alignment: "neutral", paused: false, worn: { head: null, face: null } };
  let pet = null; // 出ているキャラ。いなければ null
  let pollTimer = null;

  // ───────── アプリの状態を見る ─────────

  function extensionAlive() {
    return Boolean(chrome.runtime && chrome.runtime.id);
  }

  async function poll() {
    // 拡張を入れ直したあとの古いスクリプトは止める
    if (!extensionAlive()) {
      clearInterval(pollTimer);
      if (pet) removePet(pet);
      return;
    }
    // 裏のタブ（別のウィンドウに隠れているときも含む）は、ゆっくり番号だけ見ておく。
    // アプリの画面がChromeの前にある状態でボタンを押すことが多いので、
    // そのときの合図は「保留」にして、表に出たときに受け取る
    const visible = document.visibilityState === "visible";
    if (!visible) {
      const now = Date.now();
      if (now - lastHiddenPoll < HIDDEN_POLL_MS) return;
      lastHiddenPoll = now;
    }
    let resp;
    try {
      resp = await chrome.runtime.sendMessage({ type: "GET_PET_STATUS" });
    } catch (_e) {
      return;
    }
    if (!resp || !resp.connected || !resp.data) return;
    const d = resp.data;
    const rawWorn = d.worn && typeof d.worn === "object" ? d.worn : {};
    status = {
      look_id: LOOKS.has(d.look_id) ? d.look_id : "neutral",
      alignment: d.alignment === "dopa" || d.alignment === "sero" ? d.alignment : "neutral",
      paused: Boolean(d.paused),
      worn: {
        head: typeof rawWorn.head === "string" && ITEMS.has(rawWorn.head) ? rawWorn.head : null,
        face: typeof rawWorn.face === "string" && ITEMS.has(rawWorn.face) ? rawWorn.face : null,
      },
    };

    const cmd = d.yt_command;
    if (!cmd || typeof cmd.id !== "number") return;
    if (lastCmdId === null) {
      lastCmdId = cmd.id; // タブを開いた時点より前の合図には反応しない
      return;
    }
    if (cmd.id > lastCmdId) {
      lastCmdId = cmd.id;
      if (cmd.action === "browser_pet") {
        if (visible) summon();
        else pendingAt = Date.now();
      }
    }
  }

  // 表に出てきたら、すぐ状態を見て、保留の合図があれば出てくる
  document.addEventListener("visibilitychange", async () => {
    if (document.visibilityState !== "visible") return;
    await poll();
    if (pendingAt !== null && Date.now() - pendingAt < PENDING_SEC * 1000) summon();
    pendingAt = null;
  });

  // ───────── キャラを出す ─────────

  function summon() {
    if (!document.body) return;
    if (!pet) pet = createPet();
    // 画面の真ん中の上から落とす（もう出ていれば置き直す）
    pet.x = window.innerWidth / 2 - SIZE / 2;
    pet.y = -SIZE;
    pet.vx = 0;
    pet.vy = 0;
    pet.mode = "fall";
    pet.leaving = false;
    pet.bornAt = performance.now();
    say(pick(LINES[status.alignment]));
  }

  function createPet() {
    const host = document.createElement("div");
    host.style.cssText =
      "all: initial; position: fixed; left: 0; top: 0; width: 0; height: 0; z-index: 2147483647; pointer-events: none;";
    const root = host.attachShadow({ mode: "closed" });
    // README の方針どおり innerHTML は使わず、要素を1つずつ作る
    const style = document.createElement("style");
    style.textContent = `
      .pet {
        position: fixed; left: 0; top: 0; width: ${SIZE}px; height: ${SIZE}px;
        pointer-events: auto; cursor: grab; user-select: none; touch-action: none;
      }
      .pet.drag { cursor: grabbing; }
      .sprite {
        position: relative; width: 100%; height: 100%;
        pointer-events: none; transform-origin: 50% 100%;
      }
      .sprite img {
        position: absolute; inset: 0; width: 100%; height: 100%;
        display: block; pointer-events: none;
        image-rendering: pixelated; -webkit-user-drag: none;
      }
      .sprite img.hidden { display: none; }
      .bubble {
        position: absolute; bottom: 100%; left: 50%; transform: translateX(-50%);
        margin-bottom: 4px; padding: 4px 8px; border-radius: 10px;
        background: rgba(15, 23, 42, 0.88); color: #fff; white-space: nowrap;
        font: bold 12px/1.4 system-ui, sans-serif; opacity: 0; transition: opacity .25s;
      }
      .bubble.show { opacity: 1; }
    `;
    const petEl = document.createElement("div");
    petEl.className = "pet";
    const bubbleEl = document.createElement("div");
    bubbleEl.className = "bubble";
    const spriteEl = document.createElement("div");
    spriteEl.className = "sprite";
    const imgEl = document.createElement("img");
    imgEl.alt = "";
    imgEl.draggable = false;
    const faceEl = document.createElement("img");
    faceEl.alt = "";
    faceEl.draggable = false;
    faceEl.className = "hidden";
    const headEl = document.createElement("img");
    headEl.alt = "";
    headEl.draggable = false;
    headEl.className = "hidden";
    spriteEl.append(imgEl, faceEl, headEl);
    petEl.append(bubbleEl, spriteEl);
    root.append(style, petEl);
    document.documentElement.appendChild(host);

    const p = {
      host,
      el: petEl,
      sprite: spriteEl,
      img: imgEl,
      faceImg: faceEl,
      headImg: headEl,
      bubble: bubbleEl,
      x: 0, y: 0, vx: 0, vy: 0,
      facing: 1,
      mode: "fall", // fall / walk / idle / drag / leave
      leaving: false, // 帰る途中か（つかまれても、着地したらまた帰り始める）
      timer: 0, // 今の動き（歩く・休む）の残り秒数
      frame: 0,
      frameAt: 0,
      bornAt: performance.now(),
      last: performance.now(),
      bubbleTimer: null,
      drag: null,
      raf: 0,
    };

    // キャラへの操作がページ側の「外側クリックで閉じる」などに伝わらないようにする
    for (const type of ["click", "dblclick", "mousedown", "mouseup", "pointermove", "pointerup"]) {
      p.el.addEventListener(type, (e) => e.stopPropagation());
    }

    // つかむ・投げる・クリックで跳ねる
    p.el.addEventListener("pointerdown", (e) => {
      e.stopPropagation();
      if (e.button !== 0) return;
      e.preventDefault();
      p.el.setPointerCapture(e.pointerId);
      p.drag = { ox: e.clientX - p.x, oy: e.clientY - p.y, sx: e.clientX, sy: e.clientY, moved: false, vx: 0, vy: 0, t: performance.now() };
      p.mode = "drag";
      p.el.classList.add("drag");
    });
    p.el.addEventListener("pointermove", (e) => {
      const d = p.drag;
      if (!d) return;
      const now = performance.now();
      const dt = Math.max((now - d.t) / 1000, 0.001);
      const nx = e.clientX - d.ox;
      const ny = e.clientY - d.oy;
      // 投げたときの勢い（少しなめらかにする）
      d.vx = d.vx * 0.5 + ((nx - p.x) / dt) * 0.5;
      d.vy = d.vy * 0.5 + ((ny - p.y) / dt) * 0.5;
      d.t = now;
      if (Math.hypot(e.clientX - d.sx, e.clientY - d.sy) > 6) d.moved = true;
      if (nx > p.x + 0.5) p.facing = 1;
      else if (nx < p.x - 0.5) p.facing = -1;
      p.x = nx;
      p.y = ny;
    });
    const release = () => {
      const d = p.drag;
      if (!d) return;
      p.drag = null;
      p.el.classList.remove("drag");
      p.mode = "fall";
      if (d.moved) {
        // 動かすのを止めてから離したときは、投げずにそのまま落とす
        const still = performance.now() - d.t > 80;
        p.vx = still ? 0 : clamp(d.vx, -1400, 1400);
        p.vy = still ? 0 : clamp(d.vy, -1400, 1400);
      } else {
        // 動かさずに離した＝クリック。小さく跳ねてひとこと
        p.vx = 0;
        p.vy = -420;
        say(pick(LINES[status.alignment]));
      }
    };
    p.el.addEventListener("pointerup", release);
    p.el.addEventListener("pointercancel", release);
    // ダブルクリックで帰ってもらう
    p.el.addEventListener("dblclick", () => leave(p));

    p.raf = requestAnimationFrame((t) => tick(p, t));
    return p;
  }

  // 帰ると決める。床にいればすぐ歩き出し、空中なら着地してから歩き出す
  function leave(p) {
    if (p.leaving) return;
    p.leaving = true;
    say(status.alignment === "sero" ? "またね〜" : "じゃあね！");
    if (p.mode === "walk" || p.mode === "idle") startLeave(p);
  }

  function startLeave(p) {
    p.mode = "leave";
    // 近いほうの端へ歩いて出ていく
    p.facing = p.x + SIZE / 2 < window.innerWidth / 2 ? -1 : 1;
  }

  function removePet(p) {
    cancelAnimationFrame(p.raf);
    clearTimeout(p.bubbleTimer);
    p.host.remove();
    if (pet === p) pet = null;
  }

  // ───────── 1フレーム進める ─────────

  function tick(p, now) {
    if (!p.host.isConnected) {
      if (pet === p) pet = null;
      return;
    }
    // 拡張を入れ直すと絵のURLが作れなくなるので、固まる前に片づける
    if (!extensionAlive()) {
      removePet(p);
      return;
    }
    const dt = Math.min((now - p.last) / 1000, 0.05); // タブを裏にした後に一気にワープしないように
    p.last = now;
    const floorY = window.innerHeight - SIZE; // ページの一番下に足をつける
    const maxX = window.innerWidth - SIZE;
    const canMove = !status.paused;
    const speed = WALK_SPEED * (status.alignment === "dopa" ? 1.8 : status.alignment === "sero" ? 0.6 : 1);

    if (!p.leaving && p.mode !== "drag" && (now - p.bornAt) / 1000 > STAY_SEC) {
      leave(p);
    }

    if (p.mode === "fall") {
      p.vy += GRAVITY * dt;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      // 左右の壁ではね返る
      if (p.x < 0) { p.x = 0; p.vx = Math.abs(p.vx) * 0.4; }
      if (p.x > maxX) { p.x = maxX; p.vx = -Math.abs(p.vx) * 0.4; }
      if (p.y >= floorY && p.vy >= 0) {
        p.y = floorY;
        p.vx = 0;
        p.vy = 0;
        if (p.leaving) startLeave(p);
        else startIdle(p, 0.6);
      }
    } else if (p.leaving && (p.mode === "walk" || p.mode === "idle")) {
      startLeave(p);
    } else if (p.mode === "walk") {
      p.y = floorY;
      p.x += p.facing * speed * dt;
      if (p.x <= 0 || p.x >= maxX) {
        p.x = clamp(p.x, 0, maxX);
        p.facing = -p.facing; // 端まで来たら向きを変える
      }
      p.timer -= dt;
      if (p.timer <= 0) startIdle(p, 1 + Math.random() * 2.5);
    } else if (p.mode === "idle") {
      p.y = floorY;
      p.x = clamp(p.x, 0, maxX);
      p.timer -= dt;
      if (p.timer <= 0 && canMove) {
        p.mode = "walk";
        p.timer = 2 + Math.random() * 4;
        if (Math.random() < 0.5) p.facing = -p.facing;
      }
    } else if (p.mode === "leave") {
      p.y = floorY;
      p.x += p.facing * Math.max(speed, 80) * dt;
      if (p.x < -SIZE || p.x > window.innerWidth) {
        removePet(p);
        return;
      }
    }

    try {
      draw(p, now);
    } catch (_e) {
      removePet(p); // 拡張が入れ直された直後など
      return;
    }
    p.raf = requestAnimationFrame((t) => tick(p, t));
  }

  function startIdle(p, sec) {
    p.mode = "idle";
    p.timer = sec;
  }

  function draw(p, now) {
    // 2枚の絵を切り替えて動いて見せる（歩くときは速め、休むときはゆっくり）
    const moving = p.mode === "walk" || p.mode === "leave";
    const interval = p.mode === "drag" ? 110 : p.mode === "fall" ? 140 : moving ? (status.alignment === "dopa" ? 120 : 200) : 650;
    if (now - p.frameAt >= interval) {
      p.frame = (p.frame + 1) % 2;
      p.frameAt = now;
    }
    const src = chrome.runtime.getURL(`art/kid/${status.look_id}.png`);
    if (p.img.getAttribute("src") !== src) p.img.setAttribute("src", src);

    const syncItem = (el, itemId) => {
      if (!itemId) {
        el.classList.add("hidden");
        return;
      }
      const itemSrc = chrome.runtime.getURL(`art/items/${itemId}.png`);
      if (el.getAttribute("src") !== itemSrc) el.setAttribute("src", itemSrc);
      el.classList.remove("hidden");
    };
    syncItem(p.faceImg, status.worn.face);
    syncItem(p.headImg, status.worn.head);

    const flip = p.facing < 0 ? " scaleX(-1)" : "";
    let extra = "";
    if (p.mode === "fall") extra = ` rotate(${p.facing < 0 ? -8 : 8}deg)`;
    else if (p.mode === "drag") extra = ` rotate(${p.frame ? 10 : -10}deg)`;
    const liftPct = p.frame % 2 ? ((BOB_LIFT[status.look_id] ?? -2) / 128) * 100 : 0;
    // 絵の下に少し余白があるので、そのぶん下げて地面に足をつける
    p.sprite.style.transform = `translateY(${(9 + liftPct).toFixed(2)}%)${flip}${extra}`;
    p.el.style.transform = `translate(${Math.round(p.x)}px, ${Math.round(p.y)}px)`;
  }

  function say(text) {
    if (!pet) return;
    const p = pet;
    p.bubble.textContent = text;
    p.bubble.classList.add("show");
    clearTimeout(p.bubbleTimer);
    p.bubbleTimer = setTimeout(() => p.bubble.classList.remove("show"), 2500);
  }

  function pick(list) {
    return list[Math.floor(Math.random() * list.length)];
  }

  function clamp(v, lo, hi) {
    return Math.min(Math.max(v, lo), hi);
  }

  pollTimer = setInterval(poll, POLL_MS);
  poll();
})();
