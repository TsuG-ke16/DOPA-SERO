// すりガラス案（デザインページ v4）の色と光。部屋・タスクバーの小さい部屋・設定ウィンドウで共通に使う。
//
// 見た目（5段階）ごとに、ガラスのふちの光り方と、部屋の明かりが変わる。
//   ドパ暴走 = 夜のネオン（ふちの虹がはやく回る）
//   ドパ寄り = 虹のふちがゆっくり回る
//   まんなか = 昼の白い光
//   セロ寄り / セロ極み = 光が止まって、うすい緑になっていく
import type { CSSProperties } from "react";
import type { LookId } from "../types";

export const LOOK_IDS: LookId[] = ["dopa_max", "dopa", "neutral", "sero", "sero_max"];

export function asLook(id: string | undefined | null): LookId {
  return LOOK_IDS.includes(id as LookId) ? (id as LookId) : "neutral";
}

/** 見た目の短い名前（部屋の見出しの丸いラベル） */
export const LOOK_LABEL: Record<LookId, string> = {
  dopa_max: "ドパ暴走",
  dopa: "ドパ寄り",
  neutral: "まんなか",
  sero: "セロ寄り",
  sero_max: "セロ極み",
};

/** ラベルのふちの色 */
export const LOOK_DOT: Record<LookId, string> = {
  dopa_max: "#ff3fa4",
  dopa: "#ff8cc1",
  neutral: "#c9c2e6",
  sero: "#7fdcb2",
  sero_max: "#bfe9d5",
};

/** 部屋にいるときのひとこと（セリフがまだ無いときに出す） */
export const ROOM_LINE: Record<LookId, string> = {
  dopa_max: "じっとしてらんない！",
  dopa: "なにして遊ぶ？",
  neutral: "おかえり〜",
  sero: "お茶いれたよ",
  sero_max: "すぴー…",
};

// ───────── 絵 ─────────

/** こどもの絵（128x128 のドット絵）。public/art/kid/ */
export function kidUrl(look: string | undefined | null): string {
  return `/art/kid/${asLook(look)}.png`;
}

const SKIN_BASE = "http://127.0.0.1:18429/skins";

export function customSkinUrl(file: string): string {
  return `${SKIN_BASE}/${encodeURIComponent(file)}`;
}

/** きせかえの絵。こどもと同じ 128x128 で、着る位置に描いてあるので、そのまま重ねればよい */
export function itemUrl(id: string): string {
  if (id.startsWith("custom:")) {
    return customSkinUrl(`${id.slice(7)}.png`);
  }
  return `/art/items/${id}.png`;
}

export const ROOM_IMG = {
  /** 部屋（736x412） */
  room: "/art/room/room.png",
  /** ドアが開いた絵（部屋に重ねる。おでかけ中） */
  doorOpen: "/art/room/door_open.png",
  /** クローゼットが開いた絵（部屋に重ねる。きがえ中） */
  closetOpen: "/art/room/closet_open.png",
  /** カーテンを閉めた絵（部屋に重ねる） */
  curtainClosed: "/art/room/curtain_closed.png",
  /** タスクバーの小さい部屋（256x44） */
  peek: "/art/room/peek.png",
  peekDoor: "/art/room/peek_door.png",
};

// ───────── 動き ─────────

/** ふちの虹が回る速さ（50ms ごとに進む角度） */
export const SPIN_SPEED: Record<LookId, number> = { dopa_max: 9, dopa: 1.6, neutral: 0, sero: 0, sero_max: 0 };
/** こどもが上下にはねる間隔（ms） */
export const BOB_MS: Record<LookId, number> = { dopa_max: 180, dopa: 320, neutral: 640, sero: 900, sero_max: 1400 };
/** はねる高さ（px。マイナスが上） */
export const BOB_LIFT: Record<LookId, number> = { dopa_max: -6, dopa: -3, neutral: -2, sero: -2, sero_max: -4 };

// ───────── すりガラス ─────────

export interface GlassLook {
  bg: string;
  ring: string;
  /** ふちの太さ */
  w: number;
  glow: string;
}

const rainbow = (a: number) =>
  `conic-gradient(from ${a}deg, #ff3b6b, #ffb02e, #ffe14d, #3ee08f, #23c8ff, #7c5cf5, #ff3b6b)`;

/** 見た目ごとのガラス。a は虹の回転角
 *  ※ ウィンドウいっぱいの角丸箱に外向きの boxShadow をかけると、角丸の外側の4隅が
 *     四角く塗りつぶされて透明が崩れるため、発光は inset（内側）のみにする。
 */
