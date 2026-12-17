import { useEffect, useState } from "react";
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
  mode: "walk" | "idle" | "sit" | "fall" | "dragged";
  facing: number; // 1 = 右, -1 = 左
  /**
   * ドパる・セロる中の見た目（無ければ null / 来ない）
   *   flail   = 画面のはしでじたばた
   *   lie     = ウィンドウの上で寝そべる
   *   bounce  = タイトルバーでぴょんぴょん（跳ねる動き自体は Rust 側）
   *   breathe = いっしょに深呼吸
   */
  act?: "flail" | "lie" | "bounce" | "breathe" | null;
}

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
  dragged: 110,
};

export function DesktopPet() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [view, setView] = useState<PetView>({ mode: "fall", facing: 1 });
  const [frame, setFrame] = useState(0);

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

  // 2枚の画像を交互に出してアニメーションさせる（ドパ寄りは歩きが速い）
  useEffect(() => {
    const fast = status?.alignment === "dopa" && view.mode === "walk";
    let ms = fast ? 120 : FRAME_MS[view.mode];
    if (act === "flail") ms = FLAIL_FRAME_MS;
    if (act === "lie") ms = LIE_FRAME_MS;
    const id = setInterval(() => setFrame((f) => (f + 1) % 2), ms);
    return () => clearInterval(id);
  }, [view.mode, status?.alignment, act]);

  if (!status) return null;

  const flip = view.facing < 0 ? "scaleX(-1)" : "";
  // 画像の下に少し透明な余白があるので、少し下にずらして足を地面につける
  let pose = "translateY(9%)";
  if (view.mode === "sit") pose += " scaleY(0.92)"; // 座ると少しつぶれる
  if (view.mode === "fall") pose += ` rotate(${view.facing * 8}deg)`;
  if (view.mode === "dragged") pose += ` rotate(${frame === 0 ? -10 : 10}deg)`; // じたばた
  // つかまれている・落ちているときは、そっちの見た目を優先する（ドパる・セロるの見た目は重ねない）
  const free = view.mode !== "dragged" && view.mode !== "fall";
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
      {/* 深呼吸のふくらみは CSS アニメーションにまかせる。img の transform とぶつからないように外側の箱にかける */}
      <div className={`w-full h-full ${free && act === "breathe" ? "animate-pet-breathe" : ""}`}>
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
