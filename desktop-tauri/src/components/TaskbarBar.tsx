// タスクバーの上に置く、小さい部屋（文字なし）。
// 部屋をのぞきこむ窓のつもりで、明かり・びんの中身・こどもの見た目だけでようすを見せる。
//   クリック … 部屋（メインのウィンドウ）を開く / しまう
//   ドラッグ … 置き場所を動かす
//   マウスをのせると、右上に小さなボタンが2つ出る（デスクトップのこどもを出す・しまう / アプリをおわる）
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PawPrint, X } from "lucide-react";
import { fetchStatus } from "../api";
import type { PetStatus } from "../types";
import { PetSprite } from "../pet/PetSprite";
import { GlassBox, useLookClock } from "../room/Glass";
import { ROOM_IMG, SKY, WALL, asLook, dopaJar, glass, roomTint, seroJar } from "../room/theme";

/** 小さい部屋の絵（peek.png）の大きさ */
const PEEK_W = 256;
const PEEK_H = 44;

export function TaskbarBar() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const pressRef = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  // デスクトップペットが出ているか
  const [petOn, setPetOn] = useState(true);

  useEffect(() => {
    // Debug 画面の「デスクトップに呼ぶ」でもオンになるので、ときどき読み直して肉球ボタンと合わせる
    const read = () =>
      invoke<boolean>("get_desktop_pet")
        .then(setPetOn)
        .catch(() => {});
    read();
    const id = setInterval(read, 2000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const load = () => fetchStatus().then((s) => s && setStatus(s));
    load();
    const id = setInterval(load, 1500);
    return () => clearInterval(id);
  }, []);

  const look = asLook(status?.look_id);
  const { a, bob } = useLookClock(look);
  const g = glass(look, a);
  const [tintMul, tintAdd] = roomTint(look, a);
  const away = !!status?.explore;

  const handleMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    pressRef.current = { x: e.screenX, y: e.screenY, dragged: false };
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const p = pressRef.current;
    if (!p || p.dragged) return;
    if (Math.hypot(e.screenX - p.x, e.screenY - p.y) >= 6) {
      p.dragged = true;
      getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const handleMouseUp = () => {
    const p = pressRef.current;
    pressRef.current = null;
    if (p && !p.dragged) invoke("toggle_main_window").catch(() => {});
  };

  const handleTogglePet = (e: React.MouseEvent) => {
    e.stopPropagation();
    invoke<boolean>("set_desktop_pet", { enabled: !petOn })
      .then(setPetOn)
      .catch(() => {});
  };

  const handleQuit = (e: React.MouseEvent) => {
    e.stopPropagation();
    invoke("quit_app").catch(() => {});
  };

  const jarH = (v: number) => Math.min(10, Math.max(2, Math.round((v / 200) * 10)));
  const dj = dopaJar(look, a);
  const sj = seroJar(look);

  return (
    <div
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        invoke("toggle_main_window").catch(() => {});
      }}
      title="クリックで部屋を開く・しまう / ドラッグで動かす"
      className="group w-full h-full cursor-pointer"
    >
      <GlassBox g={g} radius={15} style={{ width: "100%", height: "100%" }}>
        <div className="absolute overflow-hidden" style={{ left: 6, top: 1, width: PEEK_W, height: PEEK_H, borderRadius: 11, background: WALL[look] }}>
          {/* 絵の下にしく層（まどの外、びんの中身）。小さい部屋の絵のその場所はすけている */}
          <div className="absolute" style={{ left: 18, top: 6, width: 42, height: 22, background: SKY[look] }} />
          {status && (
            <>
              <div className="absolute" style={{ left: 198, top: 16 - jarH(status.dopa_pt), width: 8, height: jarH(status.dopa_pt), background: dj.bg }} />
              <div className="absolute" style={{ left: 212, top: 16 - jarH(status.sero_pt), width: 8, height: jarH(status.sero_pt), background: sj.bg }} />
            </>
          )}
          <img src={ROOM_IMG.peek} alt="" draggable={false} className="pixelated absolute inset-0" style={{ width: PEEK_W, height: PEEK_H }} />
          {away && <img src={ROOM_IMG.peekDoor} alt="" draggable={false} className="pixelated absolute inset-0" style={{ width: PEEK_W, height: PEEK_H }} />}
          <div className="absolute inset-0" style={{ background: tintMul, mixBlendMode: "multiply" }} />
          {tintAdd !== "none" && <div className="absolute inset-0" style={{ background: tintAdd, mixBlendMode: "screen" }} />}
          {status && !away && !status.desktop_pet_shown && (
            <PetSprite lookId={look} frame={bob} worn={status.worn} customSkins={status.custom_skins} alt="" className="absolute" style={{ left: 140, top: 3, width: 40, height: 40 }} />
          )}
          {/* 上のつや */}
          <div className="absolute left-0 right-0 top-0 pointer-events-none" style={{ height: 14, background: "linear-gradient(180deg, rgba(255, 255, 255, 0.35), rgba(255, 255, 255, 0))" }} />
        </div>

        <button
          onMouseDown={(e) => e.stopPropagation()}
          onMouseUp={(e) => e.stopPropagation()}
          onClick={handleQuit}
          title="アプリをおわる"
          className="opacity-0 group-hover:opacity-100 absolute top-0.5 right-0.5 z-20 w-4 h-4 rounded-full bg-[#241c3a]/85 hover:bg-red-500 text-white flex items-center justify-center transition cursor-pointer"
        >
          <X className="w-2.5 h-2.5" />
        </button>
        <button
          onMouseDown={(e) => e.stopPropagation()}
          onMouseUp={(e) => e.stopPropagation()}
          onClick={handleTogglePet}
          title={petOn ? "デスクトップのこの子をしまう" : "この子をデスクトップに出す"}
          className={`opacity-0 group-hover:opacity-100 absolute top-0.5 right-5 z-20 w-4 h-4 rounded-full flex items-center justify-center transition cursor-pointer ${
            petOn ? "bg-[#e2337d] text-white" : "bg-[#241c3a]/85 text-white hover:bg-[#e2337d]"
          }`}
        >
          <PawPrint className="w-2.5 h-2.5" />
        </button>
      </GlassBox>
    </div>
  );
}
