import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Leaf, PawPrint, Pause, X, Zap } from "lucide-react";
import { fetchStatus } from "../api";
import { PetSprite } from "../pet/PetSprite";
import type { PetStatus } from "../types";

export function TaskbarBar() {
  const [status, setStatus] = useState<PetStatus | null>(null);
  const [frame, setFrame] = useState(0);
  const [walkX, setWalkX] = useState(28);
  const [dir, setDir] = useState<1 | -1>(1);
  const pressRef = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  // デスクトップペット（試作）が出ているか
  const [petOn, setPetOn] = useState(true);

  useEffect(() => {
    // Debugタブの「デスクトップに呼ぶ」でもオンになるので、ときどき読み直して肉球ボタンと合わせる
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

  // 探検中かどうか（status.explore は毎回新しいオブジェクトになるので、true/false にしてから見張る）
  const exploring = !!status?.explore;
  useEffect(() => {
    const isDopa = status?.alignment === "dopa";
    const id = setInterval(() => {
      setFrame((f) => (f + 1) % 2);
      if (!status || status.paused || exploring) return;
      setWalkX((prev) => {
        const speed = isDopa ? 4 : 1.5;
        let next = prev + dir * speed;
        if (next >= 62) {
          setDir(-1);
          next = 62;
        } else if (next <= 8) {
          setDir(1);
          next = 8;
        }
        return next;
      });
    }, isDopa ? 140 : 240);
    return () => clearInterval(id);
  }, [status?.alignment, status?.paused, exploring, dir]);

  const isDopa = status?.alignment === "dopa";
  const isSero = status?.alignment === "sero";
  const borderGrad = isDopa
    ? "from-pink-500 via-fuchsia-500 to-cyan-400"
    : isSero
      ? "from-emerald-400 via-teal-400 to-sky-400"
      : "from-sky-400 via-indigo-400 to-purple-400";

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
    if (p && !p.dragged) {
      invoke("toggle_main_window").catch(() => {});
    }
  };

  // 肉球ボタン：デスクトップペットを出す・しまう
  const handleTogglePet = (e: React.MouseEvent) => {
    e.stopPropagation();
    const next = !petOn;
    invoke<boolean>("set_desktop_pet", { enabled: next })
      .then(setPetOn)
      .catch(() => {});
  };

  const handleQuit = (e: React.MouseEvent) => {
    e.stopPropagation();
    invoke("quit_app").catch(() => {});
  };

  return (
    <div
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        invoke("toggle_main_window").catch(() => {});
      }}
      title="クリックで詳細を開閉 / ドラッグで移動"
      className={`group relative w-full h-full p-[1.5px] rounded-xl bg-gradient-to-r ${borderGrad} cursor-pointer shadow-lg`}
    >
      <button
        onMouseDown={(e) => e.stopPropagation()}
        onMouseUp={(e) => e.stopPropagation()}
        onClick={handleQuit}
        title="アプリを終了"
        className="opacity-0 group-hover:opacity-100 absolute -top-0.5 -right-0.5 z-20 w-4 h-4 rounded-full bg-slate-900/90 hover:bg-red-500 text-slate-300 hover:text-white flex items-center justify-center border border-white/20 transition cursor-pointer"
      >
        <X className="w-2.5 h-2.5" />
      </button>

      <button
        onMouseDown={(e) => e.stopPropagation()}
        onMouseUp={(e) => e.stopPropagation()}
        onClick={handleTogglePet}
        title={petOn ? "デスクトップのキャラをしまう" : "キャラをデスクトップに出す"}
        className={`opacity-0 group-hover:opacity-100 absolute -top-0.5 right-4 z-20 w-4 h-4 rounded-full border border-white/20 flex items-center justify-center transition cursor-pointer ${
          petOn
            ? "bg-sky-500/90 text-white hover:bg-sky-400"
            : "bg-slate-900/90 text-slate-300 hover:bg-sky-500 hover:text-white"
        }`}
      >
        <PawPrint className="w-2.5 h-2.5" />
      </button>

      <div className="w-full h-full rounded-[10.5px] bg-[#0b1020]/95 backdrop-blur-md flex items-center overflow-hidden px-2 gap-2.5">
        {/* Mini walking stage */}
        <div className="relative w-[96px] h-[38px] rounded-lg overflow-hidden bg-[#120b29] border border-white/10 shrink-0">
          {isDopa && (
            <div className="absolute inset-x-0 bottom-0 h-5 synth-grid opacity-70" />
          )}
          {isSero && (
            <div className="absolute inset-x-0 bottom-0 h-3 bg-gradient-to-t from-emerald-600/60 to-transparent" />
          )}
          {status && status.explore && (
            <span className="absolute inset-0 flex items-center justify-center text-[10px] font-bold text-slate-300">
              たんけん中…
            </span>
          )}
          {status && !status.explore && (
            <PetSprite
              lookId={status.look_id}
              frame={frame}
              worn={status.worn}
              alt={status.name}
              small
              style={{ left: `${walkX}px` }}
              className={`absolute bottom-0.5 w-8 h-8 transition-[left] duration-150 ${dir < 0 ? "-scale-x-100" : ""}`}
            />
          )}
        </div>

        {/* Right HUD (Points display with SVG icons) */}
        <div className="flex-1 min-w-0 flex flex-col justify-center gap-1 pr-1">
          <div className="flex items-center justify-between text-[10px] font-bold tracking-tight">
            <span className="truncate text-slate-100">
              {status?.name ?? "接続中..."}
            </span>
            <span
              className={`inline-flex items-center gap-0.5 ${
                status?.activity === "dopa"
                  ? "text-pink-400"
                  : status?.activity === "sero"
                    ? "text-emerald-400"
                    : "text-slate-400"
              }`}
            >
              {status?.paused ? (
                <>
                  <Pause className="w-2.5 h-2.5" /> PAUSE
                </>
              ) : status?.activity === "dopa" ? (
                <>
                  <Zap className="w-2.5 h-2.5" /> DOPA
                </>
              ) : status?.activity === "sero" ? (
                <>
                  <Leaf className="w-2.5 h-2.5" /> SERO
                </>
              ) : (
                "IDLE"
              )}
            </span>
          </div>

          <div className="grid grid-cols-2 gap-1 text-[10px] font-extrabold">
            <div className="px-1.5 py-0.5 rounded bg-pink-500/15 border border-pink-400/30 text-pink-300 flex items-center justify-center gap-0.5">
              <Zap className="w-2.5 h-2.5 shrink-0" />
              <span>{status?.dopa_pt ?? 0}pt</span>
            </div>
            <div className="px-1.5 py-0.5 rounded bg-emerald-500/15 border border-emerald-400/30 text-emerald-300 flex items-center justify-center gap-0.5">
              <Leaf className="w-2.5 h-2.5 shrink-0" />
              <span>{status?.sero_pt ?? 0}pt</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