export function glass(m: LookId, a: number): GlassLook {
  if (m === "dopa_max")
    return {
      bg: "rgba(255, 238, 247, 0.58)",
      ring: rainbow(a),
      w: 3,
      glow: `inset 0 0 18px 2px hsla(${a}, 95%, 62%, 0.55), inset 0 0 34px 4px hsla(${a + 140}, 95%, 62%, 0.26)`,
    };
  if (m === "dopa")
    return {
      bg: "rgba(255, 255, 255, 0.56)",
      ring: rainbow(a),
      w: 2,
      glow: `inset 0 0 14px 1px hsla(${a}, 90%, 68%, 0.34)`,
    };
  if (m === "neutral")
    return {
      bg: "rgba(255, 255, 255, 0.64)",
      ring: "linear-gradient(160deg, rgba(255, 255, 255, 0.98), rgba(255, 255, 255, 0.35))",
      w: 1.5,
      glow: "inset 0 1px 0 rgba(255, 255, 255, 0.6)",
    };
  if (m === "sero")
    return {
      bg: "rgba(236, 255, 246, 0.6)",
      ring: "linear-gradient(160deg, rgba(244, 255, 250, 0.98), rgba(140, 222, 186, 0.75))",
      w: 1.5,
      glow: "inset 0 1px 0 rgba(255, 255, 255, 0.55)",
    };
  return {
    bg: "rgba(204, 244, 225, 0.7)",
    ring: "linear-gradient(160deg, rgba(226, 252, 240, 0.9), rgba(160, 226, 196, 0.6))",
    w: 1,
    glow: "inset 0 1px 0 rgba(255, 255, 255, 0.45)",
  };
}

/** 白っぽいガラス（きがえの小窓） */
export const PLAIN_GLASS: GlassLook = {
  bg: "rgba(255, 255, 255, 0.9)",
  ring: "linear-gradient(160deg, rgba(255, 255, 255, 0.95), rgba(255, 255, 255, 0.4))",
  w: 1,
  glow: "0 14px 34px rgba(36, 28, 58, 0.25)",
};

/** 設定ウィンドウのガラス（読みやすいように白を強く、ふちは今の見た目と同じ） */
export function settingsGlass(m: LookId, a: number): GlassLook {
  const g = glass(m, a);
  return { bg: "rgba(255, 255, 255, 0.9)", ring: g.ring, w: Math.max(1, g.w - 1), glow: g.glow };
}

export function glassBoxStyle(g: GlassLook, radius: number): CSSProperties {
  return {
    position: "relative",
    boxSizing: "border-box",
    borderRadius: radius,
    background: g.bg,
    backdropFilter: "blur(18px) saturate(170%)",
    WebkitBackdropFilter: "blur(18px) saturate(170%)",
    boxShadow: g.glow,
  };
}

/** ふちだけを光らせる層（中をくりぬいたマスク） */
export function glassRingStyle(g: GlassLook, radius: number): CSSProperties {
  return {
    position: "absolute",
    inset: 0,
    borderRadius: radius,
    padding: g.w,
    background: g.ring,
    WebkitMask: "linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0)",
    WebkitMaskComposite: "xor",
    maskComposite: "exclude",
    pointerEvents: "none",
  };
}

// ───────── 部屋の明かり ─────────

export const WALL: Record<LookId, string> = {
  dopa_max: "linear-gradient(180deg, #2b1650, #4b2380)",
  dopa: "linear-gradient(180deg, #ffe9f3, #ffd3e7)",
  neutral: "linear-gradient(180deg, #f8f6ff, #ece8fb)",
  sero: "linear-gradient(180deg, #effbf6, #dcf3e9)",
  sero_max: "linear-gradient(180deg, #e6f5ee, #d4ebe0)",
};

/** まどの外 */
export const SKY: Record<LookId, string> = {
  dopa_max:
    "radial-gradient(circle at 25% 30%, #ffe14d 0 1.5px, rgba(0, 0, 0, 0) 2.5px), radial-gradient(circle at 70% 20%, #ffffff 0 1.5px, rgba(0, 0, 0, 0) 2.5px), radial-gradient(circle at 55% 70%, #23c8ff 0 1.5px, rgba(0, 0, 0, 0) 2.5px), linear-gradient(180deg, #0d0a24, #3a1d66)",
  dopa: "linear-gradient(180deg, #9fd8ff, #ffc9e6)",
  neutral: "linear-gradient(180deg, #bfe1ff, #eef4ff)",
  sero: "linear-gradient(180deg, #c3e8ff, #e6fff4)",
  sero_max: "linear-gradient(180deg, #e3f1f8, #f3fbf7)",
};

