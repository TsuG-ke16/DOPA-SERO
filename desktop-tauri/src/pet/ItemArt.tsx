// きせかえアイテムの仮の絵（かんたんな図形）。本番の絵は art.ts の ITEM_IMAGES で差しかえる。
// 頭のアイテムは横64×縦36、顔のアイテムは横64×縦22 の中に描く（下のはし / まんなかを合わせて重ねる）
import type { ReactElement } from "react";
import { ITEM_IMAGES } from "./art";

const HEAD_ART: Record<string, ReactElement> = {
  // ヘッドホン：頭の上のバンドと、両わきの耳あて
  headphones: (
    <>
      <path d="M10 34 Q10 6 32 6 Q54 6 54 34" fill="none" stroke="#f472b6" strokeWidth="5" />
      <rect x="3" y="22" width="12" height="14" rx="4" fill="#ec4899" stroke="#fdf2f8" strokeWidth="1.5" />
      <rect x="49" y="22" width="12" height="14" rx="4" fill="#ec4899" stroke="#fdf2f8" strokeWidth="1.5" />
    </>
  ),
  // ネオンキャップ：まるい帽子とつば。ふちが光る
  neon_cap: (
    <>
      <path d="M14 32 Q14 10 32 10 Q50 10 50 32 Z" fill="#0e7490" stroke="#22d3ee" strokeWidth="2" />
      <path d="M44 30 L62 33 L44 35 Z" fill="#22d3ee" />
      <circle cx="32" cy="10" r="2.5" fill="#f0abfc" />
    </>
  ),
  // ひかる王冠（レア）
  shining_crown: (
    <>
      <path d="M12 34 L14 14 L23 24 L32 8 L41 24 L50 14 L52 34 Z" fill="#facc15" stroke="#fff7ae" strokeWidth="1.5" />
      <circle cx="32" cy="27" r="3.5" fill="#ec4899" />
      <circle cx="20" cy="29" r="2" fill="#22d3ee" />
      <circle cx="44" cy="29" r="2" fill="#22d3ee" />
    </>
  ),
  // どんぐりぼうし
  acorn_hat: (
    <>
      <path d="M12 34 Q12 12 32 12 Q52 12 52 34 Z" fill="#92400e" stroke="#fcd34d" strokeWidth="1" />
      <path d="M18 24 L46 24 M16 30 L48 30 M24 16 L40 16" stroke="#b45309" strokeWidth="2" />
      <rect x="30" y="4" width="4" height="9" rx="2" fill="#78350f" />
    </>
  ),
  // 花かんむり：緑の輪に花がならぶ
  flower_crown: (
    <>
      <path d="M8 32 Q32 22 56 32" fill="none" stroke="#16a34a" strokeWidth="4" />
      <circle cx="14" cy="29" r="5" fill="#f9a8d4" />
      <circle cx="26" cy="26" r="5" fill="#fde047" />
      <circle cx="38" cy="26" r="5" fill="#c4b5fd" />
      <circle cx="50" cy="29" r="5" fill="#fda4af" />
    </>
  ),
  // 雲のぼうし（レア）
  cloud_hat: (
    <>
      <circle cx="20" cy="26" r="9" fill="#f8fafc" />
      <circle cx="32" cy="20" r="12" fill="#f8fafc" />
      <circle cx="45" cy="26" r="9" fill="#f8fafc" />
      <rect x="14" y="26" width="38" height="9" rx="4" fill="#e0f2fe" />
      <circle cx="40" cy="14" r="2" fill="#fde68a" />
    </>
  ),
};

const FACE_ART: Record<string, ReactElement> = {
  // キラキラメガネ
  sparkle_glasses: (
    <>
      <rect x="8" y="5" width="20" height="13" rx="5" fill="#a21caf55" stroke="#e879f9" strokeWidth="2.5" />
      <rect x="36" y="5" width="20" height="13" rx="5" fill="#a21caf55" stroke="#e879f9" strokeWidth="2.5" />
      <path d="M28 10 L36 10" stroke="#e879f9" strokeWidth="2" />
      <path d="M54 0 L56 4 L60 5 L56 6 L54 10 L52 6 L48 5 L52 4 Z" fill="#fef08a" />
    </>
  ),
  // ハートサングラス
  heart_sunglasses: (
    <>
      <path d="M18 20 L8 10 Q6 3 12 3 Q16 3 18 7 Q20 3 24 3 Q30 3 28 10 Z" fill="#e11d48" stroke="#fecdd3" strokeWidth="1.2" />
      <path d="M46 20 L36 10 Q34 3 40 3 Q44 3 46 7 Q48 3 52 3 Q58 3 56 10 Z" fill="#e11d48" stroke="#fecdd3" strokeWidth="1.2" />
      <path d="M28 8 L36 8" stroke="#fecdd3" strokeWidth="2" />
    </>
  ),
  // 星のゴーグル（レア）
  star_goggles: (
    <>
      <rect x="2" y="8" width="60" height="5" rx="2" fill="#7c3aed" />
      <path d="M18 1 L21 7 L28 8 L23 13 L24 20 L18 17 L12 20 L13 13 L8 8 L15 7 Z" fill="#fde047" stroke="#fff" strokeWidth="1" />
      <path d="M46 1 L49 7 L56 8 L51 13 L52 20 L46 17 L40 20 L41 13 L36 8 L43 7 Z" fill="#fde047" stroke="#fff" strokeWidth="1" />
    </>
  ),
  // まるメガネ
  round_glasses: (
    <>
      <circle cx="19" cy="11" r="8" fill="#fef3c722" stroke="#78350f" strokeWidth="2.5" />
      <circle cx="45" cy="11" r="8" fill="#fef3c722" stroke="#78350f" strokeWidth="2.5" />
      <path d="M27 10 Q32 7 37 10" fill="none" stroke="#78350f" strokeWidth="2" />
    </>
  ),
  // 葉っぱのおめん：葉の形に目の穴が2つ
  leaf_mask: (
    <>
      <path d="M2 11 Q32 -6 62 11 Q32 28 2 11 Z" fill="#22c55e" stroke="#14532d" strokeWidth="1.5" />
      <path d="M4 11 L60 11" stroke="#15803d" strokeWidth="1" />
      <ellipse cx="20" cy="11" rx="5" ry="3.5" fill="#052e16" />
      <ellipse cx="44" cy="11" rx="5" ry="3.5" fill="#052e16" />
    </>
  ),
  // 月のメガネ（レア）：三日月が2つ
  moon_glasses: (
    <>
      <path d="M22 2 A9 9 0 1 0 22 20 A7 7 0 1 1 22 2 Z" fill="#fde68a" stroke="#fff" strokeWidth="1" />
      <path d="M50 2 A9 9 0 1 0 50 20 A7 7 0 1 1 50 2 Z" fill="#fde68a" stroke="#fff" strokeWidth="1" />
      <path d="M24 11 L38 11" stroke="#cbd5e1" strokeWidth="1.5" />
    </>
  ),
};

/** アイテムの絵を1つ描く。本番の画像があればそれを、無ければ仮の図形を出す */
export function ItemArt({ id, className }: { id: string; className?: string }) {
  const img = ITEM_IMAGES[id];
  if (img) {
    return <img src={img} alt="" draggable={false} className={`pixelated ${className ?? ""}`} />;
  }
  const head = HEAD_ART[id];
  const art = head ?? FACE_ART[id];
  if (!art) return null;
  return (
    <svg viewBox={head ? "0 0 64 36" : "0 0 64 22"} className={className} aria-hidden="true">
      {art}
    </svg>
  );
}
