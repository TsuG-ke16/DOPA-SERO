import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { fetchStatus, spriteUrl } from "../api";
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
}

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

  // 2枚の画像を交互に出してアニメーションさせる（ドパ寄りは歩きが速い）
  useEffect(() => {
    const fast = status?.alignment === "dopa" && view.mode === "walk";
    const ms = fast ? 120 : FRAME_MS[view.mode];
    const id = setInterval(() => setFrame((f) => (f + 1) % 2), ms);
    return () => clearInterval(id);
  }, [view.mode, status?.alignment]);

  if (!status) return null;

  const isEgg = status.form_id === "egg";
  const flip = view.facing < 0 && !isEgg ? "scaleX(-1)" : "";
  // 画像の下に少し透明な余白があるので、少し下にずらして足を地面につける
  let pose = "translateY(9%)";
  if (view.mode === "sit") pose += " scaleY(0.92)"; // 座ると少しつぶれる
  if (view.mode === "fall") pose += ` rotate(${view.facing * 8}deg)`;
  if (view.mode === "dragged") pose += ` rotate(${frame === 0 ? -10 : 10}deg)`; // じたばた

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
      <img
        src={spriteUrl(status.form_id, frame)}
        alt={status.name}
        draggable={false}
        className="pixelated w-full h-full origin-bottom"
        style={{ transform: `${pose} ${flip}` }}
      />
    </div>
  );
}
