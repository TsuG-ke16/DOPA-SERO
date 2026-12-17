import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Backpack } from "lucide-react";
import { fetchStatus } from "../api";
import { PetSprite } from "../pet/PetSprite";
import type { PetStatus } from "../types";

/**
 * デスクトップペット（試作）の見た目。
 *
 * このウィンドウ自体はキャラと同じ大きさしかなく、
 * 「どこにいるか」は Rust 側（desktop_pet.rs）がウィンドウごと動かして決める。
 * ここでやるのは
 *   - どの画像を出すか（育成の状態から）
 *   - 向きと、動きに合わせた見た目（歩く・座る・落ちる・つかまれる）
 *   - マウスで押されたら Rust に「つかまれた」と知らせる
 * だけ。
 */

/** Rust から "desktop-pet" イベントで届く中身 */
interface PetView {
  mode: "walk" | "idle" | "sit" | "fall" | "climb" | "dragged";
  facing: number; // 1 = 右, -1 = 左
  /**
   * ドパる・セロる中の見た目（無ければ null / 来ない）
   *   flail   = 画面のはしでじたばた
   *   lie     = ウィンドウの上で寝そべる
   *   bounce  = タイトルバーでぴょんぴょん（跳ねる動き自体は Rust 側）
   *   breathe = いっしょに深呼吸
   */
  act?: "flail" | "lie" | "bounce" | "breathe" | null;
  /** マウスカーソルを眺めているとき（"up" = 見上げ / "near" = 近くを見ている） */
  gaze?: "up" | "near" | null;
}

type IdleTrick = "none" | "stretch" | "sway" | "hop";

/** じたばたは速く手足を動かして見せたいので、画像もこの間隔で切り替える */
const FLAIL_FRAME_MS = 90;
/** 寝そべっているときは、ゆっくり（寝息っぽく） */
const LIE_FRAME_MS = 1200;

/** 動きごとの、パラパラ漫画（2枚の画像）を切り替える間隔（ミリ秒） */
const FRAME_MS: Record<PetView["mode"], number> = {
  walk: 200,
  idle: 650,
  sit: 900,
  fall: 140,
  climb: 170,
  dragged: 110,
};