/** モニターの画面の色と光 */
export function screenLight(m: LookId, a: number): [string, string] {
  switch (m) {
    case "dopa_max":
      return [`hsl(${a}, 90%, 60%)`, `0 0 22px 6px hsla(${a}, 95%, 60%, 0.8)`];
    case "dopa":
      return ["linear-gradient(135deg, #23e2ff, #7c5cf5)", "0 0 14px 2px rgba(35, 226, 255, 0.55)"];
    case "neutral":
      return ["linear-gradient(135deg, #cfe3ff, #e8e1ff)", "none"];
    case "sero":
      return ["#93aaa1", "none"];
    default:
      return ["#6f7f79", "none"];
  }
}

/** 部屋全体にかける色（[かけ算の層, 足し算の光の層]） */
export function roomTint(m: LookId, a: number): [string, string] {
  switch (m) {
    case "dopa_max":
      return [
        "rgba(120, 70, 205, 0.55)",
        `radial-gradient(circle at 75% 45%, hsla(${a}, 95%, 60%, 0.45) 0%, rgba(0, 0, 0, 0) 40%), radial-gradient(circle at 12% 10%, hsla(${a + 150}, 95%, 60%, 0.35) 0%, rgba(0, 0, 0, 0) 45%)`,
      ];
    case "dopa":
      return ["rgba(255, 228, 242, 0.35)", "radial-gradient(circle at 75% 45%, rgba(255, 140, 200, 0.18) 0%, rgba(0, 0, 0, 0) 45%)"];
    case "neutral":
      return ["rgba(255, 255, 255, 0)", "none"];
    case "sero":
      return ["rgba(214, 243, 229, 0.45)", "none"];
    default:
      return ["rgba(190, 228, 210, 0.6)", "linear-gradient(180deg, rgba(255, 255, 255, 0.16), rgba(255, 255, 255, 0.06))"];
  }
}

/** 天井の電球 i 番目の色と光 */
export function bulbLight(m: LookId, a: number, i: number): [string, string] {
  if (m === "dopa_max") {
    const h = (a * 2 + i * 40) % 360;
    return [`hsl(${h}, 95%, 62%)`, `0 0 10px 3px hsla(${h}, 95%, 62%, 0.85)`];
  }
  if (m === "dopa") {
    const h = (a + i * 36) % 360;
    return [`hsl(${h}, 90%, 74%)`, `0 0 7px 1px hsla(${h}, 90%, 70%, 0.6)`];
  }
  if (m === "neutral") return ["#fff3c4", "0 0 6px 1px rgba(255, 220, 140, 0.55)"];
  if (m === "sero") return [i % 2 ? "#e9fbf2" : "#bff0d8", "0 0 4px rgba(127, 220, 178, 0.4)"];
  return ["#dde8e2", "none"];
}

export const isDopaSide = (m: LookId) => m === "dopa" || m === "dopa_max";
export const isSeroSide = (m: LookId) => m === "sero" || m === "sero_max";

/** びんの中身（ドパ側） */
export function dopaJar(m: LookId, a: number): { bg: string; glow: string } {
  return {
    bg: isDopaSide(m) ? `linear-gradient(${a}deg, #ff3b6b, #ffb02e, #ffe14d, #3ee08f, #23c8ff, #7c5cf5)` : "#ff9fcb",
    glow: m === "dopa_max" ? `0 0 22px 4px hsla(${a}, 95%, 62%, 0.9)` : m === "dopa" ? `0 0 12px 2px hsla(${a}, 90%, 68%, 0.65)` : "none",
  };
}

/** びんの中身（セロ側） */
export function seroJar(m: LookId): { bg: string; glow: string } {
  return {
    bg: isSeroSide(m) ? "linear-gradient(180deg, #8ff0c4, #3fbf7f)" : "#9fdcc0",
    glow: m === "sero" ? "0 0 12px 2px rgba(95, 211, 160, 0.7)" : m === "sero_max" ? "0 0 18px 4px rgba(95, 211, 160, 0.8)" : "none",
  };
}

/** 文字の色（部屋の中の白いラベルの上） */
export const INK = "#241c3a";
export const INK_SUB = "#5a5175";

export const FONT_UI = `"M PLUS Rounded 1c", "BIZ UDPGothic", "Yu Gothic UI", "Meiryo", system-ui, sans-serif`;
export const FONT_DOT = `"DotGothic16", "BIZ UDGothic", "MS Gothic", monospace`;
