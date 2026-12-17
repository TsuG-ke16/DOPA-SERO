// こどもの絵。見た目（5段階）の絵の上に、着ているアイテムを重ねて描く。
// 体の絵とアイテムを分けて重ねているので、どのアイテムもどの見た目にも合う
import type { CSSProperties } from "react";
import { lookArt, lookSpriteUrl } from "./art";
import { ItemArt } from "./ItemArt";

interface Props {
  lookId: string;
  frame?: number;
  worn?: { head: string | null; face: string | null };
  /** 外側の箱のクラス（大きさ・アニメーション） */
  className?: string;
  /** 外側の箱にかける style（向き・傾きなど。体とアイテムがいっしょに動くように） */
  style?: CSSProperties;
  alt?: string;
  /** 小さく出すとき（ミニバーなど）は光を控えめにする */
  small?: boolean;
}

// アイテムの大きさ（絵の幅に対する %）。高さは絵の縦横の比から決まる
const HEAD_W = 62;
const HEAD_H = (HEAD_W * 36) / 64;
const FACE_W = 56;
const FACE_H = (FACE_W * 22) / 64;

export function PetSprite({ lookId, frame = 0, worn, className, style, alt, small }: Props) {
  // 呼び出し側が absolute などで置き場所を決めているときは、relative を足さない
  // （同じ種類のクラスが2つあると、どちらが効くか分からなくなるため）
  const positioned = /(^|\s)(absolute|fixed|sticky)(\s|$)/.test(className ?? "");
  const art = lookArt(lookId);
  return (
    <div className={`${positioned ? "" : "relative "}${className ?? ""}`} style={style}>
      {art.aura === "bolt" && (
        // ドパ暴走：うしろでビリビリ光る輪
        <div
          className={`absolute inset-[8%] rounded-full border-2 border-dashed border-pink-400/80 animate-spin ${small ? "opacity-50" : ""}`}
          style={{ animationDuration: "3s", boxShadow: "0 0 18px #ff1e8e, inset 0 0 12px #22d3ee" }}
        />
      )}
      {art.aura === "halo" && (
        // セロ極み：頭の上の光の輪と、やわらかい光
        <>
          <div className="absolute inset-[10%] rounded-full bg-amber-200/15 blur-md" />
          <div
            className="absolute left-[30%] w-[40%] h-[9%] rounded-[50%] border-2 border-amber-200 animate-pulse"
            style={{ top: `${Math.max(0, art.anchors.headTop - 16)}%`, boxShadow: "0 0 10px #fde68a" }}
          />
        </>
      )}
      <img
        src={lookSpriteUrl(lookId, frame)}
        alt={alt ?? ""}
        draggable={false}
        className="pixelated relative w-full h-full"
        style={{ filter: art.filter }}
      />
      {worn?.face && (
        <div
          className="absolute pointer-events-none"
          style={{ left: `${(100 - FACE_W) / 2}%`, width: `${FACE_W}%`, height: `${FACE_H}%`, top: `${art.anchors.eyeY - FACE_H / 2}%` }}
        >
          <ItemArt id={worn.face} className="w-full h-full" />
        </div>
      )}
      {worn?.head && (
        <div
          className="absolute pointer-events-none"
          style={{ left: `${(100 - HEAD_W) / 2}%`, width: `${HEAD_W}%`, height: `${HEAD_H}%`, top: `${art.anchors.headTop - HEAD_H + 6}%` }}
        >
          <ItemArt id={worn.head} className="w-full h-full" />
        </div>
      )}
    </div>
  );
}