export function DesktopPet() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [view, setView] = useState<PetView>({ mode: "fall", facing: 1 });
  const [frame, setFrame] = useState(0);
  const [landing, setLanding] = useState(false);
  const [idleTrick, setIdleTrick] = useState<IdleTrick>("none");
  const prevModeRef = useRef<PetView["mode"]>("fall");

  // 育成の状態（どのキャラになっているか）はミニバーと同じく API から読む
  useEffect(() => {
    const load = () => fetchStatus().then((s) => s && setStatus(s));
    load();
    const id = setInterval(load, 1500);
    return () => clearInterval(id);
  }, []);

  // Rust から「今の動き」と「向き」を受け取る
  useEffect(() => {
    const unlisten = listen<PetView>("desktop-pet", (e) => setView(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const act = view.act ?? null;

  // 2枚の画像を交互に出してアニメーションさせる（ドパ寄りは歩き・よじ登りが速い）
  useEffect(() => {
    const fast = status?.alignment === "dopa" && (view.mode === "walk" || view.mode === "climb");
    let ms = fast ? 115 : FRAME_MS[view.mode];
    if (act === "flail") ms = FLAIL_FRAME_MS;
    if (act === "lie") ms = LIE_FRAME_MS;
    const id = setInterval(() => setFrame((f) => (f + 1) % 2), ms);
    return () => clearInterval(id);
  }, [view.mode, status?.alignment, act]);

  // 落下から着地した瞬間に「ぽよんっ」とバウンドさせる
  useEffect(() => {
    const prev = prevModeRef.current;
    prevModeRef.current = view.mode;
    if (prev === "fall" && view.mode !== "fall" && view.mode !== "dragged") {
      setLanding(true);
      const t = setTimeout(() => setLanding(false), 360);
      return () => clearTimeout(t);
    }
  }, [view.mode]);

  // 待機中・おすわり中にときどき「伸び・きょろきょろ・ぴょんっ」のミニモーションを出す
  useEffect(() => {
    if (view.mode !== "idle" && view.mode !== "sit") {
      setIdleTrick("none");
      return;
    }
    const tricks: IdleTrick[] = ["stretch", "sway", "hop"];
    const id = setInterval(() => {
      const pick = tricks[Math.floor(Math.random() * tricks.length)];
      setIdleTrick(pick);
      setTimeout(() => setIdleTrick("none"), 1400);
    }, 5200);
    return () => clearInterval(id);
  }, [view.mode]);

  if (!status) return null;

  const flip = view.facing < 0 ? "scaleX(-1)" : "";
  // 画像の下に少し透明な余白があるので、少し下にずらして足を地面につける
  let pose = "translateY(9%)";
  if (view.mode === "sit") pose += " scaleY(0.92)"; // 座ると少しつぶれる
  if (view.mode === "fall") pose += ` rotate(${view.facing * 8}deg)`;
  if (view.mode === "climb") pose = `translateY(4%) rotate(${view.facing * 10}deg)`; // 壁にしがみつく傾き
  if (view.mode === "dragged") pose += ` rotate(${frame === 0 ? -10 : 10}deg)`; // じたばた
  // つかまれている・落ちているときは、そっちの見た目を優先する（ドパる・セロるの見た目は重ねない）
  const free = view.mode !== "dragged" && view.mode !== "fall";
  // マウスを見上げているときは少し上へ傾けて伸びる
  if (free && !act && view.gaze === "up") {
    pose += ` rotate(${-view.facing * 5}deg) scaleY(1.04)`;
  } else if (free && !act && view.gaze === "near") {
    pose += ` rotate(${view.facing * 4}deg)`;
  }
  // 寝そべりは「まんなか」を軸に横へ倒す。下（足元）を軸にすると、ウィンドウの外へはみ出すため
  let origin = "50% 100%";
  if (free && act === "flail") {
    pose += ` rotate(${frame === 0 ? -14 : 14}deg)`; // 左右に速く傾けて、じたばた
  } else if (free && act === "lie") {
    // 倒すと絵の横の余白が下に来るので、そのぶん下へずらして体を床（ウィンドウの上）につける
    const dir = view.facing < 0 ? -1 : 1;
    pose = `translateY(20%) rotate(${90 * dir}deg)`;
    origin = "50% 50%";
  }

  let motionClass = "";
  if (free && act === "breathe") {
    motionClass = "animate-pet-breathe";
  } else if (landing) {
    motionClass = "animate-pet-land";
  } else if (free && !act && view.mode === "climb") {
    motionClass = status.alignment === "dopa" ? "animate-pet-climb-fast" : "animate-pet-climb";
  } else if (free && !act && view.mode === "walk") {
    motionClass = status.alignment === "dopa" ? "animate-pet-waddle-fast" : "animate-pet-waddle";
  } else if (free && !act && (view.mode === "idle" || view.mode === "sit")) {
    motionClass =
      idleTrick === "stretch"
        ? "animate-pet-stretch"
        : idleTrick === "sway"
          ? "animate-pet-sway"
          : idleTrick === "hop"
            ? "animate-pet-mini-hop"
            : "animate-pet-idle-soft";
  }

  return (
    <div
      className="w-full h-full select-none cursor-grab active:cursor-grabbing"
      title="ドラッグで運ぶ / クリックでジャンプ / 右クリックで詳細"
      onMouseDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        invoke("desktop_pet_grab").catch(() => {});
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        invoke("toggle_main_window").catch(() => {});
      }}
    >
      {/* 動きのモーションは外側の箱にかけて img の向き・傾きと両立させる */}
      <div className={`w-full h-full ${motionClass}`}>
        {status.explore ? (
          // 探検中は出かけているので、るすの札だけ置いておく
          <div className="w-full h-full flex flex-col items-center justify-end pb-1 text-slate-100" title="たんけん中">
            <Backpack className="w-7 h-7 drop-shadow-[0_0_4px_rgba(0,0,0,0.8)]" />
            <span className="text-[9px] font-bold px-1 rounded bg-slate-900/80">たんけん中</span>
          </div>
        ) : (
          <PetSprite
            lookId={status.look_id}
            frame={frame}
            worn={status.worn}
            customSkins={status.custom_skins}
            alt={status.name}
            small
            className="w-full h-full"
            style={{ transform: `${pose} ${flip}`, transformOrigin: origin }}
          />
        )}
      </div>
    </div>
  );
}
