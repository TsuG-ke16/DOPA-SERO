// 見た目ときせかえの「絵」の設定。いまは仮の絵（今ある子どもの絵＋色フィルター・光・かんたんな図形）。
//
// 本番の絵ができたら、ここを書きかえるだけで差しかえられるようにしている：
// - 見た目の絵：public/sprites/{sprite}_0.png と _1.png（2枚で動く）。sprite を新しい名前にする
// - アイテムの絵：public/items/{id}.png を置いて、ITEM_IMAGES に id を足す
// - 絵の大きさがちがうときは anchors（頭のてっぺん・目の高さ）を合わせる
import type { LookId } from "../types";

/** 絵の中の位置（絵の高さに対する %）。アイテムをどこに重ねるかに使う */
export interface Anchors {
  /** 帽子の下のはしを置く高さ（頭のてっぺんあたり） */
  headTop: number;
  /** めがねのまんなかを置く高さ（目の高さ） */
  eyeY: number;
}

export interface LookArt {
  /** public/sprites/ の画像の名前（_0.png / _1.png をつけずに） */
  sprite: string;
  /** 仮の絵で見た目を分けるための CSS フィルター */
  filter: string;
  /** うしろに出す光など（"bolt" = ドパ暴走のビリビリ、"halo" = セロ極みの光の輪） */
  aura: "bolt" | "halo" | null;
  anchors: Anchors;
}

// 今の絵（128x128）を測った値。child_dopa は体が上にずれている
const CHILD_DOPA: Anchors = { headTop: 17, eyeY: 35 };
const CHILD_CALM: Anchors = { headTop: 26, eyeY: 45 };

export const LOOK_ART: Record<LookId, LookArt> = {
  dopa_max: {
    sprite: "child_dopa",
    filter: "saturate(1.8) contrast(1.15) hue-rotate(-12deg) drop-shadow(0 0 5px #ff1e8e) drop-shadow(0 0 12px #22d3ee)",
    aura: "bolt",
    anchors: CHILD_DOPA,
  },
  dopa: { sprite: "child_dopa", filter: "none", aura: null, anchors: CHILD_DOPA },
  neutral: { sprite: "child_neutral", filter: "none", aura: null, anchors: CHILD_CALM },
  sero: { sprite: "child_sero", filter: "none", aura: null, anchors: CHILD_CALM },
  sero_max: {
    sprite: "child_sero",
    filter: "saturate(0.75) brightness(1.1) drop-shadow(0 0 6px #5eead4) drop-shadow(0 0 14px #fde68a)",
    aura: "halo",
    anchors: CHILD_CALM,
  },
};

export function lookArt(lookId: string | undefined): LookArt {
  return LOOK_ART[(lookId ?? "neutral") as LookId] ?? LOOK_ART.neutral;
}

export function lookSpriteUrl(lookId: string | undefined, frame = 0): string {
  return `/sprites/${lookArt(lookId).sprite}_${frame % 2}.png`;
}

/** 本番の絵を置いたアイテムの id → 画像の場所。ここに無いものは仮の図形（ItemArt.tsx）で描く */
export const ITEM_IMAGES: Partial<Record<string, string>> = {
  // headphones: "/items/headphones.png",
};

/** ドパの数値のめもり（look.rs の LOOKS と同じさかい目）。メーターの色分けに使う */
export const LEVEL_ZONES: { id: LookId; min: number; max: number; color: string }[] = [
  { id: "sero_max", min: 0, max: 10, color: "#0D9488" },
  { id: "sero", min: 11, max: 35, color: "#10B981" },
  { id: "neutral", min: 36, max: 64, color: "#F59E0B" },
  { id: "dopa", min: 65, max: 89, color: "#EC4899" },
  { id: "dopa_max", min: 90, max: 100, color: "#FF1E8E" },
];
