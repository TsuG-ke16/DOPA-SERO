// こどもの絵。見た目（5段階）の絵の上に、着ているアイテムを重ねて描く。
// アイテムの絵はこどもと同じ大きさで、着る位置に描いてあるので、同じ大きさで重ねるだけでよい。
// frame（0 / 1）が変わるたびに、見た目ごとの高さだけ上にはねる（BOB_LIFT）
import type { CSSProperties } from "react";
import type { CustomSkinsInfo } from "../types";
import { BOB_LIFT, asLook, customSkinUrl, itemUrl, kidUrl } from "../room/theme";

interface Props {
  lookId: string;
  frame?: number;
  worn?: { head: string | null; face: string | null };
  customSkins?: CustomSkinsInfo;
  /** 外側の箱のクラス（大きさ・アニメーション） */
  className?: string;
  /** 外側の箱にかける style（向き・傾きなど。体とアイテムがいっしょに動くように） */
  style?: CSSProperties;
  alt?: string;
  /** 前のバージョンとの互換のために残している（今は使わない） */
  small?: boolean;
}

const layer: CSSProperties = { position: "absolute", inset: 0, width: "100%", height: "100%", pointerEvents: "none" };

export function PetSprite({ lookId, frame = 0, worn, customSkins, className, style, alt }: Props) {
  // 呼び出し側が absolute などで置き場所を決めているときは、relative を足さない
  // （同じ種類のクラスが2つあると、どちらが効くか分からなくなるため）
  const positioned = /(^|\s)(absolute|fixed|sticky)(\s|$)/.test(className ?? "");
  const look = asLook(lookId);
  const customFile = customSkins?.enabled ? customSkins.looks?.[look] : undefined;
  const bodySrc = customFile ? customSkinUrl(customFile) : kidUrl(look);
  // はねる高さは絵の大きさ（128px）に対する割合にする（小さく出しても同じくらいに見えるように）
  const lift = frame % 2 ? (BOB_LIFT[look] / 128) * 100 : 0;
  return (
    <div className={`${positioned ? "" : "relative "}${className ?? ""}`} style={style}>
      <div style={{ ...layer, transform: `translateY(${lift}%)` }}>
        <img src={bodySrc} alt={alt ?? ""} draggable={false} className="pixelated" style={layer} />
        {worn?.face && <img src={itemUrl(worn.face)} alt="" draggable={false} className="pixelated" style={layer} />}
        {worn?.head && <img src={itemUrl(worn.head)} alt="" draggable={false} className="pixelated" style={layer} />}
      </div>
    </div>
  );
}
